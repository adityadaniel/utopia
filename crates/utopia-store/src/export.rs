//! Export (G4, §2.3 principle 8, EX): an Obsidian vault and JSON. Blocks come from the shards,
//! link targets from `ref` rows and attachment names from `attachment` rows (ADR 0016).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use utopia_core::attach::{blob_refs, highlights, is_hash, sniff_mime};
use utopia_core::date::{iso, parse_unambiguous_date};
use utopia_core::inline::{parse, Inline};
use utopia_core::title::normalize_title;
use utopia_core::vault::{block_label, page_document, BlockTarget, VaultLinks};
use utopia_core::{BlockId, BlockKind, DateFormat, PageId, PageState};

use crate::project::display_title;
use crate::{Result, Store};

pub const ATTACHMENT_DIR: &str = "attachments";

const MAX_NAME_CHARS: usize = 120;

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let s = s
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' ']);
    if s.is_empty() {
        "untitled".into()
    } else {
        s.chars()
            .take(MAX_NAME_CHARS)
            .collect::<String>()
            .trim_end()
            .to_string()
    }
}

fn claim(used: &mut HashSet<String>, base: &str, ext: &str) -> String {
    let mut name = base.to_string();
    let mut i = 2;
    while !used.insert(format!("{name}{ext}").to_lowercase()) {
        name = format!("{base} ({i})");
        i += 1;
    }
    format!("{name}{ext}")
}

fn block_json(st: &PageState, id: &BlockId) -> Value {
    let b = st.block(id).expect("listed by state");
    json!({
        "id": b.id,
        "text": b.text,
        "kind": b.kind.type_str(),
        "heading_level": b.kind.heading_level(),
        "checked": b.checked,
        "created_at": b.created_at,
        "updated_at": b.updated_at,
        "children": st
            .live_children(Some(id))
            .iter()
            .map(|c| block_json(st, c))
            .collect::<Vec<_>>(),
    })
}

/// What an export needs, copied off the store so the serialization and the file writes can
/// run on a background worker (rule 10): the live pages and where their attachments live.
#[derive(Debug, Clone, Default)]
pub struct ExportSnapshot {
    /// Display title and page state for every live page.
    pub pages: Vec<(String, PageState)>,
    /// The graph's blob directory, when it has one.
    pub blob_dir: Option<PathBuf>,
    /// Attachments held in memory (in-memory graphs), by hash.
    pub mem_blobs: HashMap<String, Vec<u8>>,
    /// Hashes of every attachment the pages reference.
    pub blobs: Vec<String>,
    pub blob_names: HashMap<String, String>,
    pub resolutions: HashMap<String, PageId>,
    pub date_format: DateFormat,
}

impl ExportSnapshot {
    fn blob_head(&self, hash: &str) -> Vec<u8> {
        if let Some(bytes) = self.mem_blobs.get(hash) {
            return bytes.iter().take(16).copied().collect();
        }
        let Some(path) = self.blob_dir.as_ref().map(|d| d.join(hash)) else {
            return Vec::new();
        };
        let mut head = [0u8; 16];
        let n = std::fs::File::open(path)
            .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
            .unwrap_or(0);
        head[..n].to_vec()
    }

    fn copy_blob(&self, hash: &str, target: &Path) -> Result<()> {
        if let Some(bytes) = self.mem_blobs.get(hash) {
            std::fs::write(target, bytes)?;
        } else if let Some(from) = self.blob_dir.as_ref().map(|d| d.join(hash)) {
            if from.is_file() {
                std::fs::copy(from, target)?;
            }
        }
        Ok(())
    }
}

fn live_blocks(st: &PageState) -> Vec<BlockId> {
    st.live_roots()
        .iter()
        .flat_map(|r| st.subtree(r, true))
        .collect()
}

fn ref_uids(nodes: &[Inline], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Inline::Emph { children, .. } => ref_uids(children, out),
            Inline::BlockRef { uid, .. } | Inline::Embed { uid, .. } => out.push(uid.clone()),
            _ => {}
        }
    }
}

fn extension_for(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => return None,
    })
}

