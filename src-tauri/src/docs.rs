//! Plain text out of the documents people attach: Office (docx/pptx/xlsx),
//! OpenDocument (odt/odp/ods), RTF, EPUB, HTML, PDF and any plain-text file.
//! Old binary Office files (doc/ppt) go through LibreOffice when it is installed.

use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Extensions the attach picker offers (everything else that is plain text also works).
pub const DOC_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "docm", "dotx", "doc", "odt", "rtf", "pptx", "pptm", "ppsx", "potx", "ppt", "odp", "xlsx", "xlsm",
    "xlsb", "xls", "ods", "csv", "tsv", "epub", "html", "htm", "xhtml", "txt", "md", "markdown", "json", "xml", "yaml",
    "yml", "toml", "ini", "log", "srt", "vtt", "tex", "rs", "py", "js", "ts", "tsx", "jsx", "java", "c", "h", "cpp",
    "hpp", "cs", "go", "rb", "php", "sh", "sql", "css", "kt", "swift", "lua", "r", "m", "vue", "svelte",
];

const MAX_ROWS_PER_SHEET: usize = 2000;
const MAX_ZIP_ENTRY: u64 = 64 * 1024 * 1024;

/// Text of a document, by file extension. Errors are short, user-facing sentences.
pub fn extract(path: &Path) -> Result<String, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "pdf" => pdf(path),
        "docx" | "docm" | "dotx" | "dotm" => docx(path),
        "pptx" | "pptm" | "ppsx" | "potx" => pptx(path),
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => sheets(path),
        "odt" | "odp" | "ott" | "otp" => odf(path),
        "fodt" | "fodp" | "fods" => Ok(xml_text(&body_only(&read_lossy(path)?), &ODF)),
        "rtf" => Ok(rtf(&read_lossy(path)?)),
        "epub" => epub(path),
        "html" | "htm" | "xhtml" => Ok(html(&read_lossy(path)?)),
        "doc" | "ppt" | "pps" | "wpd" | "pages" => via_libreoffice(path),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" => {
            Err("images can't be read yet (only documents and text)".into())
        }
        _ => plain_text(path),
    }
}

// ---------- helpers ----------

fn read_lossy(path: &Path) -> Result<String, String> {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| e.to_string())
}

/// Any file that is really text (no NUL bytes, decodes as UTF-8).
fn plain_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let head = &bytes[..bytes.len().min(8192)];
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("?");
    if head.contains(&0) {
        return Err(format!("unsupported file type .{ext}"));
    }
    let text = String::from_utf8_lossy(&bytes);
    let bad = text.chars().filter(|&c| c == char::REPLACEMENT_CHARACTER).count();
    if bad * 100 > text.chars().count().max(1) {
        return Err(format!("unsupported file type .{ext}"));
    }
    Ok(text.into_owned())
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(f).map_err(|_| "the file is damaged or not a real Office/OpenDocument file".to_string())
}

fn zip_text(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let entry = z.by_name(name).ok()?;
    let mut s = String::new();
    entry.take(MAX_ZIP_ENTRY).read_to_string(&mut s).ok()?;
    Some(s)
}

fn names(z: &zip::ZipArchive<std::fs::File>) -> Vec<String> {
    z.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).collect()
}

/// Numbered entries like `ppt/slides/slide12.xml`, in number order.
fn numbered(z: &zip::ZipArchive<std::fs::File>, prefix: &str, suffix: &str) -> Vec<String> {
    let mut v: Vec<(u32, String)> = names(z)
        .into_iter()
        .filter_map(|n| {
            let num = n.strip_prefix(prefix)?.strip_suffix(suffix)?.parse().ok()?;
            Some((num, n.clone()))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, n)| n).collect()
}

/// What each XML element means for the text layout (matched on local names).
struct Layout<'a> {
    /// Ends a line (paragraph, heading).
    para: &'a [&'a str],
    /// Only text inside these counts; empty = all text counts.
    text: &'a [&'a str],
    tab: &'a [&'a str],
    br: &'a [&'a str],
    space: &'a [&'a str],
    /// Ends a table cell (written as a tab).
    cell: &'a [&'a str],
    /// Ends a table row (written as a line break).
    row: &'a [&'a str],
}

