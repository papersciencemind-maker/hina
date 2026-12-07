//! Cell-level editing of Office files, keeping their formatting:
//! - Word: list the tables with cell coordinates and fill or change single cells
//!   (also empty ones, which find-and-replace can't reach);
//! - Excel: list cells by address (A1) and set values;
//! - PowerPoint: replace phrases on the slides.
//!
//! Only the changed parts of the file are rewritten; everything else is copied byte for byte.

use crate::writer::{replace_in_paragraphs, text_ranges, unesc, xml_esc};
use std::io::{Read, Write};
use std::path::Path;

const MAX_ENTRY: u64 = 64 * 1024 * 1024;

// ---------- zip helpers ----------

fn open(path: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(f).map_err(|_| "the file is damaged or not a real Office file".to_string())
}

/// Read one part of an Office file as text.
pub fn read_entry(path: &Path, name: &str) -> Result<String, String> {
    let mut z = open(path)?;
    let entry = z.by_name(name).map_err(|_| format!("{name} is missing"))?;
    let mut s = String::new();
    entry.take(MAX_ENTRY).read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
}

/// Copy `src` to `out` (may be the same file) with some parts replaced.
pub fn rewrite_zip(src: &Path, out: &Path, changed: &[(String, String)]) -> Result<(), String> {
    let mut zip = open(src)?;
    let tmp = out.with_extension("hina-tmp");
    let result = (|| {
        let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut w = zip::ZipWriter::new(f);
        for i in 0..zip.len() {
            let entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().map_err(|e| e.to_string())?.to_string();
            if let Some((_, text)) = changed.iter().find(|(n, _)| *n == name) {
                let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
                w.start_file(name, opt).map_err(|e| e.to_string())?;
                w.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
            } else {
                w.raw_copy_file(entry).map_err(|e| e.to_string())?;
            }
        }
        w.finish().map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())
}

/// Value of attribute `name` in an XML start tag.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut i = 0;
    while let Some(off) = tag[i..].find(name) {
        let s = i + off;
        let before = tag.as_bytes().get(s.wrapping_sub(1)).copied();
        let rest = &tag[s + name.len()..];
        if matches!(before, Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')) && rest.starts_with("=\"") {
            let v = &rest[2..];
            return v.find('"').map(|e| unesc(&v[..e]));
        }
        i = s + name.len();
    }
    None
}

/// The start tag beginning at `at` (up to and including `>`).
fn tag_at(xml: &str, at: usize) -> &str {
    let end = xml[at..].find('>').map(|e| at + e + 1).unwrap_or(xml.len());
    &xml[at..end]
}

/// Element name right after `<` (or `</`) at `at`.
fn name_at(xml: &str, at: usize) -> &str {
    let s = &xml[at + 1..];
    let s = s.strip_prefix('/').unwrap_or(s);
    let end = s.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(s.len());
    &s[..end]
}

// ---------- Word tables ----------

#[derive(Debug, Clone)]
pub struct Cell {
    /// Byte range of the cell's content (between `<w:tc>` and `</w:tc>`).
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub rows: Vec<Vec<Cell>>,
}

/// All tables of a Word body, in the order they start (nested tables too). Rows and cells are
/// numbered as they appear in the file, so a merged cell counts once per `<w:tc>`.
pub fn docx_tables(xml: &str) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut open_tables: Vec<usize> = Vec::new();
    let mut open_cells: Vec<(usize, usize)> = Vec::new(); // (table, content start)
    let mut i = 0;
    while let Some(off) = xml[i..].find('<') {
        let at = i + off;
        let closing = xml[at..].starts_with("</");
        let name = name_at(xml, at);
        let tag = tag_at(xml, at);
        let self_closing = tag.ends_with("/>");
        match (name, closing) {
            ("w:tbl", false) if !self_closing => {
                tables.push(Table::default());
                open_tables.push(tables.len() - 1);
            }
            ("w:tbl", true) => {
                open_tables.pop();
            }
            ("w:tr", false) if !self_closing => {
                if let Some(&t) = open_tables.last() {
                    tables[t].rows.push(Vec::new());
                }
            }
            ("w:tc", false) if !self_closing => {
                if let Some(&t) = open_tables.last() {
                    open_cells.push((t, at + tag.len()));
                }
            }
            ("w:tc", true) => {
                if let Some((t, start)) = open_cells.pop()
                    && let Some(row) = tables[t].rows.last_mut()
                {
                    row.push(Cell { start, end: at });
                }
            }
            _ => {}
        }
        i = at + tag.len().max(1);
    }
    tables
}

