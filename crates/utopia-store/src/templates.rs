use utopia_core::markdown::literal_marker;
use utopia_core::{BlockId, BlockKind, Command, PageId, PageState};

use crate::{EditOpts, Result, Store};

pub const TEMPLATE_PREFIX: &str = "templates/";

fn copied_kind(kind: BlockKind, checked: bool, text: &str) -> (BlockKind, bool, &str) {
    match (kind, literal_marker(text)) {
        (BlockKind::Bullet, Some((kind, checked, len))) => (kind, checked, &text[len..]),
        _ => (kind, checked, text),
    }
}

fn copy_block(
    t: &PageState,
    id: &BlockId,
    parent: Option<BlockId>,
    after: Option<BlockId>,
    cmds: &mut Vec<Command>,
) -> BlockId {
    let b = t
        .block(id)
        .expect("live_children and live_roots name blocks of this page");
    let (kind, checked, text) = copied_kind(b.kind, b.checked, &b.text);
    let new = BlockId::new();
    cmds.push(Command::InsertBlock {
        id: new.clone(),
        parent,
        after,
        text: text.to_string(),
        kind,
    });
    if checked {
        cmds.push(Command::SetBlockKind {
            id: new.clone(),
            kind,
            checked: true,
        });
    }
    let mut prev = None;
    for c in t.live_children(Some(id)) {
        prev = Some(copy_block(t, &c, Some(new.clone()), prev, cmds));
    }
    new
}

impl Store {
    pub fn template_pages(&mut self) -> Result<Vec<(PageId, String)>> {
        Ok(self
            .list_pages(false)?
            .into_iter()
            .filter_map(|p| {
                p.title_key
                    .strip_prefix(TEMPLATE_PREFIX)
                    .filter(|n| !n.is_empty())
                    .map(|n| (p.id.clone(), n.to_string()))
            })
            .collect())
    }

    pub(crate) fn template_cmds(
        &mut self,
        template: &PageId,
        parent: Option<&BlockId>,
        after: Option<&BlockId>,
    ) -> Result<Vec<Command>> {
        let t = self.page_state(template)?.clone();
        let mut cmds = Vec::new();
        let mut last_root = after.cloned();
        for r in t.live_roots() {
            last_root = Some(copy_block(&t, &r, parent.cloned(), last_root, &mut cmds));
        }
        Ok(cmds)
    }

    pub fn apply_template(
        &mut self,
        page: &PageId,
        parent: Option<&BlockId>,
        after: Option<&BlockId>,
        template: &PageId,
    ) -> Result<Option<BlockId>> {
        let cmds = self.template_cmds(template, parent, after)?;
        let first = cmds.iter().find_map(|c| c.block_id().cloned());
        if cmds.is_empty() {
            return Ok(None);
        }
        self.seal_undo();
        self.execute(page, cmds, EditOpts::default())?;
        self.seal_undo();
        Ok(first)
    }

    pub(crate) fn fill_new_daily(&mut self, page: &PageId) -> Result<Option<BlockId>> {
        if !self.page_state(page)?.live_roots().is_empty() {
            return Ok(None);
        }
        let template = self.find_page(&format!("{TEMPLATE_PREFIX}journal"))?;
        let Some(template) = template.filter(|t| t != page) else {
            return Ok(None);
        };
        let cmds = self.template_cmds(&template, None, None)?;
        if cmds.is_empty() {
            return Ok(None);
        }
        let first = cmds.iter().find_map(|c| c.block_id().cloned());
        self.execute(
            page,
            cmds,
            EditOpts {
                no_undo: true,
                ..Default::default()
            },
        )?;
        Ok(first)
    }
}
