//! Pure-Rust clean-room StarDict 2.4.2 / 3.0.0 reader & RFC 1952 dictzip random-access engine.
//!
//! Zero `unsafe` code, zero GPL dependencies. Supports:
//! - `.ifo` metadata parsing (v2.4.2 and v3.0.0, 32-bit and 64-bit offsets)
//! - `.idx` and `.idx.gz` binary headword tables
//! - Optional `.syn` synonym tables
//! - Uncompressed `.dict` and dictzip-compressed `.dict.dz` (`FEXTRA` `RA` chunk table)
//!   with O(1) chunk random access and streaming `GzDecoder` fallback
//! - Safe plain-text + `ammonia`-sanitized HTML output for `sametypesequence` `m/h/x/g/t/y`

use crate::error::AppError;
use flate2::read::{DeflateDecoder, GzDecoder};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone)]
pub struct StarDictInfo {
    pub version: String,
    pub bookname: String,
    pub wordcount: u64,
    pub synwordcount: u64,
    pub idxfilesize: u64,
    pub idxoffsetbits: u8,
    pub sametypesequence: String,
    pub description: String,
    pub author: String,
    pub website: String,
    pub date: String,
}

#[derive(Debug, Clone)]
pub struct StarDictIndexEntry {
    pub headword: String,
    pub headword_folded: String,
    pub dict_offset: u64,
    pub dict_size: u32,
}

#[derive(Debug, Clone)]
pub struct StarDictSynonymEntry {
    pub synonym: String,
    pub synonym_folded: String,
    pub word_index: u32,
}

#[derive(Debug, Clone)]
pub struct FormattedDefinition {
    pub plain_text: String,
    pub safe_html: String,
}

/// Parse a StarDict `.ifo` file.
pub fn parse_ifo(path: &Path) -> Result<StarDictInfo, AppError> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to read .ifo {}: {e}", path.display())))?;
    parse_ifo_str(&raw)
}

pub fn parse_ifo_str(raw: &str) -> Result<StarDictInfo, AppError> {
    let mut lines = raw.lines();
    let header = lines
        .next()
        .map(|l| l.trim_start_matches('\u{FEFF}').trim())
        .unwrap_or("");
    if !header.starts_with("StarDict's dict ifo file") {
        return Err(AppError::Validation(format!(
            "Invalid StarDict .ifo header: '{header}'"
        )));
    }

    let mut kv: HashMap<String, String> = HashMap::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let version = kv.get("version").cloned().unwrap_or_default();
    if version != "2.4.2" && version != "3.0.0" {
        return Err(AppError::Validation(format!(
            "Unsupported StarDict .ifo version: '{version}' (expected 2.4.2 or 3.0.0)"
        )));
    }

    let bookname = kv
        .get("bookname")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "Untitled StarDict".to_string());
    let wordcount = kv
        .get("wordcount")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let synwordcount = kv
        .get("synwordcount")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let idxfilesize = kv
        .get("idxfilesize")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let idxoffsetbits = match kv.get("idxoffsetbits").map(|s| s.as_str()) {
        Some("64") => 64,
        _ => 32,
    };

    Ok(StarDictInfo {
        version,
        bookname,
        wordcount,
        synwordcount,
        idxfilesize,
        idxoffsetbits,
        sametypesequence: kv.get("sametypesequence").cloned().unwrap_or_default(),
        description: kv.get("description").cloned().unwrap_or_default(),
        author: kv.get("author").cloned().unwrap_or_default(),
        website: kv.get("website").cloned().unwrap_or_default(),
        date: kv.get("date").cloned().unwrap_or_default(),
    })
}

/// Normalize a headword to Unicode NFC and trim outer whitespace.
pub fn normalize_headword(s: &str) -> String {
    s.trim().nfc().collect()
}

pub fn fold_headword(nfc: &str) -> String {
    nfc.to_lowercase()
}

