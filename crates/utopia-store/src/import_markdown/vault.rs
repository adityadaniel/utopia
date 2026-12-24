use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use utopia_core::attach::sniff_mime;
use utopia_core::date::{iso, parse_iso, parse_unambiguous_date};
use utopia_core::inline::attribute;
use utopia_core::text::nfc;
use utopia_core::title::{clean_title, normalize_title};
use utopia_core::vault::names_file;
use utopia_core::vault_import::{
    file_targets, parse_note, LinkedFile, LinkedPage, NoteBlock, NoteLinks,
};
use utopia_core::{BlockId, BlockKind, DateFormat};

use crate::attach::write_blob_file;
use crate::export::ATTACHMENT_DIR;
use crate::{sha256_hex, Attachment, Result, Store, StoreError, MAX_BLOB_BYTES};

#[derive(Debug, Clone)]
enum BlobTarget {
    Dir(PathBuf),
    Memory,
    Nowhere,
}

#[derive(Debug, Clone)]
pub struct VaultReader {
    blobs: BlobTarget,
    date_format: DateFormat,
}

pub(super) struct NoteFile {
    pub path: String,
    pub title: String,
    title_with_folder: Option<String>,
    pub day: Option<NaiveDate>,
    pub aliases: Vec<String>,
    pub blocks: Vec<NoteBlock>,
    pub ids: HashMap<usize, BlockId>,
    anchors: HashMap<String, usize>,
}

pub(super) struct StoredFile {
    pub attachment: Attachment,
    pub bytes: Option<Vec<u8>>,
}

struct OtherFile {
    path: String,
    stored: Option<StoredFile>,
}

#[derive(Default)]
struct Names {
    by_path: HashMap<String, usize>,
    by_name: HashMap<String, Vec<usize>>,
}

pub struct MarkdownVault {
    pub(super) notes: Vec<NoteFile>,
    pub(super) is_utopia_export: bool,
    pub(super) problems: Vec<(String, String)>,
    files: Vec<OtherFile>,
    note_names: Names,
    file_names: Names,
    titles: HashMap<String, usize>,
    date_format: DateFormat,
}

