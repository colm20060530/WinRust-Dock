use super::*;
use calamine::Reader;
use std::fmt::Write;
use std::io::{Error, Result};

fn xml(s: &str, out: &mut String) -> Result<()> {
    let doc = roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 300000,
            ..Default::default()
        },
    )
    .map_err(Error::other)?;
    for edge in doc.root().descendants() {
        if out.len() > 750000 {
            break;
        }
        match edge {
            n if n.is_text() => {
                let t = n.text().unwrap_or_default();
                if !t.trim().is_empty()
                    && !n
                        .ancestors()
                        .any(|a| matches!(a.tag_name().name(), "style" | "script" | "instrText" | "del" | "head"))
                {
                    out.push_str(t);
                }
            }
            n if n.is_element() => match n.tag_name().name() {
                "p" | "br" | "h" | "div" | "li" | "h1" | "h2" | "tr" | "line-break" => out.push('\n'),
                "tab" | "td" | "tc" => out.push('\t'),
                _ => (),
            },
            _ => (),
        }
    }
    Ok(())
}

fn package(p: &Path, ext: &str) -> Result<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p)?).map_err(Error::other)?;
    let mut names: Vec<_> = z
        .file_names()
        .take(10000)
        .flatten()
        .filter(|s| match ext {
            "docx" | "docm" | "dotx" | "dotm" => s.as_ref() == "word/document.xml",
            "pptx" | "pptm" | "ppsx" | "potx" | "ppsm" => s.starts_with("ppt/slides/slide") && s.ends_with(".xml"),
            "epub" => s.ends_with(".xhtml") || s.ends_with(".html"),
            _ => s.as_ref() == "content.xml",
        })
        .map(|n| n.into_owned())
        .collect();
    names.sort_by_key(|n| {
        n.trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<usize>()
            .unwrap_or(0)
    });
    let mut out = String::new();
    let mut budget = 16 * 1024 * 1024u64;
    for (i, name) in names.iter().take(160).enumerate() {
        let part = z.by_name(name).map_err(Error::other)?;
        if part.size() > budget || out.len() > 750000 {
            out.push_str("\n… 后续内容已省略");
            break;
        }
        let mut s = String::new();
        part.take(budget).read_to_string(&mut s)?;
        budget -= s.len() as u64;
        if names.len() > 1 {
            let _ = writeln!(out, "\n────  {} / {}  ────", i + 1, names.len());
        }
        xml(&s, &mut out)?;
    }
    Ok(out)
}
fn sheets(p: &Path) -> Result<String> {
    let mut book = calamine::open_workbook_auto(p).map_err(Error::other)?;
    let mut out = String::new();
    for name in book.sheet_names().into_iter().take(32) {
        if out.len() > 750000 {
            break;
        }
        let _ = writeln!(out, "【{}】", name);
        let range = book.worksheet_range(&name).map_err(Error::other)?;
        for row in range.rows().take(2000) {
            if out.len() > 750000 {
                break;
            }
            for cell in row.iter().take(80) {
                let _ = write!(out, "{}\t", cell);
            }
            out.push('\n');
        }
        if range.height() > 2000 || range.width() > 80 {
            out.push_str("… 仅显示前 2000 行、80 列\n");
        }
        out.push('\n');
    }
    Ok(out)
}