/// Parse a `.idx` or `.idx.gz` file into headword index entries.
pub fn parse_idx(path: &Path, offset_bits: u8) -> Result<Vec<StarDictIndexEntry>, AppError> {
    let file = File::open(path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to open .idx {}: {e}", path.display())))?;
    let mut bytes = Vec::new();
    let is_gz = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"));
    if is_gz {
        let mut gz = GzDecoder::new(BufReader::new(file));
        gz.read_to_end(&mut bytes)
            .map_err(|e| AppError::ExternalTool(format!("Failed to decompress .idx.gz: {e}")))?;
    } else {
        let mut reader = BufReader::new(file);
        reader
            .read_to_end(&mut bytes)
            .map_err(|e| AppError::ExternalTool(format!("Failed to read .idx: {e}")))?;
    }
    parse_idx_bytes(&bytes, offset_bits)
}

pub fn parse_idx_bytes(bytes: &[u8], offset_bits: u8) -> Result<Vec<StarDictIndexEntry>, AppError> {
    let offset_len = if offset_bits == 64 { 8 } else { 4 };
    let mut pos = 0usize;
    let mut out = Vec::new();

    while pos < bytes.len() {
        let Some(nul_rel) = bytes[pos..].iter().position(|&b| b == 0) else {
            break;
        };
        let word_bytes = &bytes[pos..pos + nul_rel];
        pos += nul_rel + 1;

        if pos + offset_len + 4 > bytes.len() {
            break;
        }

        let dict_offset = if offset_len == 8 {
            let arr: [u8; 8] = bytes[pos..pos + 8]
                .try_into()
                .map_err(|_| AppError::Validation("Truncated 64-bit .idx offset".into()))?;
            u64::from_be_bytes(arr)
        } else {
            let arr: [u8; 4] = bytes[pos..pos + 4]
                .try_into()
                .map_err(|_| AppError::Validation("Truncated 32-bit .idx offset".into()))?;
            u32::from_be_bytes(arr) as u64
        };
        pos += offset_len;

        let size_arr: [u8; 4] = bytes[pos..pos + 4]
            .try_into()
            .map_err(|_| AppError::Validation("Truncated .idx size".into()))?;
        let dict_size = u32::from_be_bytes(size_arr);
        pos += 4;

        let raw_word = String::from_utf8_lossy(word_bytes);
        let headword = normalize_headword(&raw_word);
        if headword.is_empty() {
            continue;
        }
        let headword_folded = fold_headword(&headword);
        out.push(StarDictIndexEntry {
            headword,
            headword_folded,
            dict_offset,
            dict_size,
        });
    }

    Ok(out)
}

/// Parse an optional `.syn` synonym index file.
pub fn parse_syn(path: &Path) -> Result<Vec<StarDictSynonymEntry>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes = std::fs::read(path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to read .syn {}: {e}", path.display())))?;
    parse_syn_bytes(&bytes)
}

pub fn parse_syn_bytes(bytes: &[u8]) -> Result<Vec<StarDictSynonymEntry>, AppError> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < bytes.len() {
        let Some(nul_rel) = bytes[pos..].iter().position(|&b| b == 0) else {
            break;
        };
        let syn_bytes = &bytes[pos..pos + nul_rel];
        pos += nul_rel + 1;
        if pos + 4 > bytes.len() {
            break;
        }
        let arr: [u8; 4] = bytes[pos..pos + 4]
            .try_into()
            .map_err(|_| AppError::Validation("Truncated .syn word index".into()))?;
        let word_index = u32::from_be_bytes(arr);
        pos += 4;

        let synonym = normalize_headword(&String::from_utf8_lossy(syn_bytes));
        if synonym.is_empty() {
            continue;
        }
        let synonym_folded = fold_headword(&synonym);
        out.push(StarDictSynonymEntry {
            synonym,
            synonym_folded,
            word_index,
        });
    }
    Ok(out)
}