fn key(path: &str) -> String {
    nfc(path).to_lowercase()
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn joined(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

impl Names {
    fn of<'a>(paths: impl Iterator<Item = &'a str>) -> Self {
        let mut names = Names::default();
        let mut depth = Vec::new();
        for (i, path) in paths.enumerate() {
            let path = key(path);
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            depth.push(path.matches('/').count());
            names.by_name.entry(name).or_default().push(i);
            names.by_path.entry(path).or_insert(i);
        }
        for found in names.by_name.values_mut() {
            found.sort_by_key(|i| (depth[*i], *i));
        }
        names
    }

    fn find(&self, from: &str, path: &str) -> Option<usize> {
        let (from, path) = (key(from), key(path));
        let near = joined(folder(&from), &path);
        let far = joined("", &path);
        let dotted = path.starts_with("./") || path.starts_with("../");
        let order = if dotted { [&near, &far] } else { [&far, &near] };
        if let Some(i) = order.iter().find_map(|p| self.by_path.get(*p)) {
            return Some(*i);
        }
        let name = far.rsplit('/').next()?;
        let same_name = self.by_name.get(name)?;
        if far == name {
            return same_name.first().copied();
        }
        let tail = format!("/{far}");
        self.by_path
            .iter()
            .filter(|(p, i)| same_name.contains(i) && p.ends_with(&tail))
            .map(|(_, i)| *i)
            .min()
    }
}

fn walk(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let mut dirs = vec![(String::new(), root.to_path_buf())];
    while let Some((prefix, dir)) = dirs.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            let rel = format!("{prefix}{name}");
            if kind.is_dir() {
                dirs.push((format!("{rel}/"), path));
            } else if kind.is_file() || path.is_file() {
                out.push((rel, path));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn written_by_utopia(dir: &Path) -> bool {
    let mut head = [0u8; 64];
    let n = std::fs::File::open(dir.join("graph.json"))
        .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
        .unwrap_or(0);
    String::from_utf8_lossy(&head[..n]).contains("\"format\": \"utopia-export\"")
}

fn without_md(path: &str) -> Option<&str> {
    let at = path.len().checked_sub(3)?;
    path.get(at..)?
        .eq_ignore_ascii_case(".md")
        .then(|| &path[..at])
}

fn read_note(path: &str, src: &str, problems: &mut Vec<(String, String)>) -> NoteFile {
    let note = parse_note(src);
    if note.flattened_headings > 0 {
        problems.push((
            path.to_string(),
            format!(
                "{} deeper than ### became ### headings",
                count(note.flattened_headings, "heading")
            ),
        ));
    }
    let whole = nfc(without_md(path).unwrap_or(path));
    let stem = whole.rsplit('/').next().unwrap_or(&whole).to_string();
    let real = note
        .aliases
        .first()
        .filter(|a| **a != stem && names_file(a, &stem))
        .cloned();
    let day = match real {
        Some(_) => None,
        None => parse_iso(&stem),
    };
    let mut anchors = HashMap::new();
    for (i, b) in note.blocks.iter().enumerate() {
        if let Some(id) = &b.id {
            anchors.entry(id.to_lowercase()).or_insert(i);
        }
    }
    let title_with_folder = (real.is_none() && stem != whole).then(|| clean_title(&whole));
    let own = clean_title(&nfc(&real.unwrap_or(stem)));
    NoteFile {
        path: path.to_string(),
        title: if own.is_empty() {
            "untitled".into()
        } else {
            own
        },
        title_with_folder,
        day,
        aliases: note.aliases,
        blocks: note.blocks,
        ids: HashMap::new(),
        anchors,
    }
}

impl NoteFile {
    fn keep_folder(&mut self) {
        let dir = folder(&self.path);
        let is_folder = |b: &NoteBlock| {
            attribute(&b.text).is_some_and(|(key, _)| key.eq_ignore_ascii_case(FOLDER_KEY))
        };
        if dir.is_empty() || self.day.is_some() || self.blocks.iter().any(is_folder) {
            return;
        }
        let at = self
            .blocks
            .iter()
            .take_while(|b| {
                b.parent.is_none() && b.kind != BlockKind::Code && attribute(&b.text).is_some()
            })
            .count();
        let at = self
            .blocks
            .iter()
            .filter_map(|b| b.parent)
            .min()
            .map_or(at, |first_parent| at.min(first_parent));
        let block = NoteBlock {
            text: format!("{FOLDER_KEY}:: {}", nfc(dir)),
            parent: None,
            kind: BlockKind::Bullet,
            checked: false,
            id: None,
        };
        for b in &mut self.blocks {
            b.parent = b.parent.map(|p| p + usize::from(p >= at));
        }
        for block in self.anchors.values_mut() {
            *block += usize::from(*block >= at);
        }
        self.blocks.insert(at, block);
    }
}

fn settle_folders(notes: &mut [NoteFile]) {
    let mut same_title: HashMap<String, usize> = HashMap::new();
    for note in notes.iter() {
        *same_title.entry(normalize_title(&note.title)).or_default() += 1;
    }
    for note in notes {
        let is_shared = same_title[&normalize_title(&note.title)] > 1;
        match note.title_with_folder.take() {
            Some(title) if is_shared && note.day.is_none() => note.title = title,
            _ => note.keep_folder(),
        }
    }
}

pub(super) fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl VaultReader {
    pub fn dry(mut self) -> Self {
        self.blobs = BlobTarget::Nowhere;
        self
    }

    pub fn read(&self, dir: &Path) -> Result<MarkdownVault> {
        let is_utopia_export = written_by_utopia(dir);
        let mut problems = Vec::new();
        let mut notes = Vec::new();
        let mut files = Vec::new();
        let mut sources = Vec::new();
        let attached = format!("{ATTACHMENT_DIR}/");
        for (path, on_disk) in walk(dir)? {
            if matches!(path.as_str(), "graph.json" | "graph.opml") {
                continue;
            }
            let is_note = without_md(&path).is_some();
            if !is_note || (is_utopia_export && path.starts_with(&attached)) {
                files.push(OtherFile { path, stored: None });
                sources.push(on_disk);
                continue;
            }
            let bytes = std::fs::read(&on_disk)?;
            let src = String::from_utf8(bytes).unwrap_or_else(|e| {
                let why = "is not UTF-8 text; the characters that could not be read are marked";
                problems.push((path.clone(), why.to_string()));
                String::from_utf8_lossy(e.as_bytes()).into_owned()
            });
            let mut note = read_note(&path, &src, &mut problems);
            if note.day.is_none() {
                note.day = parse_unambiguous_date(&note.title, &self.date_format);
            }
            if let Some(day) = note.day {
                note.title = self.date_format.format(day);
            }
            notes.push(note);
        }
        settle_folders(&mut notes);
        let mut vault = MarkdownVault {
            note_names: Names::of(notes.iter().map(|n| without_md(&n.path).unwrap_or(&n.path))),
            file_names: Names::of(files.iter().map(|f| f.path.as_str())),
            notes,
            is_utopia_export,
            problems,
            files,
            titles: HashMap::new(),
            date_format: self.date_format.clone(),
        };
        vault.settle_names();
        self.store_files(&mut vault, &sources)?;
        Ok(vault)
    }

    fn store_files(&self, vault: &mut MarkdownVault, sources: &[PathBuf]) -> Result<()> {
        let mut wanted = HashSet::new();
        let mut code = String::new();
        for (n, note) in vault.notes.iter().enumerate() {
            for b in &note.blocks {
                if b.kind != BlockKind::Code {
                    let targets = file_targets(&b.text);
                    wanted.extend(targets.iter().filter_map(|t| vault.other_file(n, t)));
                } else if vault.is_utopia_export && b.text.contains("blob:") {
                    code.push_str(&b.text);
                }
            }
        }
        for (i, source) in sources.iter().enumerate() {
            let path = vault.files[i].path.clone();
            if !wanted.contains(&i) && code.is_empty() {
                vault.problems.push((path, NOT_LINKED.into()));
                continue;
            }
            if std::fs::metadata(source)?.len() > MAX_BLOB_BYTES as u64 {
                let limit = MAX_BLOB_BYTES / (1024 * 1024);
                let why = format!("is larger than {limit} MB, so it was not imported");
                vault.problems.push((path, why));
                continue;
            }
            let bytes = std::fs::read(source)?;
            let hash = sha256_hex(&bytes);
            if !wanted.contains(&i) && !code.contains(&format!("blob:{hash}")) {
                vault.problems.push((path, NOT_LINKED.into()));
                continue;
            }
            let name = nfc(path.rsplit('/').next().unwrap_or(&path));
            let attachment = Attachment {
                mime: sniff_mime(&name, &bytes).to_string(),
                name,
                size: bytes.len() as u64,
                hash,
            };
            let bytes = match &self.blobs {
                BlobTarget::Dir(dir) => {
                    write_blob_file(dir, &attachment.hash, &bytes)?;
                    None
                }
                BlobTarget::Memory => Some(bytes),
                BlobTarget::Nowhere => None,
            };
            vault.files[i].stored = Some(StoredFile { attachment, bytes });
        }
        Ok(())
    }
}

const FOLDER_KEY: &str = "folder";

const NOT_LINKED: &str = "is not linked from a note, so it was not imported";

const FILE_EXTENSIONS: [&str; 33] = [
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "heic", "tif", "tiff", "pdf", "mp3",
    "wav", "m4a", "ogg", "flac", "3gp", "webm", "mp4", "mov", "mkv", "ogv", "canvas", "base",
    "zip", "csv", "doc", "docx", "xls", "xlsx", "ppt", "pptx",
];

impl MarkdownVault {
    pub fn notes(&self) -> usize {
        self.notes.len()
    }

    pub(super) fn take_files(&mut self) -> Vec<StoredFile> {
        self.files
            .iter_mut()
            .filter_map(|f| {
                let stored = f.stored.as_mut()?;
                Some(StoredFile {
                    attachment: stored.attachment.clone(),
                    bytes: stored.bytes.take(),
                })
            })
            .collect()
    }

    fn settle_names(&mut self) {
        for (i, n) in self.notes.iter().enumerate() {
            self.titles.entry(normalize_title(&n.title)).or_insert(i);
        }
        for i in 0..self.notes.len() {
            let own = normalize_title(&self.notes[i].title);
            let mut kept: Vec<String> = Vec::new();
            for alias in std::mem::take(&mut self.notes[i].aliases) {
                let alias = clean_title(&nfc(&alias));
                let k = normalize_title(&alias);
                if k.is_empty() || k == own || kept.iter().any(|a| normalize_title(a) == k) {
                    continue;
                }
                let is_day = parse_unambiguous_date(&k, &self.date_format).is_some();
                if is_day || self.titles.contains_key(&k) {
                    self.refuse_alias(i, &alias);
                    continue;
                }
                self.titles.insert(k, i);
                kept.push(alias);
            }
            self.notes[i].aliases = kept;
        }
    }

    fn refuse_alias(&mut self, note: usize, alias: &str) {
        self.problems.push((
            self.notes[note].path.clone(),
            format!("the alias \"{alias}\" names another page, so it was not added"),
        ));
    }

    pub(super) fn drop_alias(&mut self, note: usize, alias: &str) {
        self.titles.remove(&normalize_title(alias));
        self.notes[note].aliases.retain(|a| a != alias);
        self.refuse_alias(note, alias);
    }

    fn note_at(&self, from: usize, path: &str) -> Option<usize> {
        if path.is_empty() {
            return Some(from);
        }
        let path = without_md(path).unwrap_or(path);
        self.note_names
            .find(&self.notes[from].path, path)
            .or_else(|| self.titles.get(&normalize_title(path)).copied())
            .or_else(|| {
                let day = parse_unambiguous_date(path, &self.date_format)?;
                self.notes.iter().position(|n| n.day == Some(day))
            })
    }

    fn other_file(&self, from: usize, path: &str) -> Option<usize> {
        let exact = self.file_names.find(&self.notes[from].path, path)?;
        (self.note_at(from, path).is_none() || !self.files[exact].path.ends_with(".md"))
            .then_some(exact)
    }

    fn names(&self, title: &str, note: usize) -> bool {
        let day = parse_unambiguous_date(title, &self.date_format);
        match (day, self.notes[note].day) {
            (Some(a), b) => b == Some(a),
            (None, _) => self.titles.get(&normalize_title(title)) == Some(&note),
        }
    }

    pub(super) fn links(&self, note: usize) -> Links<'_> {
        Links {
            vault: self,
            note,
            missing: RefCell::default(),
        }
    }
}

pub(super) struct Links<'a> {
    vault: &'a MarkdownVault,
    note: usize,
    missing: RefCell<Vec<String>>,
}

impl Links<'_> {
    pub(super) fn into_missing(self) -> Vec<String> {
        self.missing.into_inner()
    }

    fn anchor(&self, path: &str, anchor: &str) -> Option<(usize, usize)> {
        let note = self.vault.note_at(self.note, path)?;
        let block = self.vault.notes[note].anchors.get(&anchor.to_lowercase())?;
        Some((note, *block))
    }
}

