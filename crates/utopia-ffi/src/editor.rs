use std::collections::{HashMap, HashSet};
use utopia_core::{attach, inline, BlockId, BlockKind, Command, PageId, PageState};
use utopia_store::{EditOpts, Store};

use crate::{kind_name, parse_day, FfiError, Graph, Result};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorLine {
    pub id: String,
    pub text: String,
    pub depth: u32,
    pub kind: String,
    pub level: u32,
    pub checked: bool,
    pub collapsed: bool,
    pub deadline: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorDay {
    pub link: String,
    pub date: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct EditorRow {
    pub line: EditorLine,
    pub created_ms: i64,
    pub days: Vec<EditorDay>,
    pub attachment_name: Option<String>,
    pub attachment_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct EditorQuote {
    pub block: String,
    pub text: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct EditorPage {
    pub id: String,
    pub title: String,
    pub day: Option<String>,
    pub aliases: Vec<String>,
    pub updated_ms: i64,
    pub links: Vec<String>,
    pub quotes: Vec<EditorQuote>,
    pub rows: Vec<EditorRow>,
}

#[derive(Clone, Debug, uniffi::Enum)]
pub enum EditorTarget {
    Page { id: String },
    Day { date: String },
    Title { title: String },
}

#[uniffi::export]
pub fn editor_block_id(uuid: String, created_ms: i64) -> Result<String> {
    let bits = u128::from_str_radix(&uuid.replace('-', ""), 16)
        .map_err(|_| invalid("Invalid capture identifier"))?;
    Ok(ulid::Ulid::from_parts(created_ms.max(0) as u64, bits).to_string())
}

fn invalid(msg: &str) -> FfiError {
    FfiError::Invalid { msg: msg.into() }
}

fn deadline(st: &PageState, parent: &BlockId) -> Option<(BlockId, String)> {
    if st.block(parent)?.kind != BlockKind::Todo {
        return None;
    }
    st.live_children(Some(parent)).into_iter().find_map(|id| {
        let node = st.block(&id)?;
        let date = node.text.strip_prefix("due:: ")?;
        (node.kind == BlockKind::Bullet && !st.has_live_children(&id) && parse_day(date).is_ok())
            .then(|| (id, date.to_owned()))
    })
}

fn snapshot(s: &mut Store, page: PageId, updated_ms: i64) -> Result<EditorPage> {
    let st = s.page_state(&page)?.clone();
    let mut hidden = HashSet::new();
    let mut rows = Vec::new();
    let mut links = Vec::new();
    let mut quotes = Vec::new();
    for (id, depth) in st.live_preorder() {
        if hidden.contains(&id) {
            continue;
        }
        let Some(b) = st.block(&id) else { continue };
        let (kind, level) = kind_name(b.kind);
        let due = deadline(&st, &id).map(|(child, day)| {
            hidden.insert(child);
            day
        });
        let refs = inline::extract_refs(&b.text);
        links.extend(
            refs.iter()
                .filter(|r| r.is_page_like())
                .map(|r| r.target.clone()),
        );
        for r in refs.iter().filter(|r| r.kind == inline::RefKind::Block) {
            let row = s.block_row(&BlockId(r.target.clone()))?;
            if let Some(row) = row.filter(|row| row.deleted_at.is_none()) {
                quotes.push(EditorQuote {
                    block: r.target.clone(),
                    text: inline::plain_text(&row.text),
                });
            }
        }
        let days = refs
            .into_iter()
            .filter(|r| r.kind == inline::RefKind::Page)
            .filter_map(|r| {
                let date = utopia_core::date::parse_unambiguous_date(&r.target, s.date_format())?;
                Some(EditorDay {
                    link: r.target,
                    date: date.to_string(),
                })
            })
            .collect();
        let file = attach::blob_refs(&b.text)
            .into_iter()
            .find(|r| r.range == (0..b.text.len()));
        rows.push(EditorRow {
            line: EditorLine {
                id: id.0.clone(),
                text: b.text.clone(),
                depth: depth as u32,
                kind: kind.to_owned(),
                level,
                checked: b.checked,
                collapsed: s.is_collapsed(&id),
                deadline: due,
            },
            created_ms: id.timestamp_ms().unwrap_or(b.created_at),
            days,
            attachment_path: file
                .as_ref()
                .and_then(|r| s.blob_path(&r.hash))
                .map(|p| p.to_string_lossy().into_owned()),
            attachment_name: file.map(|r| r.name),
        });
    }
    Ok(EditorPage {
        id: page.0.clone(),
        title: utopia_store::display_title(&st, s.date_format()),
        day: st.meta.daily_date.map(|d| d.to_string()),
        aliases: s.aliases(&page)?,
        updated_ms,
        links,
        quotes,
        rows,
    })
}

#[derive(Clone, PartialEq)]
struct Position {
    parent: Option<BlockId>,
    after: Option<BlockId>,
}

fn positions(lines: &[EditorLine]) -> Result<HashMap<BlockId, Position>> {
    let mut stack = Vec::new();
    let mut positions = HashMap::new();
    for b in lines {
        let depth = b.depth as usize;
        let id = BlockId(b.id.clone());
        if depth > stack.len() || !BlockId::is_valid_ref(&b.id) || positions.contains_key(&id) {
            return Err(invalid("Invalid outline structure"));
        }
        let after = stack.get(depth).cloned();
        stack.truncate(depth);
        positions.insert(
            id.clone(),
            Position {
                parent: stack.last().cloned(),
                after,
            },
        );
        stack.push(id);
    }
    Ok(positions)
}

impl EditorLine {
    fn block_kind(&self) -> Result<BlockKind> {
        Ok(match self.kind.as_str() {
            "todo" => BlockKind::Todo,
            "heading" => BlockKind::Heading(self.level.clamp(1, 6) as u8),
            "numbered" => BlockKind::Numbered,
            "bullet" => BlockKind::Bullet,
            "quote" => BlockKind::Quote,
            "code" => BlockKind::Code,
            _ => return Err(invalid("Unknown block kind")),
        })
    }
}

fn needs_move(
    id: &BlockId,
    old: &HashMap<BlockId, Position>,
    new: &HashMap<BlockId, Position>,
) -> bool {
    let (Some(was), Some(is)) = (old.get(id), new.get(id)) else {
        return true;
    };
    let stays = |b: &BlockId| {
        old.get(b)
            .zip(new.get(b))
            .is_some_and(|(o, n)| o.parent == n.parent)
    };
    let previous_that_stays = |side: &HashMap<BlockId, Position>| {
        let mut at = side[id].after.clone();
        while let Some(b) = at.take_if(|b| !stays(b)) {
            at = side[&b].after.clone();
        }
        at
    };
    was.parent != is.parent || previous_that_stays(old) != previous_that_stays(new)
}

fn edit(
    s: &mut Store,
    page: &PageId,
    before: &[EditorLine],
    after: &[EditorLine],
    capture: bool,
    typing_in: Option<BlockId>,
) -> Result<()> {
    let old = positions(before)?;
    let new = positions(after)?;
    let previous: HashMap<_, _> = before.iter().map(|b| (b.id.as_str(), b)).collect();
    let st = s.page_state(page)?.clone();
    let mut commands = Vec::new();
    let mut commit = Vec::new();
    let mut collapse = Vec::new();
    let mut deleted = Vec::new();
    for b in before {
        let id = BlockId(b.id.clone());
        if !new.contains_key(&id) && st.is_live(&id) {
            if let Some((child, _)) = deadline(&st, &id) {
                deleted.push(child);
            }
            deleted.push(id);
        }
    }
    for b in after {
        let id = BlockId(b.id.clone());
        let prev = previous.get(b.id.as_str()).copied();
        let mut pos = new[&id].clone();
        let moved = needs_move(&id, &old, &new);
        if prev == Some(b) && !moved {
            continue;
        }
        let current = st.block(&id);
        if capture && current.is_some() {
            continue;
        }
        if capture && pos.parent.is_none() && pos.after.is_none() {
            pos.after = st.last_child(None, true);
        }
        let kind = b.block_kind()?;
        if let Some(node) = current {
            let text = match prev {
                Some(p) => utopia_core::text::merge(&p.text, &b.text, &node.text),
                None => b.text.clone(),
            };
            if !node.live {
                if prev.is_some_and(|p| p.text == b.text) {
                    continue;
                }
                if node.moved_to.is_some() {
                    return Err(invalid("This block moved to another page."));
                }
                commands.push(Command::SetDeleted {
                    ids: vec![id.clone()],
                    deleted_at: None,
                });
            }
            if moved {
                commands.push(Command::MoveBlock {
                    id: id.clone(),
                    parent: pos.parent,
                    after: pos.after,
                });
            }
            if let Some(edit) = utopia_core::text::diff(&node.text, &text) {
                commands.push(Command::SetBlockText {
                    id: id.clone(),
                    edit,
                });
                commit.push(id.clone());
            }
        } else {
            if prev.is_some() {
                return Err(invalid("Block no longer exists"));
            }
            commands.push(Command::InsertBlock {
                id: id.clone(),
                parent: pos.parent,
                after: pos.after,
                text: b.text.clone(),
                kind,
            });
            commit.push(id.clone());
        }
        if prev.is_none_or(|p| p.kind != b.kind || p.level != b.level || p.checked != b.checked)
            && current.map_or(b.checked, |n| n.kind != kind || n.checked != b.checked)
        {
            commands.push(Command::SetBlockKind {
                id: id.clone(),
                kind,
                checked: b.checked,
            });
        }
        if prev.is_none_or(|p| p.deadline != b.deadline) {
            let existing = deadline(&st, &id);
            if let Some(date) = &b.deadline {
                let text = format!("due:: {}", parse_day(date)?);
                if let Some((child, day)) = existing {
                    if let Some(edit) = utopia_core::text::diff(&format!("due:: {day}"), &text) {
                        commands.push(Command::SetBlockText { id: child, edit });
                    }
                } else {
                    commands.push(Command::InsertBlock {
                        id: s.new_block_id(),
                        parent: Some(id.clone()),
                        after: None,
                        text,
                        kind: BlockKind::Bullet,
                    });
                }
            } else if let Some((child, _)) = existing {
                deleted.push(child);
            }
        }
        if prev.is_none_or(|p| p.collapsed != b.collapsed) && s.is_collapsed(&id) != b.collapsed {
            collapse.push((id, b.collapsed));
        }
    }
    if !deleted.is_empty() {
        commands.push(Command::SetDeleted {
            ids: deleted,
            deleted_at: Some(s.now()),
        });
    }
    if !commands.is_empty() {
        s.execute(page, commands, EditOpts::default())?;
    }
    for (id, collapsed) in collapse {
        s.set_collapsed(&id, collapsed)?;
    }
    for id in commit {
        if typing_in.as_ref() != Some(&id) {
            s.commit_block(page, &id)?;
        }
    }
    s.flush()?;
    Ok(())
}

#[uniffi::export]
impl Graph {
    pub fn editor_pages(&self) -> Result<Vec<EditorPage>> {
        self.with(|s| {
            s.visible_pages(true)?
                .into_iter()
                .map(|r| snapshot(s, r.id, r.updated_at))
                .collect()
        })
    }

    pub fn editor_apply(
        &self,
        target: EditorTarget,
        before: Vec<EditorLine>,
        after: Vec<EditorLine>,
        capture: bool,
        typing_in: Option<String>,
    ) -> Result<String> {
        self.with(|s| {
            let page = match target {
                EditorTarget::Page { id } => {
                    let id = PageId(id);
                    if !s.page_row(&id)?.is_some_and(|r| r.is_live()) {
                        return Err(invalid("Page no longer exists"));
                    }
                    id
                }
                EditorTarget::Day { date } => s.ensure_daily_page(parse_day(&date)?)?,
                EditorTarget::Title { title } => s.create_page(&title)?,
            };
            edit(s, &page, &before, &after, capture, typing_in.map(BlockId))?;
            Ok(page.0)
        })
    }

    pub fn editor_commit(&self, page_id: String, block_id: String) -> Result<()> {
        self.with(|s| {
            s.commit_block(&PageId(page_id), &BlockId(block_id))?;
            s.flush()?;
            Ok(())
        })
    }

    pub fn editor_attachment(&self, path: String) -> Result<String> {
        self.with(|s| {
            let file = s.attach_file(std::path::Path::new(&path))?;
            Ok(attach::markup(&file.name, &file.hash, &file.mime))
        })
    }
}