/// Resolve the sibling `.idx`/`.idx.gz`, `.dict`/`.dict.dz`, and optional `.syn` files for an `.ifo`.
#[derive(Debug, Clone)]
pub struct StarDictFiles {
    pub ifo: PathBuf,
    pub idx: PathBuf,
    pub dict: PathBuf,
    pub syn: Option<PathBuf>,
}

pub fn resolve_stardict_files(ifo_path: &Path) -> Result<StarDictFiles, AppError> {
    let stem = ifo_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::Validation("Invalid .ifo filename".into()))?;
    let parent = ifo_path
        .parent()
        .ok_or_else(|| AppError::Validation("Invalid .ifo parent directory".into()))?;

    let idx_plain = parent.join(format!("{stem}.idx"));
    let idx_gz = parent.join(format!("{stem}.idx.gz"));
    let idx = if idx_plain.exists() {
        idx_plain
    } else if idx_gz.exists() {
        idx_gz
    } else {
        return Err(AppError::Validation(format!(
            "Missing .idx or .idx.gz for {}",
            ifo_path.display()
        )));
    };

    let dict_dz = parent.join(format!("{stem}.dict.dz"));
    let dict_plain = parent.join(format!("{stem}.dict"));
    let dict = if dict_dz.exists() {
        dict_dz
    } else if dict_plain.exists() {
        dict_plain
    } else {
        return Err(AppError::Validation(format!(
            "Missing .dict or .dict.dz for {}",
            ifo_path.display()
        )));
    };

    let syn_path = parent.join(format!("{stem}.syn"));
    let syn = if syn_path.exists() {
        Some(syn_path)
    } else {
        None
    };

    Ok(StarDictFiles {
        ifo: ifo_path.to_path_buf(),
        idx,
        dict,
        syn,
    })
}

// ============================================================================
// RFC 1952 dictzip (`RA` chunk table) random-access reader
// ============================================================================

#[derive(Debug, Clone)]
struct DictZipHeader {
    /// Uncompressed chunk length (commonly 58315 bytes).
    chunk_len: u64,
    /// Byte offset in the `.dict.dz` file where compressed chunk 0 begins.
    data_start: u64,
    /// Compressed byte lengths of each chunk.
    chunk_sizes: Vec<u64>,
    /// Cumulative file offsets for each chunk (`len == chunk_sizes.len() + 1`).
    chunk_offsets: Vec<u64>,
}