impl NoteLinks for Links<'_> {
    fn is_utopia_export(&self) -> bool {
        self.vault.is_utopia_export
    }

    fn has_note(&self, path: &str) -> bool {
        self.vault.note_at(self.note, path).is_some()
    }

    fn page(&self, path: &str, shown: Option<&str>) -> LinkedPage {
        let v = self.vault;
        let Some(note) = v.note_at(self.note, path) else {
            let title = without_md(path).unwrap_or(path).to_string();
            let same_day = |s: &str| {
                let day = parse_unambiguous_date(s, &v.date_format);
                day.is_some_and(|d| iso(d) == title)
            };
            return LinkedPage {
                shown_names_it: shown.is_some_and(|s| names_file(s, &title) || same_day(s)),
                title,
            };
        };
        let title = if !path.is_empty() && v.names(path, note) {
            path
        } else {
            &v.notes[note].title
        };
        LinkedPage {
            title: title.to_string(),
            shown_names_it: shown.is_some_and(|s| v.names(s, note)),
        }
    }

    fn block(&self, path: &str, anchor: &str) -> Option<String> {
        let found = self.anchor(path, anchor);
        let id = found.and_then(|(n, b)| self.vault.notes[n].ids.get(&b));
        if id.is_none() {
            let link = format!("the block link [[{path}#^{anchor}]]");
            self.missing.borrow_mut().push(link);
        }
        id.map(|id| id.0.clone())
    }

    fn block_text(&self, path: &str, anchor: &str) -> Option<String> {
        let (n, b) = self.anchor(path, anchor)?;
        Some(self.vault.notes[n].blocks[b].text.clone())
    }

    fn file(&self, path: &str) -> Option<LinkedFile> {
        let v = self.vault;
        let missing = || {
            self.missing.borrow_mut().push(format!("the file {path}"));
            Some(LinkedFile::Missing)
        };
        if let Some(i) = v.other_file(self.note, path) {
            return match &v.files[i].stored {
                Some(StoredFile { attachment: a, .. }) => Some(LinkedFile::Stored {
                    hash: a.hash.clone(),
                    name: a.name.clone(),
                    mime: a.mime.clone(),
                }),
                None => missing(),
            };
        }
        let ext = path.rsplit_once('.')?.1.to_ascii_lowercase();
        let names_a_file = !v.is_utopia_export
            && FILE_EXTENSIONS.contains(&ext.as_str())
            && v.note_at(self.note, path).is_none();
        if names_a_file {
            missing()
        } else {
            None
        }
    }
}

impl Store {
    pub fn vault_reader(&self) -> VaultReader {
        VaultReader {
            blobs: self.blob_dir().map_or(BlobTarget::Memory, BlobTarget::Dir),
            date_format: self.date_format.clone(),
        }
    }
}

pub(super) fn in_file(path: &str) -> impl Fn(StoreError) -> StoreError + '_ {
    move |e| StoreError::Invalid(format!("{path}: {e}"))
}