/// The text of a cell: its paragraphs joined by " / ".
pub fn cell_text(inner: &str) -> String {
    let mut parts = Vec::new();
    let mut rest = inner;
    while let Some(pe) = rest.find("</w:p>") {
        let p = &rest[..pe];
        let t: String = text_ranges(p, "w").iter().map(|&(a, b)| unesc(&p[a..b])).collect();
        if !t.trim().is_empty() {
            parts.push(t.trim().to_string());
        }
        rest = &rest[pe + 6..];
    }
    parts.join(" / ")
}

/// "merged with the cell above" / "spans 2 columns" for a cell, if any.
fn cell_note(inner: &str) -> Option<String> {
    let pr_end = inner.find("</w:tcPr>").unwrap_or(0);
    let pr = &inner[..pr_end];
    let mut notes = Vec::new();
    if let Some(at) = pr.find("<w:vMerge") {
        let tag = tag_at(pr, at);
        if attr(tag, "w:val").as_deref() != Some("restart") {
            notes.push("merged with the cell above".to_string());
        }
    }
    if let Some(at) = pr.find("<w:gridSpan")
        && let Some(n) = attr(tag_at(pr, at), "w:val").filter(|n| n != "1")
    {
        notes.push(format!("spans {n} columns"));
    }
    (!notes.is_empty()).then(|| notes.join(", "))
}

/// Tables `first..=last` (1-based) as text with cell coordinates, for Hina to read.
pub fn describe_docx_tables(xml: &str, first: usize, last: usize, max_chars: usize) -> String {
    let tables = docx_tables(xml);
    if tables.is_empty() {
        return "This document has no tables.".into();
    }
    let mut out = format!("{} table(s). Cells are written [R<row> C<cell>]; empty cells show as (empty).\n", tables.len());
    for (ti, t) in tables.iter().enumerate().skip(first.saturating_sub(1)).take(last.saturating_sub(first.max(1)) + 1) {
        let widest = t.rows.iter().map(Vec::len).max().unwrap_or(0);
        out.push_str(&format!("\n## Table {} ({} rows, up to {} cells per row)\n", ti + 1, t.rows.len(), widest));
        for (ri, row) in t.rows.iter().enumerate() {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(ci, c)| {
                    let inner = &xml[c.start..c.end];
                    let text = cell_text(inner);
                    let text = if text.is_empty() { "(empty)".to_string() } else { text };
                    match cell_note(inner) {
                        Some(n) => format!("[R{} C{}] {text} ({n})", ri + 1, ci + 1),
                        None => format!("[R{} C{}] {text}", ri + 1, ci + 1),
                    }
                })
                .collect();
            out.push_str(&cells.join(" | "));
            out.push('\n');
        }
        if out.chars().count() > max_chars {
            out.push_str(&format!(
                "\n… stopped at table {} of {}: read the rest with first = {}.",
                ti + 1,
                tables.len(),
                ti + 2
            ));
            break;
        }
    }
    out
}

/// Run properties to use for new text in a paragraph: those of its first run, else the
/// paragraph mark's (what Word would use when typing into the empty cell).
fn run_props(p: &str) -> String {
    let run = p.find("<w:r>").into_iter().chain(p.find("<w:r ")).min();
    if let Some(r) = run {
        let body = &p[r + tag_at(p, r).len()..];
        if body.starts_with("<w:rPr/>") {
            return String::new();
        }
        if body.starts_with("<w:rPr") && let Some(e) = body.find("</w:rPr>") {
            return body[..e + 8].to_string();
        }
        return String::new();
    }
    let ppr_end = p.find("</w:pPr>").unwrap_or(0);
    let ppr = &p[..ppr_end];
    match (ppr.find("<w:rPr>"), ppr.find("</w:rPr>")) {
        (Some(a), Some(b)) if a < b => ppr[a..b + 8].to_string(),
        _ => String::new(),
    }
}