fn xml_text(xml: &str, l: &Layout) -> String {
    let mut r = Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut out = String::new();
    let mut inside = 0usize;
    let mut in_cell = 0usize;
    let counts = |inside: usize| l.text.is_empty() || inside > 0;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let n = e.local_name();
                let n = std::str::from_utf8(n.as_ref()).unwrap_or("");
                if l.text.contains(&n) {
                    inside += 1;
                } else if l.cell.contains(&n) {
                    in_cell += 1;
                }
            }
            Ok(Event::End(e)) => {
                let n = e.local_name();
                let n = std::str::from_utf8(n.as_ref()).unwrap_or("");
                if l.text.contains(&n) {
                    inside = inside.saturating_sub(1);
                } else if l.para.contains(&n) {
                    // Paragraphs inside a table cell stay on the row's line.
                    out.push(if in_cell > 0 { ' ' } else { '\n' });
                } else if l.cell.contains(&n) {
                    in_cell = in_cell.saturating_sub(1);
                    let trimmed = out.trim_end_matches(' ').len();
                    out.truncate(trimmed);
                    out.push('\t');
                } else if l.row.contains(&n) {
                    let trimmed = out.trim_end_matches(['\t', ' ']).len();
                    out.truncate(trimmed);
                    out.push('\n');
                }
            }
            Ok(Event::Empty(e)) => {
                let n = e.local_name();
                let n = std::str::from_utf8(n.as_ref()).unwrap_or("");
                if l.tab.contains(&n) {
                    out.push('\t');
                } else if l.br.contains(&n) || l.para.contains(&n) {
                    out.push('\n');
                } else if l.space.contains(&n) {
                    out.push(' ');
                }
            }
            Ok(Event::Text(t)) if counts(inside) => {
                if let Ok(s) = t.unescape() {
                    out.push_str(&s);
                }
            }
            Ok(Event::CData(t)) if counts(inside) => out.push_str(&String::from_utf8_lossy(&t)),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    tidy(&out)
}

/// Collapse runs of blank lines and trailing spaces.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_string()
}

// ---------- formats ----------

const WORD: Layout =
    Layout { para: &["p"], text: &["t"], tab: &["tab"], br: &["br", "cr"], space: &[], cell: &["tc"], row: &["tr"] };
const SLIDE: Layout =
    Layout { para: &["p"], text: &["t"], tab: &["tab"], br: &["br"], space: &[], cell: &["tc"], row: &["tr"] };
const ODF: Layout = Layout {
    para: &["p", "h", "page"],
    text: &[],
    tab: &["tab"],
    br: &["line-break"],
    space: &["s"],
    cell: &["table-cell"],
    row: &["table-row"],
};

fn docx(path: &Path) -> Result<String, String> {
    let mut z = open_zip(path)?;
    let body = zip_text(&mut z, "word/document.xml").ok_or("no text in this Word file")?;
    let mut out = xml_text(&body, &WORD);
    for extra in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(x) = zip_text(&mut z, extra) {
            let t = xml_text(&x, &WORD);
            if !t.is_empty() {
                out.push_str("\n\n[Notes]\n");
                out.push_str(&t);
            }
        }
    }
    Ok(out)
}

fn pptx(path: &Path) -> Result<String, String> {
    let mut z = open_zip(path)?;
    let slides = numbered(&z, "ppt/slides/slide", ".xml");
    if slides.is_empty() {
        return Err("no slides in this PowerPoint file".into());
    }
    let mut out = String::new();
    for (i, name) in slides.iter().enumerate() {
        let n = i + 1;
        let text = zip_text(&mut z, name).map(|x| xml_text(&x, &SLIDE)).unwrap_or_default();
        out.push_str(&format!("## Slide {n}\n{text}\n"));
        let notes = format!("ppt/notesSlides/notesSlide{n}.xml");
        if let Some(x) = zip_text(&mut z, &notes) {
            let t = xml_text(&x, &SLIDE);
            // Notes pages repeat the slide number; only keep real notes.
            if t.chars().filter(|c| c.is_alphabetic()).count() > 3 {
                out.push_str(&format!("Speaker notes: {t}\n"));
            }
        }
        out.push('\n');
    }
    Ok(tidy(&out))
}

fn odf(path: &Path) -> Result<String, String> {
    let mut z = open_zip(path)?;
    let content = zip_text(&mut z, "content.xml").ok_or("no text in this OpenDocument file")?;
    Ok(xml_text(&body_only(&content), &ODF))
}

/// The document body only (skips styles and metadata in flat OpenDocument files).
fn body_only(xml: &str) -> String {
    match (xml.find("<office:body"), xml.rfind("</office:body>")) {
        (Some(a), Some(b)) if a < b => format!("<r>{}</r>", &xml[a..b + "</office:body>".len()]),
        _ => xml.to_string(),
    }
}

