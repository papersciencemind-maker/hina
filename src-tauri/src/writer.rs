//! Built-in document writer: Hina writes Markdown and saves it as .md, .txt, .html, .docx or
//! .pdf, and edits existing text files, Word documents and PDFs.
//!
//! PDF goes through LibreOffice when it is installed (best layout, every script); otherwise a
//! small built-in writer embeds a system font.

use std::io::Write;
use std::path::{Path, PathBuf};

// ---------- Markdown, simplified ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Para(Vec<Span>),
    /// A list item; `marker` is "•" or "1." etc.
    Item(String, Vec<Span>),
    Code(String),
    Table(Vec<Vec<Vec<Span>>>),
    Rule,
}

/// `**bold**`, `*italic*` / `_italic_`, `` `code` ``.
pub fn spans(text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    let flush = |cur: &mut String, out: &mut Vec<Span>, bold: bool, italic: bool, code: bool| {
        if !cur.is_empty() {
            out.push(Span { text: std::mem::take(cur), bold, italic, code });
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && "*_`\\".contains(chars[i + 1]) {
            cur.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '`'
            && let Some(end) = chars[i + 1..].iter().position(|&x| x == '`')
        {
            flush(&mut cur, &mut out, bold, italic, false);
            let code: String = chars[i + 1..i + 1 + end].iter().collect();
            out.push(Span { text: code, bold, italic, code: true });
            i += end + 2;
            continue;
        }
        if (c == '*' || c == '_') && i + 1 < chars.len() && chars[i + 1] == c {
            flush(&mut cur, &mut out, bold, italic, false);
            bold = !bold;
            i += 2;
            continue;
        }
        // A lone * or _ toggles italic only next to a word, not inside "2 * 3" or snake_case.
        if c == '*' || c == '_' {
            let prev = if i > 0 { chars[i - 1] } else { ' ' };
            let next = chars.get(i + 1).copied().unwrap_or(' ');
            let opening = !italic && !next.is_whitespace() && !prev.is_alphanumeric();
            let closing = italic && !prev.is_whitespace() && !next.is_alphanumeric();
            if opening || closing {
                flush(&mut cur, &mut out, bold, italic, false);
                italic = !italic;
                i += 1;
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    flush(&mut cur, &mut out, bold, italic, false);
    out
}

#[cfg(test)]
fn plain(sp: &[Span]) -> String {
    sp.iter().map(|s| s.text.as_str()).collect()
}

fn table_row(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !(t.starts_with('|') && t.ends_with('|') && t.len() > 1) {
        return None;
    }
    Some(t[1..t.len() - 1].split('|').map(|c| c.trim().to_string()).collect())
}

fn is_separator(cells: &[String]) -> bool {
    cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

pub fn parse(md: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut lines = md.lines().peekable();
    let end_para = |para: &mut Vec<String>, blocks: &mut Vec<Block>| {
        if !para.is_empty() {
            blocks.push(Block::Para(spans(&para.join(" "))));
            para.clear();
        }
    };
    while let Some(line) = lines.next() {
        let t = line.trim_end();
        let lead = t.trim_start();
        if lead.starts_with("```") {
            end_para(&mut para, &mut blocks);
            let mut code = Vec::new();
            for l in lines.by_ref() {
                if l.trim_start().starts_with("```") {
                    break;
                }
                code.push(l.to_string());
            }
            blocks.push(Block::Code(code.join("\n")));
        } else if lead.is_empty() {
            end_para(&mut para, &mut blocks);
        } else if let Some(level) = (1..=6).rev().find(|n| lead.starts_with(&format!("{} ", "#".repeat(*n)))) {
            end_para(&mut para, &mut blocks);
            blocks.push(Block::Heading(level as u8, spans(lead[level + 1..].trim())));
        } else if matches!(lead, "---" | "***" | "___") {
            end_para(&mut para, &mut blocks);
            blocks.push(Block::Rule);
        } else if let Some(rest) = lead.strip_prefix("- ").or_else(|| lead.strip_prefix("* ")).or_else(|| lead.strip_prefix("+ ")) {
            end_para(&mut para, &mut blocks);
            let indent = (t.len() - lead.len()) / 2;
            let marker = if indent > 0 { "◦" } else { "•" };
            let rest = rest.trim_start_matches("[ ] ").to_string();
            blocks.push(Block::Item(format!("{}{marker}", "  ".repeat(indent)), spans(&rest)));
        } else if let Some((num, rest)) = lead.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            end_para(&mut para, &mut blocks);
            blocks.push(Block::Item(format!("{num}."), spans(rest)));
        } else if let Some(first) = table_row(lead) {
            end_para(&mut para, &mut blocks);
            let mut rows = vec![first];
            while let Some(r) = lines.peek().and_then(|l| table_row(l)) {
                lines.next();
                rows.push(r);
            }
            let rows: Vec<Vec<Vec<Span>>> =
                rows.into_iter().filter(|r| !is_separator(r)).map(|r| r.iter().map(|c| spans(c)).collect()).collect();
            blocks.push(Block::Table(rows));
        } else if let Some(q) = lead.strip_prefix("> ") {
            end_para(&mut para, &mut blocks);
            blocks.push(Block::Para(spans(q)));
        } else {
            para.push(lead.to_string());
        }
    }
    end_para(&mut para, &mut blocks);
    blocks
}

// ---------- HTML ----------

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn html_spans(sp: &[Span]) -> String {
    sp.iter()
        .map(|s| {
            let mut t = esc(&s.text);
            if s.code {
                t = format!("<code>{t}</code>");
            }
            if s.italic {
                t = format!("<em>{t}</em>");
            }
            if s.bold {
                t = format!("<strong>{t}</strong>");
            }
            t
        })
        .collect()
}

pub fn to_html(title: &str, md: &str) -> String {
    let mut body = String::new();
    let mut list: Option<&str> = None;
    for b in parse(md) {
        let want = match &b {
            Block::Item(m, _) if m.ends_with('.') => Some("ol"),
            Block::Item(..) => Some("ul"),
            _ => None,
        };
        if list != want {
            if let Some(l) = list {
                body.push_str(&format!("</{l}>\n"));
            }
            if let Some(l) = want {
                body.push_str(&format!("<{l}>\n"));
            }
            list = want;
        }
        match b {
            Block::Heading(n, s) => body.push_str(&format!("<h{n}>{}</h{n}>\n", html_spans(&s))),
            Block::Para(s) => body.push_str(&format!("<p>{}</p>\n", html_spans(&s))),
            Block::Item(_, s) => body.push_str(&format!("<li>{}</li>\n", html_spans(&s))),
            Block::Code(c) => body.push_str(&format!("<pre><code>{}</code></pre>\n", esc(&c))),
            Block::Rule => body.push_str("<hr>\n"),
            Block::Table(rows) => {
                body.push_str("<table>\n");
                for (i, r) in rows.iter().enumerate() {
                    let tag = if i == 0 { "th" } else { "td" };
                    let cells: String = r.iter().map(|c| format!("<{tag}>{}</{tag}>", html_spans(c))).collect();
                    body.push_str(&format!("<tr>{cells}</tr>\n"));
                }
                body.push_str("</table>\n");
            }
        }
    }
    if let Some(l) = list {
        body.push_str(&format!("</{l}>\n"));
    }
    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{}</title>\n<style>\
         body{{font-family:system-ui,sans-serif;max-width:46em;margin:2em auto;padding:0 1em;line-height:1.55}}\
         table{{border-collapse:collapse}}td,th{{border:1px solid #bbb;padding:.3em .6em}}\
         pre{{background:#f4f4f4;padding:.8em;overflow:auto}}</style></head>\n<body>\n{body}</body></html>\n",
        esc(title)
    )
}

// ---------- DOCX ----------

const DOCX_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;
const DOCX_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
const DOCX_DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

fn docx_styles() -> String {
    let heading = |n: u8, size: u32| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:color w:val="1F3864"/><w:sz w:val="{size}"/></w:rPr></w:style>"#,
            n - 1
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:lang w:val="en-US"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{}{}{}{}<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="40"/><w:ind w:left="360" w:hanging="360"/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F2F2F2"/><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/><w:sz w:val="20"/></w:rPr></w:style><w:style w:type="table" w:styleId="Grid"><w:name w:val="Table Grid"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4" w:color="A6A6A6"/><w:left w:val="single" w:sz="4" w:color="A6A6A6"/><w:bottom w:val="single" w:sz="4" w:color="A6A6A6"/><w:right w:val="single" w:sz="4" w:color="A6A6A6"/><w:insideH w:val="single" w:sz="4" w:color="A6A6A6"/><w:insideV w:val="single" w:sz="4" w:color="A6A6A6"/></w:tblBorders><w:tblCellMar><w:left w:w="100" w:type="dxa"/><w:right w:w="100" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#,
        heading(1, 36),
        heading(2, 30),
        heading(3, 26),
        heading(4, 23),
    )
}

pub(crate) fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn docx_runs(sp: &[Span]) -> String {
    sp.iter()
        .map(|s| {
            let mut rpr = String::new();
            if s.bold {
                rpr.push_str("<w:b/>");
            }
            if s.italic {
                rpr.push_str("<w:i/>");
            }
            if s.code {
                rpr.push_str(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/><w:shd w:val="clear" w:color="auto" w:fill="F2F2F2"/>"#);
            }
            let rpr = if rpr.is_empty() { String::new() } else { format!("<w:rPr>{rpr}</w:rPr>") };
            format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, xml_esc(&s.text))
        })
        .collect()
}

fn docx_para(style: Option<&str>, runs: &str) -> String {
    let ppr = style.map(|s| format!(r#"<w:pPr><w:pStyle w:val="{s}"/></w:pPr>"#)).unwrap_or_default();
    format!("<w:p>{ppr}{runs}</w:p>")
}

/// Body paragraphs (no `<w:body>`), so edits can append them to an existing document.
pub fn docx_blocks(md: &str) -> String {
    let mut out = String::new();
    for b in parse(md) {
        match b {
            Block::Heading(n, s) => out.push_str(&docx_para(Some(&format!("Heading{}", n.min(4))), &docx_runs(&s))),
            Block::Para(s) => out.push_str(&docx_para(None, &docx_runs(&s))),
            Block::Item(m, s) => {
                let depth = m.len() - m.trim_start().len();
                let mut runs = format!(r#"<w:r><w:t xml:space="preserve">{}	</w:t></w:r>"#, xml_esc(m.trim_start()));
                runs = runs.replace('\t', "</w:t><w:tab/><w:t>");
                runs.push_str(&docx_runs(&s));
                let ind = 360 + depth * 180;
                out.push_str(&format!(
                    r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:ind w:left="{ind}" w:hanging="360"/></w:pPr>{runs}</w:p>"#
                ));
            }
            Block::Code(c) => {
                for l in c.lines() {
                    out.push_str(&docx_para(Some("Code"), &format!(r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#, xml_esc(l))));
                }
            }
            Block::Rule => out.push_str(
                r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="A6A6A6"/></w:pBdr></w:pPr></w:p>"#,
            ),
            Block::Table(rows) => {
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let w = 9000 / cols;
                out.push_str(r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grid"/><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>"#);
                for _ in 0..cols {
                    out.push_str(&format!(r#"<w:gridCol w:w="{w}"/>"#));
                }
                out.push_str("</w:tblGrid>");
                for (i, r) in rows.iter().enumerate() {
                    out.push_str("<w:tr>");
                    for c in 0..cols {
                        let mut cell = r.get(c).cloned().unwrap_or_default();
                        if i == 0 {
                            cell.iter_mut().for_each(|s| s.bold = true);
                        }
                        out.push_str(&format!(r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/></w:tcPr>{}</w:tc>"#, docx_para(None, &docx_runs(&cell))));
                    }
                    out.push_str("</w:tr>");
                }
                out.push_str("</w:tbl><w:p/>");
            }
        }
    }
    out
}

pub fn to_docx(md: &str, path: &Path) -> Result<(), String> {
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="567" w:footer="567" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        docx_blocks(md)
    );
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in [
        ("[Content_Types].xml", DOCX_TYPES.to_string()),
        ("_rels/.rels", DOCX_RELS.to_string()),
        ("word/_rels/document.xml.rels", DOCX_DOC_RELS.to_string()),
        ("word/styles.xml", docx_styles()),
        ("word/document.xml", doc),
    ] {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Replace text in a Word document and/or append Markdown at the end. Each `find` must occur.
/// Text is matched per paragraph, so a phrase split over several formatting runs is still found
/// (that paragraph then keeps the formatting of its first run).
pub fn edit_docx(path: &Path, out: &Path, edits: &[(String, String)], append: Option<&str>) -> Result<usize, String> {
    let mut doc = crate::office::read_entry(path, "word/document.xml").map_err(|_| "not a Word document (no word/document.xml)".to_string())?;
    let mut count = 0;
    for (find, with) in edits {
        let n = replace_in_paragraphs(&mut doc, "w", find, with);
        if n == 0 {
            return Err(format!("\"{find}\" was not found in the document"));
        }
        count += n;
    }
    if let Some(md) = append.filter(|m| !m.trim().is_empty()) {
        let at = doc.rfind("<w:sectPr").or_else(|| doc.rfind("</w:body>")).ok_or("broken document.xml")?;
        doc.insert_str(at, &docx_blocks(md));
        count += 1;
    }
    crate::office::rewrite_zip(path, out, &[("word/document.xml".to_string(), doc)])?;
    Ok(count)
}

pub(crate) fn unesc(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// The text elements (`<w:t>` in Word, `<a:t>` in PowerPoint; `ns` is the prefix) of a piece
/// of XML: (start of text, end of text) byte ranges.
pub(crate) fn text_ranges(p: &str, ns: &str) -> Vec<(usize, usize)> {
    let open = format!("<{ns}:t");
    let close = format!("</{ns}:t>");
    let mut v = Vec::new();
    let mut i = 0;
    while let Some(off) = p[i..].find(&open) {
        let s = i + off;
        let after = p.as_bytes().get(s + open.len()).copied();
        if !matches!(after, Some(b'>') | Some(b' ')) {
            i = s + open.len();
            continue;
        }
        let Some(gt) = p[s..].find('>') else { break };
        if p[s..s + gt].ends_with('/') {
            i = s + gt + 1;
            continue;
        }
        let start = s + gt + 1;
        let Some(end) = p[start..].find(&close) else { break };
        v.push((start, start + end));
        i = start + end + close.len();
    }
    v
}

/// Replace `find` in every paragraph (`<w:p>` / `<a:p>`) of `doc`; returns how many were replaced.
pub(crate) fn replace_in_paragraphs(doc: &mut String, ns: &str, find: &str, with: &str) -> usize {
    let (p_open, p_open_attrs, p_close) = (format!("<{ns}:p>"), format!("<{ns}:p "), format!("</{ns}:p>"));
    let mut out = String::with_capacity(doc.len());
    let mut count = 0;
    let mut rest = doc.as_str();
    while let Some(ps) = rest.find(&p_open).into_iter().chain(rest.find(&p_open_attrs)).min() {
        let Some(pe) = rest[ps..].find(&p_close).map(|e| ps + e + p_close.len()) else { break };
        out.push_str(&rest[..ps]);
        let p = &rest[ps..pe];
        let ranges = text_ranges(p, ns);
        let full: String = ranges.iter().map(|&(a, b)| unesc(&p[a..b])).collect();
        let n = full.matches(find).count();
        if n == 0 || ranges.is_empty() {
            out.push_str(p);
        } else {
            count += n;
            let new_text = xml_esc(&full.replace(find, with));
            let mut rebuilt = String::new();
            let mut last = 0;
            for (k, &(a, b)) in ranges.iter().enumerate() {
                rebuilt.push_str(&p[last..a]);
                if k == 0 {
                    rebuilt.push_str(&new_text);
                }
                last = b;
            }
            rebuilt.push_str(&p[last..]);
            // The first <w:t> must keep spaces (DrawingML <a:t> always keeps them).
            if ns == "w" {
                let first = rebuilt.find("<w:t").unwrap_or(0);
                if !rebuilt[first..].starts_with("<w:t xml:space") {
                    rebuilt.replace_range(first..first + 4, "<w:t xml:space=\"preserve\"");
                }
            }
            out.push_str(&rebuilt);
        }
        rest = &rest[pe..];
    }
    out.push_str(rest);
    *doc = out;
    count
}

// ---------- PDF ----------

/// Write Markdown as a PDF: LibreOffice if installed, else the built-in writer.
pub fn to_pdf(md: &str, path: &Path) -> Result<(), String> {
    if crate::docs::libreoffice().is_some() {
        let tmp = std::env::temp_dir().join(format!("hina-pdf-{}-{}", std::process::id(), crate::files::new_id("d")));
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let src = tmp.join("document.docx");
        let result = to_docx(md, &src).and_then(|_| crate::docs::convert(&src, "pdf", &tmp)).and_then(|pdf| {
            std::fs::copy(&pdf, path).map(|_| ()).map_err(|e| e.to_string())
        });
        let _ = std::fs::remove_dir_all(&tmp);
        if result.is_ok() {
            return result;
        }
    }
    let bytes = pdf_builtin(md)?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Regular and bold system fonts with wide Unicode coverage (Vietnamese included).
const FONTS: &[(&str, &str)] = &[
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf"),
    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
    ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"),
    (r"C:\Windows\Fonts\arial.ttf", r"C:\Windows\Fonts\arialbd.ttf"),
    (r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\segoeuib.ttf"),
    ("/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf"),
    ("/Library/Fonts/Arial.ttf", "/Library/Fonts/Arial Bold.ttf"),
];

struct Font {
    data: Vec<u8>,
    name: String,
    used: std::collections::BTreeMap<u16, char>,
}

impl Font {
    fn load(path: &str, name: &str) -> Option<Font> {
        let data = std::fs::read(path).ok()?;
        ttf_parser::Face::parse(&data, 0).ok()?;
        Some(Font { data, name: name.into(), used: Default::default() })
    }
    fn face(&self) -> ttf_parser::Face<'_> {
        ttf_parser::Face::parse(&self.data, 0).expect("checked in load")
    }
    /// Glyph ids and the width of `text` at `size` pt.
    fn shape(&mut self, text: &str, size: f32) -> (Vec<u16>, f32) {
        let face = ttf_parser::Face::parse(&self.data, 0).expect("checked in load");
        let upem = face.units_per_em() as f32;
        let mut ids = Vec::new();
        let mut w = 0.0;
        for c in text.chars() {
            let c = if c == '\t' { ' ' } else { c };
            let g = face.glyph_index(c).or_else(|| face.glyph_index('?')).map(|g| g.0).unwrap_or(0);
            w += face.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0) as f32 * size / upem;
            self.used.entry(g).or_insert(c);
            ids.push(g);
        }
        (ids, w)
    }
}

struct Pdf {
    objects: Vec<Vec<u8>>,
}

impl Pdf {
    fn reserve(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }
    fn set(&mut self, id: usize, body: impl Into<Vec<u8>>) {
        self.objects[id - 1] = body.into();
    }
    fn add(&mut self, body: impl Into<Vec<u8>>) -> usize {
        let id = self.reserve();
        self.set(id, body);
        id
    }
    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let _ = z.write_all(data);
        let packed = z.finish().unwrap_or_default();
        let mut body = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", packed.len()).into_bytes();
        body.extend(packed);
        body.extend(b"\nendstream");
        self.add(body)
    }
    fn finish(self, root: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
            out.extend(o);
            out.extend(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1).into_bytes());
        for o in offsets {
            out.extend(format!("{o:010} 00000 n \n").into_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.objects.len() + 1).into_bytes());
        out
    }
}

/// One positioned piece of text.
struct Piece {
    font: usize,
    size: f32,
    x: f32,
    y: f32,
    glyphs: Vec<u16>,
}

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 56.0;

struct Layout {
    fonts: Vec<Font>,
    pages: Vec<Vec<Piece>>,
    lines: Vec<Vec<(f32, f32, f32, f32)>>,
    y: f32,
}

impl Layout {
    fn page(&mut self) -> &mut Vec<Piece> {
        self.pages.last_mut().expect("one page at least")
    }
    fn need(&mut self, h: f32) {
        if self.y - h < MARGIN {
            self.pages.push(Vec::new());
            self.lines.push(Vec::new());
            self.y = PAGE_H - MARGIN;
        }
    }
    /// Wrap styled text into the column from `x0`, `size` pt, `lead` line height.
    fn text(&mut self, sp: &[Span], x0: f32, size: f32, bold_all: bool) {
        let lead = size * 1.4;
        let right = PAGE_W - MARGIN;
        // Words keep their font; CJK text breaks between any two characters.
        let mut words: Vec<(String, usize)> = Vec::new();
        for s in sp {
            let f = if (s.bold || bold_all) && self.fonts.len() > 1 { 1 } else { 0 };
            let mut cur = String::new();
            for c in s.text.chars() {
                let cjk = ('\u{2E80}'..='\u{9FFF}').contains(&c) || ('\u{AC00}'..='\u{D7AF}').contains(&c) || ('\u{FF00}'..='\u{FFEF}').contains(&c);
                if c == ' ' || cjk {
                    if !cur.is_empty() {
                        words.push((std::mem::take(&mut cur), f));
                    }
                    words.push((c.to_string(), f));
                } else {
                    cur.push(c);
                }
            }
            if !cur.is_empty() {
                words.push((cur, f));
            }
        }
        self.need(lead);
        let mut x = x0;
        let mut at_line_start = true;
        for (w, f) in words {
            if w == " " && at_line_start {
                continue;
            }
            let (glyphs, width) = self.fonts[f].shape(&w, size);
            if x + width > right && !at_line_start {
                self.y -= lead;
                self.need(lead);
                x = x0;
                if w == " " {
                    continue;
                }
            }
            let y = self.y - size;
            self.page().push(Piece { font: f, size, x, y, glyphs });
            x += width;
            at_line_start = false;
        }
        self.y -= lead;
    }
    fn rule(&mut self, x0: f32, x1: f32) {
        self.need(10.0);
        let y = self.y - 4.0;
        self.lines.last_mut().expect("one page").push((x0, y, x1, y));
        self.y -= 10.0;
    }
}

pub fn pdf_builtin(md: &str) -> Result<Vec<u8>, String> {
    let (reg, bold) = FONTS
        .iter()
        .find(|(r, _)| Path::new(r).is_file())
        .ok_or("no usable font found for PDF (install LibreOffice, or the DejaVu or Noto fonts)")?;
    let mut fonts = vec![Font::load(reg, "HinaSans").ok_or("cannot read the system font")?];
    if let Some(b) = Font::load(bold, "HinaSans-Bold") {
        fonts.push(b);
    }
    let mut l = Layout { fonts, pages: vec![Vec::new()], lines: vec![Vec::new()], y: PAGE_H - MARGIN };
    for b in parse(md) {
        match b {
            Block::Heading(n, s) => {
                let size = [20.0, 16.0, 13.5, 12.0, 11.0, 11.0][(n as usize - 1).min(5)];
                l.y -= size * 0.5;
                l.need(size * 3.0);
                l.text(&s, MARGIN, size, true);
                l.y -= 2.0;
            }
            Block::Para(s) => {
                l.text(&s, MARGIN, 11.0, false);
                l.y -= 6.0;
            }
            Block::Item(m, s) => {
                let depth = (m.len() - m.trim_start().len()) as f32 / 2.0;
                let x = MARGIN + depth * 16.0;
                let marker = [Span { text: m.trim_start().to_string(), bold: false, italic: false, code: false }];
                // The marker, then the item text beside it on the same line.
                l.need(11.0 * 1.4);
                let y0 = l.y;
                l.text(&marker, x, 11.0, false);
                l.y = y0;
                l.text(&s, x + 18.0, 11.0, false);
                l.y -= 2.0;
            }
            Block::Code(c) => {
                for line in c.lines() {
                    // Keep the indentation (the wrapper drops ordinary spaces at line starts).
                    let indent = line.len() - line.trim_start_matches(' ').len();
                    let text = format!("{}{}", "\u{a0}".repeat(indent), &line[indent..]);
                    let sp = [Span { text, bold: false, italic: false, code: true }];
                    l.text(&sp, MARGIN + 10.0, 9.5, false);
                }
                l.y -= 6.0;
            }
            Block::Rule => l.rule(MARGIN, PAGE_W - MARGIN),
            Block::Table(rows) => {
                // Simple: one line per row, cells separated by a wide gap.
                for (i, r) in rows.iter().enumerate() {
                    let mut sp: Vec<Span> = Vec::new();
                    for (k, c) in r.iter().enumerate() {
                        if k > 0 {
                            sp.push(Span { text: "   │   ".into(), bold: false, italic: false, code: false });
                        }
                        sp.extend(c.iter().cloned().map(|mut s| {
                            s.bold |= i == 0;
                            s
                        }));
                    }
                    l.text(&sp, MARGIN, 10.5, false);
                    if i == 0 {
                        l.rule(MARGIN, PAGE_W - MARGIN);
                    }
                }
                l.y -= 6.0;
            }
        }
    }

    let mut pdf = Pdf { objects: Vec::new() };
    let catalog = pdf.reserve();
    let pages_id = pdf.reserve();
    let mut font_ids = Vec::new();
    for f in &l.fonts {
        let face = f.face();
        let upem = face.units_per_em() as f32;
        let scale = |v: i16| (v as f32 * 1000.0 / upem).round() as i32;
        let bb = face.global_bounding_box();
        let file = pdf.stream(&format!("/Length1 {}", f.data.len()), &f.data);
        let desc = pdf.add(format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
            scale(bb.x_min), scale(bb.y_min), scale(bb.x_max), scale(bb.y_max),
            scale(face.ascender()), scale(face.descender()), scale(face.capital_height().unwrap_or(face.ascender())),
            name = f.name,
        ));
        let widths: String = f
            .used
            .keys()
            .map(|&g| format!("{g} [{}]", (face.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or(0) as f32 * 1000.0 / upem).round()))
            .collect::<Vec<_>>()
            .join(" ");
        let cid = pdf.add(format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc} 0 R /DW 1000 /W [{widths}] /CIDToGIDMap /Identity >>",
            f.name
        ));
        // ToUnicode, so text can be copied and searched.
        let mut cmap = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let used: Vec<(&u16, &char)> = f.used.iter().collect();
        for chunk in used.chunks(100) {
            cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
            for (g, c) in chunk {
                let utf16: String = c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect();
                cmap.push_str(&format!("<{g:04X}> <{utf16}>\n"));
            }
            cmap.push_str("endbfchar\n");
        }
        cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let to_unicode = pdf.stream("", cmap.as_bytes());
        font_ids.push(pdf.add(format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {to_unicode} 0 R >>",
            f.name
        )));
    }
    let fonts_dict: String = font_ids.iter().enumerate().map(|(i, id)| format!("/F{i} {id} 0 R ")).collect();
    let mut kids = Vec::new();
    for (pi, pieces) in l.pages.iter().enumerate() {
        let mut c = String::new();
        for (x0, y0, x1, y1) in &l.lines[pi] {
            c.push_str(&format!("0.65 G 0.6 w {x0:.1} {y0:.1} m {x1:.1} {y1:.1} l S\n"));
        }
        c.push_str("0.1 g\n");
        for p in pieces {
            let hex: String = p.glyphs.iter().map(|g| format!("{g:04X}")).collect();
            c.push_str(&format!("BT /F{} {:.1} Tf {:.2} {:.2} Td <{hex}> Tj ET\n", p.font, p.size, p.x, p.y));
        }
        let content = pdf.stream("", c.as_bytes());
        kids.push(pdf.add(format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << {fonts_dict}>> >> /Contents {content} 0 R >>"
        )));
    }
    let kids_s: String = kids.iter().map(|k| format!("{k} 0 R ")).collect();
    pdf.set(pages_id, format!("<< /Type /Pages /Kids [{kids_s}] /Count {} >>", kids.len()));
    pdf.set(catalog, format!("<< /Type /Catalog /Pages {pages_id} 0 R >>"));
    Ok(pdf.finish(catalog))
}

// ---------- files ----------

/// Formats Hina can write.
pub const WRITE_EXTENSIONS: &[&str] = &["md", "markdown", "txt", "html", "htm", "docx", "pdf", "csv", "json"];

/// Write Markdown `content` to `path` in the format its extension names.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    match ext.as_str() {
        "docx" => to_docx(content, path),
        "pdf" => to_pdf(content, path),
        "html" | "htm" => {
            let title = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            std::fs::write(path, to_html(&title, content)).map_err(|e| e.to_string())
        }
        e if WRITE_EXTENSIONS.contains(&e) => std::fs::write(path, content).map_err(|e| e.to_string()),
        _ => Err(format!("I can write {} files, not .{ext}", WRITE_EXTENSIONS.join(", ."))),
    }
}

/// "report.docx" → "report (2).docx" … until the name is free.
pub fn free_name(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..10_000).map(|n| path.with_file_name(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap_or_else(|| path.to_path_buf())
}

/// Apply edits to `src` and save the result as `out` (may be the same file).
/// Returns how many replacements/appends were made and a note for Hina.
pub fn edit(src: &Path, out: &Path, edits: &[(String, String)], append: Option<&str>) -> Result<(usize, &'static str), String> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "docx" | "docm" => edit_docx(src, out, edits, append).map(|n| (n, "")),
        "pptx" => {
            if append.is_some() {
                return Err("I can't add slides; I can only replace text on them.".into());
            }
            crate::office::edit_pptx(src, out, edits).map(|n| (n, ""))
        }
        "xlsx" | "xlsm" => Err("For Excel files use read_tables to see the cell addresses, then edit_cells.".into()),
        "pdf" => {
            let text = pdf_extract::extract_text(src).map_err(|e| format!("cannot read PDF: {e}"))?;
            let (mut text, n) = apply_text_edits(&text, edits)?;
            if let Some(a) = append {
                text = format!("{}\n\n{a}\n", text.trim_end());
            }
            // Plain lines become paragraphs; the original layout and images are not kept.
            to_pdf(&text.replace('\n', "\n\n"), out)?;
            Ok((n + append.is_some() as usize, "The PDF was rebuilt from its text: the original layout, fonts and images are not kept."))
        }
        "md" | "markdown" | "txt" | "html" | "htm" | "csv" | "json" | "xml" | "yaml" | "yml" | "toml" | "ini" | "log" | "tex" | "srt" => {
            let text = std::fs::read_to_string(src).map_err(|e| e.to_string())?;
            let (mut text, n) = apply_text_edits(&text, edits)?;
            if let Some(a) = append {
                text = format!("{}\n\n{a}\n", text.trim_end());
            }
            std::fs::write(out, text).map_err(|e| e.to_string())?;
            Ok((n + append.is_some() as usize, ""))
        }
        _ => Err(format!(
            "I can't edit .{ext} files yet (only .docx, .pptx, .xlsx, .pdf and text files). I can write a new document instead."
        )),
    }
}

fn apply_text_edits(text: &str, edits: &[(String, String)]) -> Result<(String, usize), String> {
    let mut t = text.to_string();
    let mut n = 0;
    for (find, with) in edits {
        let k = t.matches(find.as_str()).count();
        if k == 0 {
            return Err(format!("\"{find}\" was not found in the document"));
        }
        n += k;
        t = t.replace(find.as_str(), with);
    }
    Ok((t, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "# Báo cáo tuần\n\nXin chào **Sếp** và *mọi người* — `code`.\nDòng nối.\n\n## Việc đã làm\n\n- Viết lịch\n  - Thêm bộ đếm\n1. Một\n2. Hai\n\n| Việc | Giờ |\n|---|---|\n| Code | 3 |\n\n```\nfn main() {}\n```\n\n---\n";

    #[test]
    fn parses_markdown() {
        let b = parse(MD);
        assert_eq!(b[0], Block::Heading(1, spans("Báo cáo tuần")));
        let Block::Para(p) = &b[1] else { panic!("{:?}", b[1]) };
        assert_eq!(plain(p), "Xin chào Sếp và mọi người — code. Dòng nối.");
        assert!(p.iter().any(|s| s.bold && s.text == "Sếp"));
        assert!(p.iter().any(|s| s.italic && s.text == "mọi người"));
        assert!(matches!(&b[3], Block::Item(m, _) if m == "•"));
        assert!(matches!(&b[4], Block::Item(m, _) if m == "  ◦"));
        assert!(matches!(&b[5], Block::Item(m, _) if m == "1."));
        let Block::Table(rows) = &b[7] else { panic!() };
        assert_eq!(rows.len(), 2, "separator row dropped");
        assert_eq!(b[8], Block::Code("fn main() {}".into()));
        assert_eq!(b[9], Block::Rule);
        // Lone stars in arithmetic and snake_case stay text.
        assert_eq!(plain(&spans("2 * 3 = my_var_name")), "2 * 3 = my_var_name");
    }

    #[test]
    fn docx_roundtrip_and_edit() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("r.docx");
        to_docx(MD, &p).unwrap();
        let text = crate::docs::extract(&p).unwrap();
        assert!(text.contains("Báo cáo tuần"));
        assert!(text.contains("Xin chào Sếp và mọi người"));
        assert!(text.contains("Code"));

        let out = tmp.path().join("r2.docx");
        // "Sếp và" spans a bold run and a plain run.
        let n = edit_docx(&p, &out, &[("Sếp và".into(), "Boss &".into())], Some("## Thêm\n\nĐoạn mới")).unwrap();
        assert_eq!(n, 2);
        let text = crate::docs::extract(&out).unwrap();
        assert!(text.contains("Xin chào Boss & mọi người"), "{text}");
        assert!(text.contains("Đoạn mới"));
        assert!(edit_docx(&p, &out, &[("không có".into(), "x".into())], None).is_err());
    }

    #[test]
    fn builtin_pdf_is_readable() {
        if !FONTS.iter().any(|(r, _)| Path::new(r).is_file()) {
            return; // no system font on this machine
        }
        let bytes = pdf_builtin(&format!("{MD}\n{}", "Đoạn dài để ngắt dòng. ".repeat(400))).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a.pdf");
        std::fs::write(&p, bytes).unwrap();
        let text = pdf_extract::extract_text(&p).unwrap();
        assert!(text.contains("Báo cáo tuần"), "{text}");
        assert!(text.contains("Đoạn dài"));
    }

    #[test]
    fn writes_text_formats_and_edits_them() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("n.md");
        write(&p, "hello world").unwrap();
        assert_eq!(free_name(&p), tmp.path().join("n (2).md"));
        let (n, _) = edit(&p, &p, &[("world".into(), "Hina".into())], Some("more")).unwrap();
        assert_eq!(n, 2);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "hello Hina\n\nmore\n");
        let h = tmp.path().join("n.html");
        write(&h, "# T\n\n- a\n- b").unwrap();
        let html = std::fs::read_to_string(&h).unwrap();
        assert!(html.contains("<h1>T</h1>") && html.contains("<ul>\n<li>a</li>\n<li>b</li>\n</ul>"));
        assert!(write(&tmp.path().join("x.exe"), "x").is_err());
        assert!(edit(&tmp.path().join("x.xlsx"), &p, &[], None).is_err());
    }
}

#[cfg(test)]
mod sample {
    /// `HINA_OUT=/some/dir cargo test sample -- --ignored` writes sample files to look at.
    #[test]
    #[ignore]
    fn write_samples() {
        let dir = std::path::PathBuf::from(std::env::var("HINA_OUT").unwrap());
        let md = "# Báo cáo tuần 49\n\nXin chào **Boss**, đây là *tóm tắt* công việc tuần này. Mọi thứ đều ổn — Hina đã kiểm tra `cargo test` và tất cả đều qua.\n\n## Việc đã làm\n\n- Thêm lịch công việc\n- Thêm bộ đếm giờ\n  - Chạy song song\n1. Một\n2. Hai\n\n| Việc | Giờ | Ghi chú |\n|---|---|---|\n| Code | 3 | ổn |\n| Test | 1.5 | chạy hết |\n\n```\nfn main() {\n    println!(\"hi\");\n}\n```\n\n---\n\nEnglish line, 日本語のテキスト, 中文.\n";
        super::to_docx(md, &dir.join("sample.docx")).unwrap();
        std::fs::write(dir.join("builtin.pdf"), super::pdf_builtin(md).unwrap()).unwrap();
        super::to_pdf(md, &dir.join("libreoffice.pdf")).unwrap();
    }
}