impl DictZipHeader {
    fn parse(file: &mut File) -> Option<Self> {
        file.seek(SeekFrom::Start(0)).ok()?;
        let mut hdr = [0u8; 10];
        file.read_exact(&mut hdr).ok()?;
        // RFC 1952 gzip magic + deflate method
        if hdr[0] != 0x1F || hdr[1] != 0x8B || hdr[2] != 0x08 {
            return None;
        }
        let flg = hdr[3];
        if (flg & 0x04) == 0 {
            // No FEXTRA field -> not a dictzip file
            return None;
        }

        let mut xlen_buf = [0u8; 2];
        file.read_exact(&mut xlen_buf).ok()?;
        let xlen = u16::from_le_bytes(xlen_buf) as usize;
        let mut extra = vec![0u8; xlen];
        file.read_exact(&mut extra).ok()?;

        // Locate subfield ID "RA" inside FEXTRA
        let mut ep = 0usize;
        let mut found_ra: Option<&[u8]> = None;
        while ep + 4 <= extra.len() {
            let si1 = extra[ep];
            let si2 = extra[ep + 1];
            let slen = u16::from_le_bytes([extra[ep + 2], extra[ep + 3]]) as usize;
            ep += 4;
            if ep + slen > extra.len() {
                return None;
            }
            if si1 == b'R' && si2 == b'A' {
                found_ra = Some(&extra[ep..ep + slen]);
                break;
            }
            ep += slen;
        }

        let ra = found_ra?;
        if ra.len() < 6 {
            return None;
        }
        let _ver = u16::from_le_bytes([ra[0], ra[1]]);
        let chunk_len = u16::from_le_bytes([ra[2], ra[3]]) as u64;
        let chunk_cnt = u16::from_le_bytes([ra[4], ra[5]]) as usize;
        if chunk_len == 0 || ra.len() < 6 + chunk_cnt * 2 {
            return None;
        }

        let mut chunk_sizes = Vec::with_capacity(chunk_cnt);
        let mut chunk_offsets = Vec::with_capacity(chunk_cnt + 1);
        let mut cur = 0u64;
        chunk_offsets.push(0);
        for i in 0..chunk_cnt {
            let off = 6 + i * 2;
            let sz = u16::from_le_bytes([ra[off], ra[off + 1]]) as u64;
            chunk_sizes.push(sz);
            cur += sz;
            chunk_offsets.push(cur);
        }

        // Skip optional FNAME (0x08), FCOMMENT (0x10), FHCRC (0x02)
        let skip_cstring = |f: &mut File| -> Option<()> {
            let mut b = [0u8; 1];
            loop {
                f.read_exact(&mut b).ok()?;
                if b[0] == 0 {
                    return Some(());
                }
            }
        };
        if (flg & 0x08) != 0 {
            skip_cstring(file)?;
        }
        if (flg & 0x10) != 0 {
            skip_cstring(file)?;
        }
        if (flg & 0x02) != 0 {
            let mut crc = [0u8; 2];
            file.read_exact(&mut crc).ok()?;
        }

        let data_start = file.stream_position().ok()?;
        Some(Self {
            chunk_len,
            data_start,
            chunk_sizes,
            chunk_offsets,
        })
    }
}

enum DictBackend {
    Plain(PathBuf),
    DictZip { path: PathBuf, header: DictZipHeader },
    PlainGzip(PathBuf),
}

pub struct DictZipReader {
    backend: DictBackend,
    sametypesequence: String,
}

impl DictZipReader {
    pub fn open(dict_path: &Path, sametypesequence: String) -> Result<Self, AppError> {
        let is_dz = dict_path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dz") || e.eq_ignore_ascii_case("gz"));
        if !is_dz {
            return Ok(Self {
                backend: DictBackend::Plain(dict_path.to_path_buf()),
                sametypesequence,
            });
        }

        let mut file = File::open(dict_path).map_err(|e| {
            AppError::ExternalTool(format!(
                "Failed to open dictzip {}: {e}",
                dict_path.display()
            ))
        })?;
        if let Some(header) = DictZipHeader::parse(&mut file) {
            Ok(Self {
                backend: DictBackend::DictZip {
                    path: dict_path.to_path_buf(),
                    header,
                },
                sametypesequence,
            })
        } else {
            Ok(Self {
                backend: DictBackend::PlainGzip(dict_path.to_path_buf()),
                sametypesequence,
            })
        }
    }

    pub fn sametypesequence(&self) -> &str {
        &self.sametypesequence
    }