fn sheets(path: &Path) -> Result<String, String> {
    use calamine::{Data, Reader as _};
    let mut wb = calamine::open_workbook_auto(path).map_err(|e| format!("cannot read spreadsheet: {e}"))?;
    let mut out = String::new();
    for name in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let mut rows = 0;
        let mut body = String::new();
        for row in range.rows() {
            if row.iter().all(|c| matches!(c, Data::Empty)) {
                continue;
            }
            if rows == MAX_ROWS_PER_SHEET {
                body.push_str(&format!("… ({} more rows)\n", range.height().saturating_sub(rows)));
                break;
            }
            let cells: Vec<String> = row
                .iter()
                .map(|c| match c {
                    Data::Empty => String::new(),
                    Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
                    other => other.to_string().replace(['\t', '\n'], " "),
                })
                .collect();
            body.push_str(cells.join("\t").trim_end());
            body.push('\n');
            rows += 1;
        }
        if rows > 0 {
            out.push_str(&format!("## Sheet: {name} ({rows} rows, tab-separated)\n{body}\n"));
        }
    }
    Ok(out)
}

fn epub(path: &Path) -> Result<String, String> {
    let mut z = open_zip(path)?;
    let mut pages: Vec<String> = names(&z)
        .into_iter()
        .filter(|n| {
            let l = n.to_lowercase();
            (l.ends_with(".xhtml") || l.ends_with(".html") || l.ends_with(".htm")) && !l.contains("nav") && !l.contains("toc")
        })
        .collect();
    pages.sort_by_key(|n| natural_key(n));
    let mut out = String::new();
    for p in pages {
        if let Some(x) = zip_text(&mut z, &p) {
            out.push_str(&html(&x));
            out.push_str("\n\n");
        }
    }
    Ok(tidy(&out))
}

fn natural_key(s: &str) -> Vec<(String, u64)> {
    let re = regex::Regex::new(r"(\D*)(\d*)").unwrap();
    re.captures_iter(s).map(|c| (c[1].to_string(), c[2].parse().unwrap_or(0))).collect()
}

/// Readable text from HTML: drop scripts/styles, block tags become line breaks.
pub fn html(src: &str) -> String {
    let re_drop = regex::Regex::new(r"(?is)<(script|style|head|svg|noscript)\b.*?</(script|style|head|svg|noscript)>").unwrap();
    let re_block = regex::Regex::new(r"(?i)<(br|/p|/div|/h[1-6]|/li|/tr|/section|/article|/blockquote|/pre)\b[^>]*>").unwrap();
    let re_cell = regex::Regex::new(r"(?i)</t[dh]>").unwrap();
    let re_li = regex::Regex::new(r"(?i)<li\b[^>]*>").unwrap();
    let re_tag = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
    let s = re_drop.replace_all(src, "");
    let s = re_block.replace_all(&s, "\n");
    let s = re_cell.replace_all(&s, "\t");
    let s = re_li.replace_all(&s, "\n• ");
    let s = re_tag.replace_all(&s, "");
    tidy(&decode_entities(&s))
}

fn decode_entities(s: &str) -> String {
    let re = regex::Regex::new(r"&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);").unwrap();
    re.replace_all(s, |c: &regex::Captures| {
        let e = &c[1];
        let ch = if let Some(h) = e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")) {
            u32::from_str_radix(h, 16).ok().and_then(char::from_u32)
        } else if let Some(d) = e.strip_prefix('#') {
            d.parse().ok().and_then(char::from_u32)
        } else {
            match e {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => None,
            }
        };
        ch.map(String::from).unwrap_or_else(|| c[0].to_string())
    })
    .into_owned()
}