fn split_extension(name: &str) -> Option<(&str, &str)> {
    name.rsplit_once('.').filter(|(stem, ext)| {
        !stem.trim().is_empty()
            && (1..=5).contains(&ext.len())
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
            && ext.chars().any(|c| c.is_ascii_alphabetic())
    })
}

struct Vault<'a> {
    snapshot: &'a ExportSnapshot,
    by_file: HashMap<String, usize>,
    files: Vec<String>,
    by_page: HashMap<&'a PageId, usize>,
    blocks: HashMap<&'a str, usize>,
    anchors: HashMap<String, String>,
    attachments: Vec<(String, String)>,
    attachment_paths: HashMap<String, String>,
}

impl<'a> Vault<'a> {
    fn new(snapshot: &'a ExportSnapshot) -> Self {
        let pages = &snapshot.pages;
        let mut used = HashSet::new();
        let mut files = vec![String::new(); pages.len()];
        let daily_first = (0..pages.len()).filter(|i| pages[*i].1.meta.daily_date.is_some());
        let others = (0..pages.len()).filter(|i| pages[*i].1.meta.daily_date.is_none());
        for i in daily_first.chain(others) {
            let (title, st) = &pages[i];
            let base = match st.meta.daily_date {
                Some(d) => iso(d),
                None => sanitize(title),
            };
            files[i] = claim(&mut used, &base, "");
        }
        let by_page = pages
            .iter()
            .enumerate()
            .map(|(i, (_, st))| (&st.page_id, i))
            .collect();

        let mut blocks = HashMap::new();
        let mut referenced: Vec<String> = Vec::new();
        let mut blob_order: Vec<String> = Vec::new();
        let mut markup_names: HashMap<String, String> = HashMap::new();
        for (i, (_, st)) in pages.iter().enumerate() {
            for id in live_blocks(st) {
                let b = st.block(&id).expect("listed by state");
                blocks.insert(b.id.as_str(), i);
                if b.kind == BlockKind::Code {
                    continue;
                }
                ref_uids(&parse(&b.text), &mut referenced);
                for r in blob_refs(&b.text) {
                    if !b.text[r.range.clone()].starts_with("{{") && !r.name.trim().is_empty() {
                        markup_names.entry(r.hash.clone()).or_insert(r.name);
                    }
                    blob_order.push(r.hash);
                }
                blob_order.extend(highlights(&b.text).into_iter().map(|h| h.hash));
            }
        }

        let mut anchors = HashMap::new();
        let mut used_anchors = HashSet::new();
        for uid in referenced {
            let blank = blocks.get(uid.as_str()).is_none_or(|i| {
                pages[*i]
                    .1
                    .block(&BlockId(uid.clone()))
                    .is_none_or(|b| b.text.trim().is_empty())
            });
            if anchors.contains_key(&uid) || blank {
                continue;
            }
            let base: String = uid
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect();
            let mut anchor = base.clone();
            let mut n = 2;
            while !used_anchors.insert(anchor.to_lowercase()) {
                anchor = format!("{base}-{n}");
                n += 1;
            }
            anchors.insert(uid, anchor);
        }

        let mut names: Vec<(String, String)> = Vec::new();
        let mut seen = HashSet::new();
        for hash in blob_order.into_iter().chain(snapshot.blobs.iter().cloned()) {
            if !is_hash(&hash) || !seen.insert(hash.clone()) {
                continue;
            }
            let from_markup = markup_names.get(&hash).cloned();
            let name = snapshot
                .blob_names
                .get(&hash)
                .cloned()
                .filter(|n| !n.trim().is_empty())
                .or(from_markup)
                .unwrap_or_else(|| hash[..12].to_string());
            names.push((hash, name));
        }
        let mut used_files = HashSet::new();
        let mut attachments = Vec::new();
        let mut attachment_paths = HashMap::new();
        for (hash, name) in names {
            let (base, ext) = match split_extension(&name) {
                Some((stem, ext)) => (sanitize(stem), format!(".{ext}")),
                None => {
                    let clean = sanitize(&name);
                    let ext = extension_for(sniff_mime(&clean, &snapshot.blob_head(&hash)))
                        .map(|e| format!(".{e}"))
                        .unwrap_or_default();
                    (clean, ext)
                }
            };
            let file = claim(&mut used_files, &base, &ext);
            attachment_paths.insert(hash.clone(), format!("{ATTACHMENT_DIR}/{file}"));
            attachments.push((hash, file));
        }

        let by_file = files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.to_lowercase(), i))
            .collect();
        Vault {
            snapshot,
            by_file,
            files,
            by_page,
            blocks,
            anchors,
            attachments,
            attachment_paths,
        }
    }

    fn aliases(&self, i: usize) -> Vec<String> {
        let (title, st) = &self.snapshot.pages[i];
        let mut out = Vec::new();
        if st.meta.daily_date.is_none() && self.files[i] != *title {
            out.push(title.clone());
        }
        for a in &st.meta.aliases {
            if !out.contains(a) && *a != self.files[i] {
                out.push(a.clone());
            }
        }
        out
    }
}