fn u32le(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn wide(data: &[u8]) -> String {
    String::from_utf16_lossy(
        &data
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect::<Vec<_>>(),
    )
}
fn doc(data: &[u8], table: &[u8]) -> Option<String> {
    let mut pos = u32le(data, 0x1a2)?;
    let chars = u32le(data, 0x4c)?.min(400000);
    while *table.get(pos)? == 1 {
        pos += 3 + u16::from_le_bytes(table.get(pos + 1..pos + 3)?.try_into().ok()?) as usize;
    }
    if *table.get(pos)? != 2 {
        return None;
    }
    let pieces = u32le(table, pos + 1)?.checked_sub(4)? / 12;
    if pieces > 100000 {
        return None;
    }
    let start = pos + 5;
    let mut s = String::new();
    for i in 0..pieces {
        if s.len() > 750000 {
            break;
        }
        let a = u32le(table, start + i * 4)?;
        if a >= chars {
            break;
        }
        let n = u32le(table, start + 4 + i * 4)?.min(chars).checked_sub(a)?;
        let f = u32le(table, start + 4 * (pieces + 1) + 8 * i + 2)?;
        if f & 0x40000000 != 0 {
            let o = (f & 0x3fffffff) / 2;
            s.push_str(&encoding_rs::WINDOWS_1252.decode(data.get(o..o + n)?).0);
        } else {
            s.push_str(&wide(data.get(f..f + 2 * n)?));
        }
    }
    Some(s.replace('\r', "\n").replace('\x07', "\t"))
}
fn slides(mut b: &[u8], depth: u8, out: &mut String) {
    while b.len() >= 8 && depth < 32 && out.len() < 750000 {
        let len = u32le(b, 4).unwrap_or(0);
        let Some(body) = b.get(8..8 + len) else { break };
        let tag = u16::from_le_bytes([b[2], b[3]]);
        // Skip master, notes, handout and their SlideListWithText records.
        let instance = u16::from_le_bytes([b[0], b[1]]) >> 4;
        if matches!(tag, 1016 | 1008 | 4041) || (tag == 4080 && instance != 0) {
            b = &b[8 + len..];
            continue;
        }
        if b[0] & 15 == 15 {
            slides(body, depth + 1, out)
        } else if body.len() < 1_000_000 && matches!(tag, 4000 | 4008) {
            if tag == 4000 {
                out.push_str(&wide(body))
            } else {
                out.push_str(&encoding_rs::WINDOWS_1252.decode(body).0)
            }
            out.push('\n');
        }
        b = &b[8 + len..];
    }
}
fn legacy(p: &Path, ext: &str) -> Result<String> {
    let mut c = cfb::open(p)?;
    let mut read = |name: &str| -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        c.open_stream(name)?.take(32 << 20).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    if ext == "doc" || ext == "dot" {
        let data = read("WordDocument")?;
        let table = read(if data.get(11).is_some_and(|x| x & 2 != 0) {
            "1Table"
        } else {
            "0Table"
        })?;
        return doc(&data, &table).ok_or_else(|| Error::other("无法读取 Word 分段表"));
    }
    let mut s = String::new();
    slides(&read("PowerPoint Document")?, 0, &mut s);
    Ok(s)
}
// Render paths without unpacking or following links. Bound both depth and
// total output, including archives containing many nearly identical paths.
fn archive_tree(raw:&str)->String {
    let mut rows:Vec<_>=raw.lines().take(3000).map(|s|s.replace('\\',"/")).collect();
    rows.sort_unstable();
    let mut out=format!("{} 条目录记录{}\n\n",rows.len(),if rows.len()==3000{"（已达到显示上限）"}else{""});
    let mut prev=Vec::new();
    for path in &rows {
        let parts=path.split('/').filter(|s|!s.is_empty()&&*s!=".").take(32).collect::<Vec<_>>();
        let common=parts.iter().zip(&prev).take_while(|(a,b)|a==b).count();
        for (idx,part) in parts.iter().enumerate().skip(common){
            if out.len()>750000 {out.push_str("…");return out}
            out.push_str(&"    ".repeat(idx));
            out.push_str(part);
            if idx+1<parts.len()||path.ends_with('/') {out.push('/')}
            out.push('\n');
        }
        prev=parts;
    }
    out
}
#[test]
fn archive_nested_entries(){
    let s=archive_tree("src/main.rs\nsrc/lib.rs\nres\\files\\a.txt\n");
    assert!(s.contains("src/\n    lib.rs\n    main.rs"));
    assert!(s.contains("res/\n    files/\n        a.txt"));
}
pub fn read(p: &Path, ext: &str) -> Result<String> {
    let s = match ext {
        "xls" | "xla" | "xlsx" | "xlsm" | "xlsb" | "ods" | "xltx" => sheets(p)?,
        "doc" | "dot" | "ppt" | "pps" => legacy(p, ext)?,
        "docx" | "docm" | "dotx" | "dotm" | "pptx" | "pptm" | "ppsx" | "ppsm" | "potx" | "odt" | "odp" | "epub" => {
            package(p, ext)?
        }
        "zip" | "jar" | "apk" | "cbz" | "whl" | "vsix" | "xpi" => {
            let z = zip::ZipArchive::new(std::fs::File::open(p)?).map_err(Error::other)?;
            let mut list = String::new();
            for n in z.file_names().take(3000).flatten() {
                if list.len() > 750000 {
                    break;
                }
                list.push_str(&n);
                list.push('\n');
            }
            format!("共 {} 项\n{}",z.len(),archive_tree(&list))
        }
        "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "cab" | "iso" => {
            archive_tree(&crate::jobs::tar_rar::preview(p).map_err(Error::other)?)
        }
        _ => {
            let mut b = Vec::new();
            std::fs::File::open(p)?.take(512 * 1024).read_to_end(&mut b)?;
            let mut s = decode(&b);
            if ext == "json"
                && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b)
            {
                s = serde_json::to_string_pretty(&v)?;
            }
            if b.len() == 512 * 1024 {
                s.push_str("\n… 仅显示前 512 KiB");
            }
            s
        }
    };
    Ok(if s.trim().is_empty() {
        "没有可提取的文字或文件内容".into()
    } else {
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_text_omits_scripts() {
        let mut s = String::new();
        xml("<root><p>标题</p><script>skip</script><p>正文</p></root>", &mut s).unwrap();
        assert_eq!(s.trim(), "标题\n正文");
    }
    #[test]
    fn skip_master_and_invalid_records() {
        let mut s = String::new();
        let record = [0, 0, 0xa0, 0x0f, 2, 0, 0, 0, 65, 0];
        let mut data = vec![15, 0, 0xf8, 3, 10, 0, 0, 0];
        data.extend(record);
        data.extend(record);
        data.extend([0xff; 8]);
        slides(&data, 0, &mut s);
        assert_eq!(s.trim(), "A");
    }
}