/// Minimal RTF reader: text, paragraphs, \'hh and \uN characters; skips
/// font tables, pictures and other `{\*...}` destinations.
pub fn rtf(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    // depth at which an ignored group started, if inside one
    let mut skip_from: Option<usize> = None;
    let mut depth = 0usize;
    let mut uc_skip = 0usize;
    let mut bytes_pending: Vec<u8> = Vec::new();
    let flush = |pending: &mut Vec<u8>, out: &mut String| {
        if !pending.is_empty() {
            // Most RTF from Windows is cp1252; Latin-1 is close enough for text.
            out.extend(pending.iter().map(|&c| c as char));
            pending.clear();
        }
    };
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' => {
                depth += 1;
                i += 1;
                let ignorable = b.get(i..i + 2) == Some(b"\\*");
                let dest = ["\\fonttbl", "\\colortbl", "\\stylesheet", "\\info", "\\pict", "\\header", "\\footer"]
                    .iter()
                    .any(|d| src[i..].starts_with(d));
                if skip_from.is_none() && (ignorable || dest) {
                    skip_from = Some(depth);
                }
            }
            b'}' => {
                if skip_from == Some(depth) {
                    skip_from = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&n) = b.get(i) else { break };
                if n == b'\'' {
                    let hex = src.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 3;
                    if skip_from.is_none() {
                        if uc_skip > 0 {
                            uc_skip -= 1;
                        } else if let Some(h) = hex {
                            bytes_pending.push(h);
                        }
                    }
                    continue;
                }
                if !n.is_ascii_alphabetic() {
                    if skip_from.is_none() && matches!(n, b'\\' | b'{' | b'}') {
                        flush(&mut bytes_pending, &mut out);
                        out.push(n as char);
                    }
                    i += 1;
                    continue;
                }
                let start = i;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &src[start..i];
                let num_start = i;
                if i < b.len() && (b[i] == b'-' || b[i].is_ascii_digit()) {
                    i += 1;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let num: Option<i32> = src[num_start..i].parse().ok();
                if i < b.len() && b[i] == b' ' {
                    i += 1;
                }
                if skip_from.is_some() {
                    continue;
                }
                flush(&mut bytes_pending, &mut out);
                match word {
                    "par" | "line" | "row" | "sect" | "page" => out.push('\n'),
                    "tab" | "cell" => out.push('\t'),
                    "u" => {
                        if let Some(n) = num {
                            let code = if n < 0 { n + 65536 } else { n } as u32;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                            uc_skip = 1;
                        }
                    }
                    _ => {}
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                if skip_from.is_none() {
                    if uc_skip > 0 {
                        uc_skip -= 1;
                    } else {
                        flush(&mut bytes_pending, &mut out);
                        out.push(c as char);
                    }
                }
                i += 1;
            }
        }
    }
    flush(&mut bytes_pending, &mut out);
    tidy(&out)
}

/// Old binary formats (doc, ppt, …): convert with LibreOffice if it is installed.
fn via_libreoffice(path: &Path) -> Result<String, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let target = if matches!(ext.as_str(), "ppt" | "pps") { "pptx" } else { "docx" };
    if libreoffice().is_none() {
        return Err(format!(".{ext} is an old Office format: save it as .{target} (or install LibreOffice) and attach it again"));
    }
    let tmp = std::env::temp_dir().join(format!("hina-convert-{}", std::process::id()));
    let result = convert(path, target, &tmp).and_then(|c| if target == "pptx" { pptx(&c) } else { docx(&c) });
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// PDF text. Poppler's `pdftotext` is much faster on big PDFs (textbooks full of pictures);
/// the built-in reader is used when it is not installed or fails.
fn pdf(path: &Path) -> Result<String, String> {
    if let Some(bin) = which("pdftotext") {
        let out = std::process::Command::new(bin)
            .args(["-q", "-enc", "UTF-8"])
            .arg(path)
            .arg("-")
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(o) = out
            && o.status.success()
        {
            let text = String::from_utf8_lossy(&o.stdout).replace('\u{c}', "\n");
            if !text.trim().is_empty() {
                return Ok(text);
            }
        }
    }
    pdf_extract::extract_text(path).map_err(|e| format!("cannot read PDF: {e}"))
}

/// LibreOffice's program, if it is installed.
pub fn libreoffice() -> Option<PathBuf> {
    ["soffice", "libreoffice"]
        .into_iter()
        .find_map(which)
        .or_else(|| LIBREOFFICE_PATHS.iter().map(PathBuf::from).find(|p| p.is_file()))
}

/// Convert `path` to the `target` format (e.g. "docx", "pdf") into `outdir` with LibreOffice.
/// Uses its own LibreOffice profile in `outdir`, so it works while LibreOffice is open.
pub fn convert(path: &Path, target: &str, outdir: &Path) -> Result<PathBuf, String> {
    let bin = libreoffice().ok_or("LibreOffice is not installed")?;
    std::fs::create_dir_all(outdir).map_err(|e| e.to_string())?;
    // A file URL: file:///home/… on Linux/macOS, file:///C:/Users/… on Windows.
    let mut url_path = outdir.join("profile").display().to_string().replace('\\', "/");
    if !url_path.starts_with('/') {
        url_path.insert(0, '/');
    }
    let profile = format!("-env:UserInstallation=file://{url_path}");
    let mut child = std::process::Command::new(bin)
        .args([profile.as_str(), "--headless", "--convert-to", target, "--outdir"])
        .arg(outdir)
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start LibreOffice: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
            _ => {
                let _ = child.kill();
                return Err("LibreOffice took too long to convert the file".into());
            }
        }
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let converted = outdir.join(format!("{stem}.{target}"));
    if converted.exists() { Ok(converted) } else { Err("LibreOffice could not convert the file".into()) }
}