/// End of the last paragraph in a cell, scanning from the first one at `from`.
fn paragraphs_end(inner: &str, from: usize) -> usize {
    let mut i = from;
    let mut end = from;
    while let Some(off) = inner[i..].find("<w:p") {
        let at = i + off;
        if name_at(inner, at) != "w:p" {
            i = at + 4;
            continue;
        }
        end = element_end(inner, at, "w:p");
        i = end;
    }
    end
}

/// New content for a cell holding `text` (one paragraph per line), keeping the cell's own
/// properties and the look of its first paragraph.
fn fill_cell(inner: &str, text: &str) -> Result<String, String> {
    if inner.contains("<w:tbl>") || inner.contains("<w:tbl ") {
        return Err("that cell contains another table; fill the inner table's cells instead".into());
    }
    let ps = inner.find("<w:p>").into_iter().chain(inner.find("<w:p ")).min();
    let (head, tail, p_open, ppr, rpr) = match ps {
        Some(ps) => {
            let last_end = paragraphs_end(inner, ps);
            let p_tag = tag_at(inner, ps);
            let self_closing = p_tag.ends_with("/>");
            let p_open = if self_closing { format!("{}>", p_tag.trim_end_matches("/>").trim_end()) } else { p_tag.to_string() };
            let body = ps + p_tag.len();
            let p = if self_closing { "" } else { &inner[body..inner[body..].find("</w:p>").map_or(body, |e| body + e)] };
            let ppr = if p.starts_with("<w:pPr/>") {
                "<w:pPr/>".to_string()
            } else if p.starts_with("<w:pPr") {
                p.find("</w:pPr>").map(|e| p[..e + 8].to_string()).unwrap_or_default()
            } else {
                String::new()
            };
            (&inner[..ps], &inner[last_end..], p_open, ppr, run_props(p))
        }
        None => (inner, "", "<w:p>".to_string(), String::new(), String::new()),
    };
    let mut out = String::from(head);
    let lines: Vec<&str> = if text.is_empty() { vec![""] } else { text.split('\n').collect() };
    for line in lines {
        out.push_str(&p_open);
        out.push_str(&ppr);
        if !line.is_empty() {
            out.push_str(&format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#, xml_esc(line)));
        }
        out.push_str("</w:p>");
    }
    out.push_str(tail);
    Ok(out)
}

/// One cell to fill in a Word table (1-based numbers).
#[derive(Debug, Clone)]
pub struct DocxCell {
    pub table: usize,
    pub row: usize,
    pub col: usize,
    pub text: String,
}

/// Fill cells in `document.xml`. All coordinates are checked before anything changes.
pub fn fill_docx_cells(xml: &str, cells: &[DocxCell]) -> Result<String, String> {
    let tables = docx_tables(xml);
    let mut targets: Vec<(usize, usize, &str)> = Vec::new();
    for c in cells {
        let t = tables
            .get(c.table.wrapping_sub(1))
            .ok_or_else(|| format!("there is no table {} (the document has {})", c.table, tables.len()))?;
        let row = t.rows.get(c.row.wrapping_sub(1)).ok_or_else(|| format!("table {} has {} rows, not {}", c.table, t.rows.len(), c.row))?;
        let cell = row
            .get(c.col.wrapping_sub(1))
            .ok_or_else(|| format!("row {} of table {} has {} cells, not {}", c.row, c.table, row.len(), c.col))?;
        // The same cell twice: the last one wins.
        targets.retain(|(s, _, _)| *s != cell.start);
        targets.push((cell.start, cell.end, c.text.as_str()));
    }
    targets.sort_by_key(|t| std::cmp::Reverse(t.0));
    let mut out = xml.to_string();
    for (s, e, text) in targets {
        let new = fill_cell(&xml[s..e], text)?;
        out.replace_range(s..e, &new);
    }
    Ok(out)
}

// ---------- Excel ----------

/// "AB" → 28 (1-based).
fn col_number(letters: &str) -> Option<u32> {
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    letters.chars().try_fold(0u32, |n, c| c.is_ascii_alphabetic().then(|| n * 26 + (c.to_ascii_uppercase() as u32 - 'A' as u32 + 1)))
}

/// 28 → "AB".
pub fn col_letters(mut n: u32) -> String {
    let mut s = Vec::new();
    while n > 0 {
        let r = (n - 1) % 26;
        s.push((b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    s.iter().rev().collect()
}

/// "B3" → (2, 3).
pub fn parse_ref(r: &str) -> Option<(u32, u32)> {
    let r = r.trim().replace('$', "");
    let split = r.find(|c: char| c.is_ascii_digit())?;
    let col = col_number(&r[..split])?;
    let row: u32 = r[split..].parse().ok()?;
    (row > 0).then_some((col, row))
}

/// The worksheet part for sheet `name` (the first sheet when `None`).
fn sheet_part(path: &Path, name: Option<&str>) -> Result<(String, String), String> {
    let wb = read_entry(path, "xl/workbook.xml").map_err(|_| "not an Excel workbook (.xlsx)".to_string())?;
    let rels = read_entry(path, "xl/_rels/workbook.xml.rels")?;
    let mut sheets = Vec::new();
    let mut i = 0;
    while let Some(off) = wb[i..].find("<sheet ") {
        let at = i + off;
        let tag = tag_at(&wb, at);
        let id = attr(tag, "r:id").or_else(|| {
            // Any prefix for the relationships namespace.
            tag.split_whitespace().find(|a| a.contains(":id=\"")).and_then(|a| a.split('"').nth(1).map(String::from))
        });
        if let (Some(n), Some(id)) = (attr(tag, "name"), id) {
            sheets.push((n, id));
        }
        i = at + tag.len();
    }
    let (sheet_name, id) = match name {
        Some(n) => sheets
            .iter()
            .find(|(s, _)| s == n)
            .or_else(|| sheets.iter().find(|(s, _)| s.eq_ignore_ascii_case(n.trim())))
            .cloned()
            .ok_or_else(|| format!("no sheet \"{n}\"; the sheets are: {}", sheets.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ")))?,
        None => sheets.first().cloned().ok_or("the workbook has no sheets")?,
    };
    let mut i = 0;
    while let Some(off) = rels[i..].find("<Relationship ") {
        let at = i + off;
        let tag = tag_at(&rels, at);
        if attr(tag, "Id").as_deref() == Some(id.as_str())
            && let Some(target) = attr(tag, "Target")
        {
            let part = match target.strip_prefix('/') {
                Some(abs) => abs.to_string(),
                None => format!("xl/{target}"),
            };
            return Ok((sheet_name, part));
        }
        i = at + tag.len();
    }
    Err(format!("sheet \"{sheet_name}\" is missing from the file"))
}

/// The XML for cell `r` with `value`: a number when it looks like one, else text.
fn cell_xml(r: &str, style: Option<&str>, value: &str) -> String {
    let s = style.map(|s| format!(r#" s="{s}""#)).unwrap_or_default();
    let v = value.trim();
    if value.is_empty() {
        return format!(r#"<c r="{r}"{s}/>"#);
    }
    let numeric = v.parse::<f64>().is_ok_and(f64::is_finite)
        && !v.starts_with('+')
        && !(v.len() > 1 && v.starts_with('0') && !v.starts_with("0."))
        && !v.contains(['e', 'E', 'x', 'X'])
        && v == value;
    if numeric {
        format!(r#"<c r="{r}"{s}><v>{v}</v></c>"#)
    } else {
        format!(r#"<c r="{r}"{s} t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#, xml_esc(value))
    }
}

/// End (exclusive) of the element starting at `at`.
fn element_end(xml: &str, at: usize, name: &str) -> usize {
    let tag = tag_at(xml, at);
    if tag.ends_with("/>") {
        return at + tag.len();
    }
    let close = format!("</{name}>");
    xml[at..].find(&close).map(|e| at + e + close.len()).unwrap_or(xml.len())
}

/// Set one cell in a worksheet's XML, keeping its style.
pub fn set_cell(sheet: &str, col: u32, row: u32, value: &str) -> Result<String, String> {
    if value.trim_start().starts_with('=') {
        return Err("formulas can't be written yet; write the value instead".into());
    }
    let r = format!("{}{row}", col_letters(col));
    let mut xml = sheet.to_string();
    let sd = xml.find("<sheetData").ok_or("broken worksheet (no sheetData)")?;
    if tag_at(&xml, sd).ends_with("/>") {
        let len = tag_at(&xml, sd).len();
        xml.replace_range(sd..sd + len, "<sheetData></sheetData>");
    }
    let body_start = sd + tag_at(&xml, sd).len();
    let body_end = xml.find("</sheetData>").ok_or("broken worksheet")?;

    // Find the row.
    let mut i = body_start;
    let mut prev_row = 0;
    while let Some(off) = xml[i..body_end].find("<row") {
        let at = i + off;
        if name_at(&xml, at) != "row" {
            i = at + 4;
            continue;
        }
        let tag = tag_at(&xml, at).to_string();
        let n: u32 = attr(&tag, "r").and_then(|v| v.parse().ok()).unwrap_or(prev_row + 1);
        prev_row = n;
        let end = element_end(&xml, at, "row");
        if n == row {
            if tag.ends_with("/>") {
                let open = format!("{}>", tag.trim_end_matches("/>").trim_end());
                xml.replace_range(at..at + tag.len(), &format!("{open}{}</row>", cell_xml(&r, None, value)));
                return Ok(xml);
            }
            // Find the cell in the row.
            let row_body = at + tag.len();
            let row_close = end - "</row>".len();
            let mut j = row_body;
            let mut prev_col = 0;
            while let Some(off) = xml[j..row_close].find("<c") {
                let c_at = j + off;
                if name_at(&xml, c_at) != "c" {
                    j = c_at + 2;
                    continue;
                }
                let c_tag = tag_at(&xml, c_at).to_string();
                let c_col = attr(&c_tag, "r").and_then(|v| parse_ref(&v)).map(|(c, _)| c).unwrap_or(prev_col + 1);
                prev_col = c_col;
                let c_end = element_end(&xml, c_at, "c");
                if c_col == col {
                    let style = attr(&c_tag, "s");
                    xml.replace_range(c_at..c_end, &cell_xml(&r, style.as_deref(), value));
                    return Ok(xml);
                }
                if c_col > col {
                    xml.insert_str(c_at, &cell_xml(&r, None, value));
                    return Ok(xml);
                }
                j = c_end;
            }
            xml.insert_str(row_close, &cell_xml(&r, None, value));
            return Ok(xml);
        }
        if n > row {
            xml.insert_str(at, &format!(r#"<row r="{row}">{}</row>"#, cell_xml(&r, None, value)));
            return Ok(xml);
        }
        i = end;
    }
    xml.insert_str(body_end, &format!(r#"<row r="{row}">{}</row>"#, cell_xml(&r, None, value)));
    Ok(xml)
}

/// One cell to set in a workbook.
#[derive(Debug, Clone)]
pub struct SheetCell {
    pub sheet: Option<String>,
    pub cell: String,
    pub text: String,
}

/// Set cells in an .xlsx file and save it as `out`.
pub fn fill_xlsx(src: &Path, out: &Path, cells: &[SheetCell]) -> Result<usize, String> {
    let mut parts: Vec<(String, String)> = Vec::new();
    for c in cells {
        let (_, part) = sheet_part(src, c.sheet.as_deref())?;
        let (col, row) = parse_ref(&c.cell).ok_or_else(|| format!("\"{}\" is not a cell address like B3", c.cell))?;
        let idx = match parts.iter().position(|(p, _)| *p == part) {
            Some(i) => i,
            None => {
                parts.push((part.clone(), read_entry(src, &part)?));
                parts.len() - 1
            }
        };
        parts[idx].1 = set_cell(&parts[idx].1, col, row, &c.text)?;
    }
    rewrite_zip(src, out, &parts)?;
    Ok(cells.len())
}

/// Cells of each sheet with their addresses, for Hina to read.
pub fn describe_xlsx(path: &Path, max_chars: usize) -> Result<String, String> {
    use calamine::{Data, Reader as _};
    let mut wb = calamine::open_workbook_auto(path).map_err(|e| format!("cannot read spreadsheet: {e}"))?;
    let mut out = String::from("Cells are written <address>=<value>; empty cells inside a used row show as <address>=(empty).\n");
    for name in wb.sheet_names().to_vec() {
        let Ok(range) = wb.worksheet_range(&name) else { continue };
        let (r0, c0) = range.start().unwrap_or((0, 0));
        out.push_str(&format!("\n## Sheet: {name}\n"));
        for (ri, row) in range.rows().enumerate() {
            if row.iter().all(|c| matches!(c, Data::Empty)) {
                continue;
            }
            // Every column of the used area, so empty cells to fill have an address too.
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(ci, c)| {
                    let addr = format!("{}{}", col_letters(c0 + ci as u32 + 1), r0 + ri as u32 + 1);
                    let v = match c {
                        Data::Empty => "(empty)".to_string(),
                        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
                        other => other.to_string().replace(['\t', '\n'], " "),
                    };
                    format!("{addr}={v}")
                })
                .collect();
            out.push_str(&cells.join(" | "));
            out.push('\n');
            if out.chars().count() > max_chars {
                out.push_str("… (stopped: too many cells)\n");
                return Ok(out);
            }
        }
    }
    Ok(out)
}

// ---------- PowerPoint ----------

/// Replace phrases on every slide (and in the notes). Each phrase must occur somewhere.
pub fn edit_pptx(src: &Path, out: &Path, edits: &[(String, String)]) -> Result<usize, String> {
    let z = open(src)?;
    let mut names: Vec<String> = z
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .filter(|n| (n.starts_with("ppt/slides/slide") || n.starts_with("ppt/notesSlides/notesSlide")) && n.ends_with(".xml"))
        .collect();
    names.sort();
    drop(z);
    let mut parts: Vec<(String, String)> = Vec::new();
    for n in &names {
        parts.push((n.clone(), read_entry(src, n)?));
    }
    let mut count = 0;
    for (find, with) in edits {
        let n: usize = parts.iter_mut().map(|(_, xml)| replace_in_paragraphs(xml, "a", find, with)).sum();
        if n == 0 {
            return Err(format!("\"{find}\" was not found on the slides"));
        }
        count += n;
    }
    rewrite_zip(src, out, &parts)?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = concat!(
        r#"<w:document><w:body><w:p><w:r><w:t>Lịch</w:t></w:r></w:p>"#,
        r#"<w:tbl><w:tblPr/><w:tr><w:tc><w:tcPr><w:tcW w:w="900"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Thứ</w:t></w:r></w:p></w:tc>"#,
        r#"<w:tc><w:p><w:r><w:t>Bài dạy</w:t></w:r></w:p></w:tc></w:tr>"#,
        r#"<w:tr><w:tc><w:p><w:r><w:t>2</w:t></w:r></w:p></w:tc>"#,
        r#"<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w:rsidR="1"><w:pPr><w:jc w:val="center"/><w:rPr><w:sz w:val="26"/></w:rPr></w:pPr></w:p></w:tc></w:tr></w:tbl>"#,
        r#"<w:sectPr/></w:body></w:document>"#
    );

    #[test]
    fn lists_word_tables_with_coordinates() {
        let t = docx_tables(DOC);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].rows.len(), 2);
        let d = describe_docx_tables(DOC, 1, usize::MAX, 10_000);
        assert!(d.contains("[R1 C1] Thứ | [R1 C2] Bài dạy"), "{d}");
        assert!(d.contains("[R2 C2] (empty) (merged with the cell above)"), "{d}");
    }

    #[test]
    fn fills_an_empty_cell_with_its_paragraph_look() {
        let out = fill_docx_cells(DOC, &[DocxCell { table: 1, row: 2, col: 2, text: "Unit 1 & 2\nGetting started".into() }]).unwrap();
        // The paragraph's alignment and the paragraph mark's font size are kept.
        assert!(out.contains(r#"<w:p w:rsidR="1"><w:pPr><w:jc w:val="center"/><w:rPr><w:sz w:val="26"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="26"/></w:rPr><w:t xml:space="preserve">Unit 1 &amp; 2</w:t></w:r></w:p>"#), "{out}");
        assert!(out.contains("Getting started"));
        assert!(out.contains("<w:vMerge/>"), "cell properties stay");
        let t = docx_tables(&out);
        assert_eq!(cell_text(&out[t[0].rows[1][1].start..t[0].rows[1][1].end]), "Unit 1 & 2 / Getting started");
    }

    #[test]
    fn replaces_a_filled_cell_keeping_bold() {
        let out = fill_docx_cells(DOC, &[DocxCell { table: 1, row: 1, col: 1, text: "Ngày".into() }]).unwrap();
        assert!(out.contains(r#"<w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Ngày</w:t></w:r>"#), "{out}");
        assert!(!out.contains("Thứ"));
        assert!(out.contains("<w:tcW w:w=\"900\"/>"));
    }

    #[test]
    fn bad_cell_coordinates_change_nothing() {
        let e = fill_docx_cells(DOC, &[DocxCell { table: 1, row: 1, col: 1, text: "x".into() }, DocxCell { table: 1, row: 9, col: 1, text: "y".into() }]);
        assert!(e.unwrap_err().contains("has 2 rows"));
        assert!(fill_docx_cells(DOC, &[DocxCell { table: 2, row: 1, col: 1, text: "x".into() }]).is_err());
    }

    #[test]
    fn cell_addresses() {
        assert_eq!(parse_ref("B3"), Some((2, 3)));
        assert_eq!(parse_ref("$AB$12"), Some((28, 12)));
        assert_eq!(parse_ref("3B"), None);
        assert_eq!(col_letters(28), "AB");
        assert_eq!(col_letters(26), "Z");
    }

    #[test]
    fn sets_excel_cells_in_order() {
        let sheet = r#"<worksheet><sheetData><row r="1"><c r="A1" s="3" t="s"><v>0</v></c><c r="C1"><v>5</v></c></row><row r="4"/></sheetData></worksheet>"#;
        let s = set_cell(sheet, 1, 1, "Tên").unwrap();
        assert!(s.contains(r#"<c r="A1" s="3" t="inlineStr"><is><t xml:space="preserve">Tên</t></is></c>"#), "{s}");
        let s = set_cell(&s, 2, 1, "7").unwrap();
        assert!(s.contains(r#"</c><c r="B1"><v>7</v></c><c r="C1">"#), "{s}");
        let s = set_cell(&s, 1, 3, "0123").unwrap();
        assert!(s.contains(r#"<row r="3"><c r="A3" t="inlineStr"><is><t xml:space="preserve">0123</t></is></c></row><row r="4"/>"#), "{s}");
        let s = set_cell(&s, 2, 4, "1.5").unwrap();
        assert!(s.contains(r#"<row r="4"><c r="B4"><v>1.5</v></c></row>"#), "{s}");
        let s = set_cell(&s, 1, 9, "x").unwrap();
        assert!(s.contains(r#"<row r="9"><c r="A9" t="inlineStr"><is><t xml:space="preserve">x</t></is></c></row></sheetData>"#), "{s}");
        assert!(set_cell(&s, 1, 1, "=SUM(A1:A2)").is_err());
        let empty = set_cell("<worksheet><sheetData/></worksheet>", 2, 2, "a").unwrap();
        assert!(empty.contains(r#"<sheetData><row r="2"><c r="B2" t="inlineStr">"#), "{empty}");
    }

    #[test]
    fn pptx_text_is_replaced_without_word_attributes() {
        let mut x = r#"<p:sld><a:p><a:r><a:rPr lang="en"/><a:t>Hello </a:t></a:r><a:r><a:t>world</a:t></a:r></a:p></p:sld>"#.to_string();
        assert_eq!(replace_in_paragraphs(&mut x, "a", "Hello world", "Xin chào"), 1);
        assert!(x.contains("<a:t>Xin chào</a:t>"), "{x}");
        assert!(!x.contains("xml:space"));
    }
}

/// Real files made by LibreOffice: `HINA_OFFICE_DIR=… cargo test office_real -- --ignored`.
#[cfg(test)]
mod real_files {
    use super::*;

    #[test]
    #[ignore]
    fn office_real() {
        let dir = std::path::PathBuf::from(std::env::var("HINA_OFFICE_DIR").unwrap());
        let doc = dir.join("lich.docx");
        let xml = read_entry(&doc, "word/document.xml").unwrap();
        println!("{}", describe_docx_tables(&xml, 1, usize::MAX, 40_000));
        let new = fill_docx_cells(&xml, &[
            DocxCell { table: 1, row: 2, col: 3, text: "Unit 1: Life stories".into() },
            DocxCell { table: 1, row: 3, col: 3, text: "Unit 2 – Getting started\nTiết 2".into() },
        ])
        .unwrap();
        rewrite_zip(&doc, &dir.join("lich_out.docx"), &[("word/document.xml".to_string(), new)]).unwrap();
        let x = dir.join("diem.xlsx");
        println!("{}", describe_xlsx(&x, 40_000).unwrap());
        let cells = |c: &str, t: &str| SheetCell { sheet: None, cell: c.into(), text: t.into() };
        fill_xlsx(&x, &dir.join("diem_out.xlsx"), &[cells("B3", "9.5"), cells("C2", "Giỏi"), cells("C3", "Xuất sắc"), cells("A5", "Tổng")]).unwrap();
    }
}