impl VaultLinks for Vault<'_> {
    fn page_file(&self, target: &str) -> String {
        let key = normalize_title(target);
        if let Some(i) = self
            .snapshot
            .resolutions
            .get(&key)
            .and_then(|p| self.by_page.get(p))
        {
            return self.files[*i].clone();
        }
        let day = parse_unambiguous_date(target, &self.snapshot.date_format);
        let base = day.map_or_else(|| sanitize(target), iso);
        let names_target = |i: usize| {
            let st = &self.snapshot.pages[i].1;
            match day {
                Some(d) => st.meta.daily_date == Some(d),
                None => st.meta.daily_date.is_none() && normalize_title(&st.meta.title) == key,
            }
        };
        let mut name = base.clone();
        let mut n = 2;
        while let Some(&i) = self.by_file.get(&name.to_lowercase()) {
            if names_target(i) {
                return self.files[i].clone();
            }
            name = format!("{base} ({n})");
            n += 1;
        }
        name
    }

    fn block(&self, uid: &str) -> Option<BlockTarget> {
        let i = *self.blocks.get(uid)?;
        let anchor = self.anchors.get(uid)?.clone();
        let st = &self.snapshot.pages[i].1;
        let text = st.block(&BlockId(uid.to_string()))?.text.as_str();
        Some(BlockTarget {
            file: self.files[i].clone(),
            anchor,
            label: block_label(text),
        })
    }

    fn attachment(&self, hash: &str) -> Option<String> {
        self.attachment_paths.get(hash).cloned()
    }

    fn anchor(&self, id: &BlockId) -> Option<String> {
        self.anchors.get(id.as_str()).cloned()
    }
}

/// One `.md` file per page in the snapshot, attachments in `attachments/`: a folder Obsidian
/// opens as a vault (EX-1). Returns the number of pages. Touches no store, so it runs anywhere.
pub fn write_markdown(snapshot: &ExportSnapshot, dir: &Path) -> Result<usize> {
    std::fs::create_dir_all(dir)?;
    let vault = Vault::new(snapshot);
    for (i, (_, st)) in snapshot.pages.iter().enumerate() {
        let md = page_document(st, &vault.aliases(i), &vault);
        std::fs::write(dir.join(format!("{}.md", vault.files[i])), md)?;
    }
    if !vault.attachments.is_empty() {
        let into = dir.join(ATTACHMENT_DIR);
        std::fs::create_dir_all(&into)?;
        for (hash, file) in &vault.attachments {
            snapshot.copy_blob(hash, &into.join(file))?;
        }
    }
    Ok(snapshot.pages.len())
}