/// Where LibreOffice installs itself when it is not on PATH.
const LIBREOFFICE_PATHS: &[&str] = &[
    "/Applications/LibreOffice.app/Contents/MacOS/soffice",
    r"C:\Program Files\LibreOffice\program\soffice.exe",
    r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
];

fn which(bin: &str) -> Option<PathBuf> {
    let names = if cfg!(windows) { vec![format!("{bin}.exe"), bin.to_string()] } else { vec![bin.to_string()] };
    std::env::var_os("PATH")
        .and_then(|p| std::env::split_paths(&p).find_map(|d| names.iter().map(|n| d.join(n)).find(|p| p.is_file())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(path: &Path, files: &[(&str, &str)]) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        for (name, body) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn reads_docx_paragraphs_tables_and_entities() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.docx");
        let doc = r#"<w:document xmlns:w="x"><w:body>
            <w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve">Tom &amp; Jerry</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:r><w:instrText>PAGE</w:instrText><w:t>Bye</w:t></w:r></w:p>
        </w:body></w:document>"#;
        zip_with(&p, &[("word/document.xml", doc)]);
        let t = extract(&p).unwrap();
        assert!(t.contains("Hello\tTom & Jerry"), "{t}");
        assert!(t.contains("A1\tB1\n"), "a table row is one tab-separated line: {t:?}");
        assert!(t.contains("Bye"), "{t}");
        assert!(!t.contains("PAGE"), "field codes must not leak: {t}");
    }

    #[test]
    fn reads_pptx_slides_in_number_order_with_notes() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("deck.pptx");
        let slide = |s: &str| format!(r#"<p:sld xmlns:a="a" xmlns:p="p"><p:txBody><a:p><a:r><a:t>{s}</a:t></a:r></a:p></p:txBody></p:sld>"#);
        let (s1, s2, s10) = (slide("First"), slide("Second"), slide("Tenth"));
        let notes = slide("Remember to smile");
        zip_with(
            &p,
            &[
                ("ppt/slides/slide10.xml", &s10),
                ("ppt/slides/slide2.xml", &s2),
                ("ppt/slides/slide1.xml", &s1),
                ("ppt/notesSlides/notesSlide1.xml", &notes),
            ],
        );
        let t = extract(&p).unwrap();
        let (a, b, c) = (t.find("First").unwrap(), t.find("Second").unwrap(), t.find("Tenth").unwrap());
        assert!(a < b && b < c, "{t}");
        assert!(t.contains("Speaker notes: Remember to smile"), "{t}");
    }

    #[test]
    fn reads_odt() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.odt");
        let c = r#"<office:document-content xmlns:office="o" xmlns:text="t"><office:body><office:text>
            <text:h>Title</text:h><text:p>One<text:s/>two<text:tab/>three</text:p></office:text></office:body></office:document-content>"#;
        zip_with(&p, &[("content.xml", c)]);
        let t = extract(&p).unwrap();
        assert!(t.contains("Title\n") && t.contains("One two\tthree"), "{t}");
    }

    #[test]
    fn rtf_text_and_unicode() {
        let src = r"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\*\generator X;}\f0 Hello\par Caf\'e9 \u7841? done}";
        let t = rtf(src);
        assert_eq!(t, "Hello\nCafé ạ done");
    }

    #[test]
    fn html_drops_scripts_and_keeps_lines() {
        let t = html("<html><head><title>x</title></head><body><script>bad()</script><p>A &amp; B</p><ul><li>one</li><li>two</li></ul></body></html>");
        assert!(t.contains("A & B") && t.contains("• one") && t.contains("• two") && !t.contains("bad"), "{t}");
    }

    #[test]
    fn plain_text_fallback_and_binary_refusal() {
        let dir = tempfile::tempdir().unwrap();
        let code = dir.path().join("main.zig");
        std::fs::write(&code, "const x = 1;").unwrap();
        assert_eq!(extract(&code).unwrap(), "const x = 1;");
        let bin = dir.path().join("blob.bin");
        std::fs::write(&bin, [0u8, 1, 2, 3, 0, 255]).unwrap();
        assert!(extract(&bin).is_err());
    }

    /// Real files: `HINA_DOC_FIXTURES=/dir cargo test real_files -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_files() {
        let dir = std::env::var("HINA_DOC_FIXTURES").expect("set HINA_DOC_FIXTURES");
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        entries.sort();
        for p in entries {
            match extract(&p) {
                Ok(t) => println!("=== {} OK ({} chars)\n{}\n", p.display(), t.len(), t.chars().take(300).collect::<String>()),
                Err(e) => println!("=== {} ERR {e}\n", p.display()),
            }
        }
    }
}
