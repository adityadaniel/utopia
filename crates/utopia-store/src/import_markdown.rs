mod vault;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use utopia_core::command::PageMetaPatch;
use utopia_core::inline::extract_refs;
use utopia_core::text::nfc;
use utopia_core::title::normalize_title;
use utopia_core::vault_import::to_utopia;
use utopia_core::{BlockId, BlockKind, Command, PageId};

pub use vault::{MarkdownVault, VaultReader};

use crate::attach::BlobState;
use crate::project::resolve_page_key;
use crate::{EditOpts, Result, Ship, Store};
use vault::{count, in_file, StoredFile};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownReport {
    pub created: usize,
    pub appended: usize,
    pub appended_to: Vec<String>,
    pub linked: usize,
    pub blocks: usize,
    pub attachments: usize,
    pub problems: Vec<(String, String)>,
    pub pages: Vec<PageId>,
}

impl MarkdownReport {
    pub fn notes(&self) -> usize {
        self.created + self.appended
    }
}

pub struct MarkdownImport {
    vault: MarkdownVault,
    files: std::vec::IntoIter<StoredFile>,
    prepared: usize,
    written: usize,
    used: HashSet<BlockId>,
    pages: HashMap<String, PageId>,
    wanted: Vec<String>,
    seen: HashSet<String>,
    report: MarkdownReport,
    bulk: bool,
}

impl MarkdownImport {
    pub fn new(mut vault: MarkdownVault) -> Self {
        let files = vault.take_files();
        let report = MarkdownReport {
            attachments: files.len(),
            ..Default::default()
        };
        Self {
            vault,
            files: files.into_iter(),
            prepared: 0,
            written: 0,
            used: HashSet::new(),
            pages: HashMap::new(),
            wanted: Vec::new(),
            seen: HashSet::new(),
            report,
            bulk: false,
        }
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.written, self.vault.notes.len())
    }

    pub fn finish(mut self) -> MarkdownReport {
        self.report.pages = self.pages.into_values().collect();
        self.report.problems = self.vault.problems;
        self.report.problems.sort();
        self.report.appended_to.sort();
        self.report.appended_to.dedup();
        self.report
    }

    fn want_pages(&mut self, text: &str) {
        for r in extract_refs(text).into_iter().filter(|r| r.is_page_like()) {
            if self.seen.insert(normalize_title(&r.target)) {
                self.wanted.push(r.target);
            }
        }
    }
}

impl Store {
    pub fn import_markdown(&mut self, dir: &Path) -> Result<MarkdownReport> {
        let vault = self.vault_reader().read(dir)?;
        self.import_vault(vault)
    }

    pub fn import_vault(&mut self, vault: MarkdownVault) -> Result<MarkdownReport> {
        let mut import = MarkdownImport::new(vault);
        while !self.import_step(&mut import, Duration::MAX)? {}
        self.sync_index()?;
        Ok(import.finish())
    }

    pub fn import_step(&mut self, import: &mut MarkdownImport, budget: Duration) -> Result<bool> {
        if !import.bulk {
            import.bulk = true;
            self.persister.set_bulk(true);
        }
        let step = self.import_some(import, budget);
        if !matches!(step, Ok(false)) {
            import.bulk = false;
            self.persister.set_bulk(false);
        }
        step
    }

    fn import_some(&mut self, import: &mut MarkdownImport, budget: Duration) -> Result<bool> {
        let started = Instant::now();
        self.sync_index()?;
        let writing = import.written < import.vault.notes.len();
        loop {
            if let Some(file) = import.files.next() {
                self.record_file(file)?;
            } else if import.prepared < import.vault.notes.len() {
                self.prepare_note(import)?;
            } else if import.written < import.vault.notes.len() {
                self.write_note(import)?;
            } else if writing {
                return Ok(false);
            } else if let Some(title) = import.wanted.pop() {
                self.create_linked(import, &title)?;
            } else {
                return Ok(true);
            }
            if started.elapsed() >= budget {
                return Ok(false);
            }
        }
    }

    fn record_file(&mut self, file: StoredFile) -> Result<()> {
        match file.bytes {
            Some(bytes) => self.add_blob(&file.attachment.name, &bytes).map(|_| ()),
            None => self.record(&file.attachment, BlobState::Pending),
        }
    }

    fn page_named(&self, title: &str) -> Result<Option<PageId>> {
        resolve_page_key(&self.conn, &normalize_title(title), &self.date_format)
    }

