use std::ops::Range;

use super::{insert_after, node, Focus, Plan};
use crate::command::{BlockKind, Command, TextEdit};
use crate::error::DomainError;
use crate::ids::BlockId;
use crate::markdown::{marked_line, parse_markdown_paste, OutlineItem};
use crate::text::floor_char_boundary;
use crate::tree::PageState;

fn replace_text(id: &BlockId, range: Range<usize>, insert: String) -> Plan {
    let caret = range.start + insert.len();
    Plan {
        cmds: vec![Command::SetBlockText {
            id: id.clone(),
            edit: TextEdit { range, insert },
        }],
        focus: None,
    }
    .focus(id, caret)
}

fn set_kind(id: &BlockId, item: &OutlineItem) -> Command {
    Command::SetBlockKind {
        id: id.clone(),
        kind: item.kind,
        checked: item.checked,
    }
}

pub fn paste(
    st: &PageState,
    id: &BlockId,
    selection: Range<usize>,
    pasted: &str,
) -> Result<Plan, DomainError> {
    let n = node(st, id)?;
    let start = floor_char_boundary(&n.text, selection.start);
    let end = floor_char_boundary(&n.text, selection.end.max(start));
    let pasted = pasted.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = pasted.trim_end_matches('\n');
    if trimmed.is_empty() && start == end {
        return Err(DomainError::NoOp);
    }
    if n.kind == BlockKind::Code {
        return Ok(replace_text(id, start..end, trimmed.to_string()));
    }
    let blank = n.text.is_empty() && n.children.is_empty();
    if !trimmed.contains('\n') {
        let marked = (blank && n.kind == BlockKind::Bullet)
            .then(|| marked_line(trimmed))
            .flatten();
        return Ok(match marked {
            Some(item) => {
                let mut plan = replace_text(id, 0..0, item.text.clone());
                plan.cmds.insert(0, set_kind(id, &item));
                plan
            }
            None => replace_text(id, start..end, trimmed.to_string()),
        });
    }
    let items = parse_markdown_paste(trimmed);
    let Some(first) = items.first() else {
        return Err(DomainError::NoOp);
    };
    let mut cmds = Vec::new();
    let mut rest = &items[..];
    if blank {
        if first.kind != BlockKind::Bullet {
            cmds.push(set_kind(id, first));
        }
        cmds.push(Command::SetBlockText {
            id: id.clone(),
            edit: TextEdit {
                range: 0..0,
                insert: first.text.clone(),
            },
        });
        rest = &items[1..];
    }
    let shaped: Vec<(usize, String, BlockKind)> = rest
        .iter()
        .map(|item| (item.depth, item.text.clone(), item.kind))
        .collect();
    let (tail, inserted) = insert_after(st, id, n.parent.clone(), &shaped);
    let ticked: Vec<Command> = tail
        .iter()
        .filter_map(|c| match c {
            Command::InsertBlock { id, .. } => Some(id),
            _ => None,
        })
        .zip(rest)
        .filter(|(_, item)| item.checked && item.kind == BlockKind::Todo)
        .map(|(id, item)| set_kind(id, item))
        .collect();
    cmds.extend(tail);
    cmds.extend(ticked);
    let focus = inserted.unwrap_or(Focus {
        block: id.clone(),
        offset: if blank {
            first.text.len()
        } else {
            n.text.len()
        },
    });
    Ok(Plan { cmds, focus: None }.focus(&focus.block, focus.offset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PageMeta;

    fn page(text: &str, kind: BlockKind) -> (PageState, BlockId) {
        let mut st = PageState::new("p".into(), PageMeta::default());
        let id = BlockId::new();
        st.apply(
            &Command::InsertBlock {
                id: id.clone(),
                parent: None,
                after: None,
                text: text.into(),
                kind,
            },
            0,
        )
        .unwrap();
        (st, id)
    }

    fn run(st: &mut PageState, plan: &Plan) {
        for c in &plan.cmds {
            st.apply(c, 1).unwrap();
        }
    }

    fn rows(st: &PageState) -> Vec<(usize, String, BlockKind, bool)> {
        st.live_preorder()
            .into_iter()
            .map(|(id, depth)| {
                let b = st.block(&id).unwrap();
                (depth, b.text.clone(), b.kind, b.checked)
            })
            .collect()
    }

    fn row(
        depth: usize,
        text: &str,
        kind: BlockKind,
        checked: bool,
    ) -> (usize, String, BlockKind, bool) {
        (depth, text.into(), kind, checked)
    }

    #[test]
    fn fr_2_10_pasted_markdown_into_an_empty_block_gives_block_kinds() {
        let (mut st, id) = page("", BlockKind::Bullet);
        let md = "### Summary\n- [ ] read\n  - [x] chapter one\n> a quote\n1. first\n2. second\n";
        let plan = paste(&st, &id, 0..0, md).unwrap();
        run(&mut st, &plan);
        assert_eq!(
            rows(&st),
            vec![
                row(0, "Summary", BlockKind::Heading(3), false),
                row(0, "read", BlockKind::Todo, false),
                row(1, "chapter one", BlockKind::Todo, true),
                row(0, "a quote", BlockKind::Quote, false),
                row(0, "first", BlockKind::Numbered, false),
                row(0, "second", BlockKind::Numbered, false),
            ]
        );
    }

    #[test]
    fn fr_2_10_pasting_into_a_block_with_text_keeps_its_text_and_kind() {
        let (mut st, id) = page("keep me", BlockKind::Bullet);
        let plan = paste(&st, &id, 4..4, "## Next\n- [ ] then").unwrap();
        run(&mut st, &plan);
        assert_eq!(
            rows(&st),
            vec![
                row(0, "keep me", BlockKind::Bullet, false),
                row(0, "Next", BlockKind::Heading(2), false),
                row(0, "then", BlockKind::Todo, false),
            ]
        );
    }

    #[test]
    fn fr_2_10_a_code_block_takes_the_paste_as_literal_text() {
        let (mut st, id) = page("rust\nfn a() {}", BlockKind::Code);
        let end = st.block(&id).unwrap().text.len();
        let plan = paste(
            &st,
            &id,
            end..end,
            "\n### not a heading\n- [ ] nor a to-do\n",
        )
        .unwrap();
        run(&mut st, &plan);
        assert_eq!(
            rows(&st),
            vec![row(
                0,
                "rust\nfn a() {}\n### not a heading\n- [ ] nor a to-do",
                BlockKind::Code,
                false
            )]
        );
        assert_eq!(
            plan.focus.unwrap().offset,
            st.block(&id).unwrap().text.len()
        );
    }

    #[test]
    fn fr_2_10_one_marked_line_makes_an_empty_block_that_kind() {
        let (mut st, id) = page("", BlockKind::Bullet);
        let plan = paste(&st, &id, 0..0, "### Summary").unwrap();
        run(&mut st, &plan);
        assert_eq!(
            rows(&st),
            vec![row(0, "Summary", BlockKind::Heading(3), false)]
        );
    }

    #[test]
    fn fr_2_10_one_line_into_text_stays_inline() {
        let (mut st, id) = page("ab", BlockKind::Bullet);
        let plan = paste(&st, &id, 1..1, "### x").unwrap();
        run(&mut st, &plan);
        assert_eq!(rows(&st), vec![row(0, "a### xb", BlockKind::Bullet, false)]);
        let (mut st, id) = page("", BlockKind::Bullet);
        let plan = paste(&st, &id, 0..0, "#tag and 1st").unwrap();
        run(&mut st, &plan);
        assert_eq!(
            rows(&st),
            vec![row(0, "#tag and 1st", BlockKind::Bullet, false)]
        );
    }
}
