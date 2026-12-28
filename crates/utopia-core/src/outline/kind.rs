use super::{node, Focus, Plan};
use crate::command::{BlockKind, Command, TextEdit};
use crate::error::DomainError;
use crate::ids::BlockId;
use crate::markdown::{stale_marker, typed_marker};
use crate::tree::PageState;

fn drop_marker(id: &BlockId, len: usize) -> Command {
    Command::SetBlockText {
        id: id.clone(),
        edit: TextEdit {
            range: 0..len,
            insert: String::new(),
        },
    }
}

pub fn set_kind(
    st: &PageState,
    id: &BlockId,
    kind: BlockKind,
    checked: bool,
) -> Result<Plan, DomainError> {
    let n = node(st, id)?;
    let stale = stale_marker(&n.text, n.kind, kind);
    let checked = checked || (kind == BlockKind::Todo && stale.is_some_and(|(c, _)| c));
    let mut cmds = vec![Command::SetBlockKind {
        id: id.clone(),
        kind,
        checked,
    }];
    if let Some((_, len)) = stale {
        cmds.push(drop_marker(id, len));
    }
    Ok(Plan { cmds, focus: None })
}

pub fn typed_marker_plan(st: &PageState, id: &BlockId, caret: usize) -> Option<Plan> {
    let n = st.block(id)?;
    if n.kind != BlockKind::Bullet {
        return None;
    }
    let (kind, checked) = typed_marker(n.text.get(..caret)?)?;
    Some(Plan {
        cmds: vec![
            Command::SetBlockKind {
                id: id.clone(),
                kind,
                checked,
            },
            drop_marker(id, caret),
        ],
        focus: Some(Focus {
            block: id.clone(),
            offset: 0,
        }),
    })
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

    #[test]
    fn fr_2_20_heading_3_on_a_literal_marker_drops_the_marker() {
        let (mut st, id) = page("### Summary", BlockKind::Bullet);
        let plan = set_kind(&st, &id, BlockKind::Heading(3), false).unwrap();
        run(&mut st, &plan);
        let b = st.block(&id).unwrap();
        assert_eq!(
            (b.kind, b.text.as_str()),
            (BlockKind::Heading(3), "Summary")
        );
    }

    #[test]
    fn fr_2_20_a_kind_with_another_marker_keeps_the_text() {
        let (mut st, id) = page("> said", BlockKind::Bullet);
        let plan = set_kind(&st, &id, BlockKind::Heading(1), false).unwrap();
        run(&mut st, &plan);
        assert_eq!(st.block(&id).unwrap().text, "> said");
        let (mut st, id) = page("### kept", BlockKind::Heading(2));
        let plan = set_kind(&st, &id, BlockKind::Heading(3), false).unwrap();
        run(&mut st, &plan);
        assert_eq!(st.block(&id).unwrap().text, "### kept");
    }

    #[test]
    fn fr_2_13_a_done_marker_makes_a_done_to_do() {
        let (mut st, id) = page("[x] call", BlockKind::Bullet);
        let plan = set_kind(&st, &id, BlockKind::Todo, false).unwrap();
        run(&mut st, &plan);
        let b = st.block(&id).unwrap();
        assert_eq!(
            (b.kind, b.checked, b.text.as_str()),
            (BlockKind::Todo, true, "call")
        );
    }

    #[test]
    fn fr_2_13_typed_marker_converts_only_a_plain_block() {
        let (st, id) = page("### Summary", BlockKind::Bullet);
        assert!(typed_marker_plan(&st, &id, 4).is_some());
        assert!(typed_marker_plan(&st, &id, 3).is_none());
        let (st, id) = page("### ", BlockKind::Code);
        assert!(typed_marker_plan(&st, &id, 4).is_none());
        let (mut st, id) = page("[ ] rest", BlockKind::Bullet);
        let plan = typed_marker_plan(&st, &id, 4).unwrap();
        run(&mut st, &plan);
        let b = st.block(&id).unwrap();
        assert_eq!(
            (b.kind, b.checked, b.text.as_str()),
            (BlockKind::Todo, false, "rest")
        );
    }
}