    pub fn read_raw_entry(&self, offset: u64, size: u32) -> Result<Vec<u8>, AppError> {
        if size == 0 {
            return Ok(Vec::new());
        }
        let size_u64 = size as u64;
        match &self.backend {
            DictBackend::Plain(path) => {
                let mut f = File::open(path)
                    .map_err(|e| AppError::ExternalTool(format!("Failed to open .dict: {e}")))?;
                f.seek(SeekFrom::Start(offset))
                    .map_err(|e| AppError::ExternalTool(format!("Seek failed on .dict: {e}")))?;
                let mut buf = vec![0u8; size as usize];
                f.read_exact(&mut buf)
                    .map_err(|e| AppError::ExternalTool(format!("Read failed on .dict: {e}")))?;
                Ok(buf)
            }
            DictBackend::DictZip { path, header } => {
                let start_chunk = (offset / header.chunk_len) as usize;
                let end_chunk = ((offset + size_u64 - 1) / header.chunk_len) as usize;
                if start_chunk >= header.chunk_sizes.len() || end_chunk >= header.chunk_sizes.len()
                {
                    return Err(AppError::Validation(format!(
                        "dictzip offset out of bounds (offset={offset}, size={size})"
                    )));
                }

                let mut f = File::open(path)
                    .map_err(|e| AppError::ExternalTool(format!("Failed to open .dict.dz: {e}")))?;
                let comp_start = header.data_start + header.chunk_offsets[start_chunk];
                let comp_len =
                    header.chunk_offsets[end_chunk + 1] - header.chunk_offsets[start_chunk];
                f.seek(SeekFrom::Start(comp_start))
                    .map_err(|e| AppError::ExternalTool(format!("Seek failed on .dict.dz: {e}")))?;

                let mut comp_buf = vec![0u8; comp_len as usize];
                f.read_exact(&mut comp_buf)
                    .map_err(|e| AppError::ExternalTool(format!("Read failed on .dict.dz chunk: {e}")))?;

                // Inflate each chunk (dictzip chunks are concatenated raw deflate streams with Z_SYNC_FLUSH)
                let mut inflated = Vec::with_capacity(
                    ((end_chunk - start_chunk + 1) as u64 * header.chunk_len) as usize,
                );
                let mut rel = 0usize;
                for ci in start_chunk..=end_chunk {
                    let csz = header.chunk_sizes[ci] as usize;
                    let slice = &comp_buf[rel..rel + csz];
                    rel += csz;
                    let mut dec = DeflateDecoder::new(slice);
                    let mut chunk_out = Vec::with_capacity(header.chunk_len as usize);
                    dec.read_to_end(&mut chunk_out).map_err(|e| {
                        AppError::ExternalTool(format!("dictzip deflate failed on chunk {ci}: {e}"))
                    })?;
                    inflated.extend_from_slice(&chunk_out);
                }

                let slice_start = (offset % header.chunk_len) as usize;
                let slice_end = slice_start + size as usize;
                if slice_end > inflated.len() {
                    return Err(AppError::Validation(format!(
                        "dictzip inflated slice out of bounds ({slice_start}..{slice_end} > {})",
                        inflated.len()
                    )));
                }
                Ok(inflated[slice_start..slice_end].to_vec())
            }
            DictBackend::PlainGzip(path) => {
                let f = File::open(path)
                    .map_err(|e| AppError::ExternalTool(format!("Failed to open gzip .dict.dz: {e}")))?;
                let mut gz = GzDecoder::new(BufReader::new(f));
                let mut skip = offset;
                let mut sink = [0u8; 8192];
                while skip > 0 {
                    let take = (skip as usize).min(sink.len());
                    let n = gz
                        .read(&mut sink[..take])
                        .map_err(|e| AppError::ExternalTool(format!("Gzip skip failed: {e}")))?;
                    if n == 0 {
                        break;
                    }
                    skip -= n as u64;
                }
                let mut buf = vec![0u8; size as usize];
                gz.read_exact(&mut buf)
                    .map_err(|e| AppError::ExternalTool(format!("Gzip read failed: {e}")))?;
                Ok(buf)
            }
        }
    }

    pub fn read_formatted_entry(
        &self,
        offset: u64,
        size: u32,
    ) -> Result<FormattedDefinition, AppError> {
        let raw = self.read_raw_entry(offset, size)?;
        Ok(format_entry_payload(&raw, &self.sametypesequence))
    }
}