    fn prepare_note(&mut self, import: &mut MarkdownImport) -> Result<()> {
        let i = import.prepared;
        import.prepared += 1;
        let mut ids = HashMap::new();
        for (n, block) in import.vault.notes[i].blocks.iter().enumerate() {
            let Some(anchor) = &block.id else { continue };
            let kept = BlockId(anchor.clone());
            let free = BlockId::is_valid_ref(anchor)
                && !import.used.contains(&kept)
                && self.block_row(&kept)?.is_none();
            let id = if free { kept } else { BlockId::new() };
            import.used.insert(id.clone());
            ids.insert(n, id);
        }
        let note = &mut import.vault.notes[i];
        note.ids = ids;
        let page = match note.day {
            Some(day) => self.live_daily(day)?,
            None => self.page_named(&note.title)?,
        };
        for alias in note.aliases.clone() {
            let owner = self.page_named(&alias)?;
            if owner.is_some() && owner != page {
                import.vault.drop_alias(i, &alias);
            }
        }
        Ok(())
    }

    fn page_for_note(&mut self, import: &mut MarkdownImport, i: usize) -> Result<PageId> {
        let note = &import.vault.notes[i];
        let key = normalize_title(&note.title);
        if let Some(page) = import.pages.get(&key).cloned() {
            if self.page_state(&page)?.meta.deleted_at.is_none() {
                import.report.appended += 1;
                return Ok(page);
            }
        }
        let known = match note.day {
            Some(day) => self.live_daily(day)?,
            None => self.page_named(&note.title)?,
        };
        let page = match (known, note.day) {
            (Some(page), _) => {
                import.report.appended += 1;
                let title = self.page_state(&page)?.meta.title.clone();
                import.report.appended_to.push(title);
                page
            }
            (None, day) => {
                import.report.created += 1;
                match day {
                    Some(day) => self.ensure_daily_page_with(day, Ship::Later)?,
                    None => self.create_page_with(&note.title, Ship::Later)?,
                }
            }
        };
        import.pages.insert(key, page.clone());
        Ok(page)
    }

    fn write_note(&mut self, import: &mut MarkdownImport) -> Result<()> {
        let i = import.written;
        import.written += 1;
        let path = import.vault.notes[i].path.clone();
        let page = self.page_for_note(import, i).map_err(in_file(&path))?;
        let links = import.vault.links(i);
        let note = &import.vault.notes[i];
        let state = self.page_state(&page)?;
        let mut cmds = Vec::with_capacity(note.blocks.len() + 1);
        let mut aliases = state.meta.aliases.clone();
        for alias in &note.aliases {
            let key = normalize_title(alias);
            if aliases.iter().all(|a| normalize_title(a) != key) {
                aliases.push(alias.clone());
            }
        }
        if aliases.len() > state.meta.aliases.len() {
            cmds.push(Command::SetPageMeta(PageMetaPatch {
                aliases: Some(aliases),
                ..Default::default()
            }));
        }
        let mut last: HashMap<Option<usize>, BlockId> = HashMap::new();
        if let Some(b) = state.last_child(None, false) {
            last.insert(None, b);
        }
        let mut ids: Vec<BlockId> = Vec::with_capacity(note.blocks.len());
        let mut texts = Vec::new();
        let mut highlights = 0;
        for (n, b) in note.blocks.iter().enumerate() {
            let id = note.ids.get(&n).cloned().unwrap_or_else(BlockId::new);
            let text = if b.kind == BlockKind::Code {
                nfc(&b.text)
            } else {
                let text = nfc(&to_utopia(&b.text, &links));
                highlights += text.matches("{{highlight: blob:").count();
                texts.push(text.clone());
                text
            };
            cmds.push(Command::InsertBlock {
                id: id.clone(),
                parent: b.parent.map(|p| ids[p].clone()),
                after: last.insert(b.parent, id.clone()),
                text,
                kind: b.kind,
            });
            if b.checked {
                cmds.push(Command::SetBlockKind {
                    id: id.clone(),
                    kind: b.kind,
                    checked: true,
                });
            }
            ids.push(id);
        }
        let mut problems: Vec<String> = links
            .into_missing()
            .into_iter()
            .map(|what| format!("{what} is not in the folder"))
            .collect();
        if highlights > 0 {
            problems.push(format!(
                "{} kept the page but not the marked area",
                count(highlights, "PDF highlight")
            ));
        }
        import.report.blocks += ids.len();
        if !import.vault.is_utopia_export {
            for text in &texts {
                import.want_pages(text);
            }
        }
        let problems = problems.into_iter().map(|p| (path.clone(), p));
        import.vault.problems.extend(problems);
        let opts = EditOpts {
            no_undo: true,
            ..Default::default()
        };
        self.execute(&page, cmds, opts)
            .and_then(|_| self.flush())
            .map_err(in_file(&path))
    }

    fn create_linked(&mut self, import: &mut MarkdownImport, title: &str) -> Result<()> {
        let key = normalize_title(title);
        if key.is_empty() || import.pages.contains_key(&key) || self.page_named(title)?.is_some() {
            return Ok(());
        }
        let page = self.create_page_with(title, Ship::Later)?;
        import.pages.insert(key, page);
        import.report.linked += 1;
        self.flush()
    }
}