/// The whole snapshot as JSON: pages with nested live blocks.
pub fn json_value(snapshot: &ExportSnapshot) -> Value {
    let pages: Vec<Value> = snapshot
        .pages
        .iter()
        .map(|(title, st)| {
            json!({
                "id": st.page_id,
                "title": title,
                "kind": st.meta.kind.as_str(),
                "daily_date": st.meta.daily_date.map(utopia_core::date::iso),
                "aliases": st.meta.aliases,
                "created_at": st.meta.created_at,
                "blocks": st.live_roots().iter().map(|r| block_json(st, r)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "format": "utopia-export", "version": 1, "pages": pages })
}

pub fn write_json(snapshot: &ExportSnapshot, path: &Path) -> Result<()> {
    let v = json_value(snapshot);
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
    }
    std::fs::write(path, serde_json::to_vec_pretty(&v)?)?;
    Ok(())
}

pub fn write_opml(snapshot: &ExportSnapshot, path: &Path) -> Result<()> {
    let refs: Vec<(String, &PageState)> =
        snapshot.pages.iter().map(|(t, s)| (t.clone(), s)).collect();
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)?;
        }
    }
    std::fs::write(path, utopia_core::markdown::pages_to_opml(&refs))?;
    Ok(())
}

/// Write what `utopia export <graph> <dir>` writes: the vault's pages (attachments in
/// `attachments/`), `graph.json` and `graph.opml`. Returns the number of pages.
pub fn write_export(snapshot: &ExportSnapshot, dir: &Path) -> Result<usize> {
    std::fs::create_dir_all(dir)?;
    let n = write_markdown(snapshot, dir)?;
    write_json(snapshot, &dir.join("graph.json"))?;
    write_opml(snapshot, &dir.join("graph.opml"))?;
    Ok(n)
}

impl Store {
    fn live_page_states(&mut self) -> Result<Vec<(String, PageState)>> {
        self.sync_index()?;
        let mut out = Vec::new();
        for row in self.list_pages(true)? {
            let fmt = self.date_format.clone();
            let st = self.page_state(&row.id)?.clone();
            out.push((display_title(&st, &fmt), st));
        }
        Ok(out)
    }

    /// Copy everything an export needs out of the store (rule 10): after this, serializing
    /// and writing the three formats touches no shard and can run on a background worker.
    pub fn export_snapshot(&mut self) -> Result<ExportSnapshot> {
        let pages = self.live_page_states()?;
        let blobs: Vec<String> = self.referenced_blobs()?.into_iter().collect();
        let blob_dir = self.blob_dir();
        let mem_blobs = if blob_dir.is_none() {
            blobs
                .iter()
                .filter_map(|h| self.mem_blobs.get(h).map(|b| (h.clone(), b.clone())))
                .collect()
        } else {
            HashMap::new()
        };
        let mut blob_names = HashMap::new();
        for h in &blobs {
            if let Some(a) = self.attachment(h)? {
                blob_names.insert(h.clone(), a.name);
            }
        }
        let mut resolutions = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT dst_title_key, dst_page_id FROM ref
             WHERE dst_kind='page' AND dst_title_key IS NOT NULL AND dst_page_id IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (key, page) = row?;
            resolutions.entry(key).or_insert(PageId(page));
        }
        Ok(ExportSnapshot {
            pages,
            blob_dir,
            mem_blobs,
            blobs,
            blob_names,
            resolutions,
            date_format: self.date_format.clone(),
        })
    }

    /// Write one `.md` file per live page into `dir`. Returns the number of files.
    pub fn export_markdown(&mut self, dir: &Path) -> Result<usize> {
        let snapshot = self.export_snapshot()?;
        write_markdown(&snapshot, dir)
    }

    /// The whole graph as JSON: pages with nested live blocks.
    pub fn export_json_value(&mut self) -> Result<Value> {
        let snapshot = self.export_snapshot()?;
        Ok(json_value(&snapshot))
    }

    pub fn export_json(&mut self, path: &Path) -> Result<()> {
        let snapshot = self.export_snapshot()?;
        write_json(&snapshot, path)
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    #[test]
    fn filenames_are_safe() {
        assert_eq!(sanitize("a/b:c"), "a-b-c");
        assert_eq!(sanitize("..hidden"), "hidden");
        assert_eq!(sanitize("   "), "untitled");
    }

    #[test]
    fn ex_3_no_character_obsidian_refuses_survives() {
        assert_eq!(sanitize("Q&A? #1 ^x [[y]] a|b"), "Q&A- -1 -x --y-- a-b");
        assert_eq!(sanitize("Mr. "), "Mr");
        assert_eq!(sanitize("..."), "untitled");
    }
}