/// Format a raw StarDict `.dict` payload respecting `sametypesequence` and sanitizing HTML with `ammonia`.
pub fn format_entry_payload(raw: &[u8], sametypesequence: &str) -> FormattedDefinition {
    if raw.is_empty() {
        return FormattedDefinition {
            plain_text: String::new(),
            safe_html: String::new(),
        };
    }

    let mut sections: Vec<(char, String)> = Vec::new();
    if !sametypesequence.is_empty() {
        let mut pos = 0usize;
        let chars: Vec<char> = sametypesequence.chars().collect();
        for (i, &ty) in chars.iter().enumerate() {
            if pos >= raw.len() {
                break;
            }
            if i + 1 == chars.len() {
                // Final field consumes remaining bytes (no trailing NUL required)
                let slice = &raw[pos..];
                let s = String::from_utf8_lossy(slice)
                    .trim_end_matches('\0')
                    .to_string();
                sections.push((ty, s));
                pos = raw.len();
            } else if ty.is_ascii_lowercase() {
                let end = raw[pos..]
                    .iter()
                    .position(|&b| b == 0)
                    .map(|p| pos + p)
                    .unwrap_or(raw.len());
                let s = String::from_utf8_lossy(&raw[pos..end]).to_string();
                sections.push((ty, s));
                pos = (end + 1).min(raw.len());
            } else if pos + 4 <= raw.len() {
                let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]])
                    as usize;
                pos += 4;
                let end = (pos + len).min(raw.len());
                if matches!(ty, 'W' | 'P' | 'X') {
                    // Binary media payloads are skipped in text view
                    pos = end;
                } else {
                    sections.push((ty, String::from_utf8_lossy(&raw[pos..end]).to_string()));
                    pos = end;
                }
            }
        }
    } else {
        // Explicit per-field type byte
        let mut pos = 0usize;
        while pos < raw.len() {
            let ty = raw[pos] as char;
            pos += 1;
            if ty.is_ascii_lowercase() {
                let end = raw[pos..]
                    .iter()
                    .position(|&b| b == 0)
                    .map(|p| pos + p)
                    .unwrap_or(raw.len());
                sections.push((ty, String::from_utf8_lossy(&raw[pos..end]).to_string()));
                pos = (end + 1).min(raw.len());
            } else if pos + 4 <= raw.len() {
                let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]])
                    as usize;
                pos += 4;
                let end = (pos + len).min(raw.len());
                pos = end;
            } else {
                break;
            }
        }
    }

    let mut plain_parts: Vec<String> = Vec::new();
    let mut html_parts: Vec<String> = Vec::new();

    for (ty, body) in sections {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            continue;
        }
        match ty {
            'h' | 'g' | 'x' => {
                let converted = if ty == 'x' {
                    xdxf_to_html(trimmed)
                } else {
                    trimmed.to_string()
                };
                let sanitized = sanitize_html(&converted);
                let plain = strip_html_tags(&sanitized);
                if !plain.is_empty() {
                    plain_parts.push(plain);
                }
                if !sanitized.is_empty() {
                    html_parts.push(sanitized);
                }
            }
            _ => {
                plain_parts.push(trimmed.to_string());
                let escaped = escape_html(trimmed).replace('\n', "<br/>");
                html_parts.push(format!("<p>{escaped}</p>"));
            }
        }
    }

    FormattedDefinition {
        plain_text: plain_parts.join("\n").trim().to_string(),
        safe_html: html_parts.join("\n").trim().to_string(),
    }
}

fn sanitize_html(html: &str) -> String {
    ammonia::Builder::default()
        .add_tags(&[
            "p", "br", "b", "strong", "i", "em", "u", "small", "sub", "sup", "span", "div", "ul",
            "ol", "li", "dl", "dt", "dd", "code", "blockquote", "hr",
        ])
        .clean(html)
        .to_string()
}

fn xdxf_to_html(xdxf: &str) -> String {
    xdxf.replace("<k>", "<strong>")
        .replace("</k>", "</strong><br/>")
        .replace("<def>", "<div>")
        .replace("</def>", "</div>")
        .replace("<ex>", "<p><em>")
        .replace("</ex>", "</em></p>")
        .replace("<kref>", "<strong>")
        .replace("</kref>", "</strong>")
        .replace("<gr>", "<small><em>")
        .replace("</gr>", "</em></small>")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !out.ends_with(' ') && !out.ends_with('\n') {
                    out.push(' ');
                }
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
