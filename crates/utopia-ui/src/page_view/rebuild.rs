use std::collections::HashSet;

use chrono::TimeZone;
use gpui::{div, prelude::*, px, AnyElement, Context, FocusHandle, Focusable};
use utopia_core::inline::{extract_refs, plain_text};
use utopia_core::{BlockId, PageId};
use utopia_store::LinkedRefs;

use super::model::{human_size, Header, Invalidation, Item, Mode};
use super::properties::leading_properties;
use super::{open_event, PageView, PageViewEvent, RowItem};
use crate::app_state::AppState;
use crate::theme::CONTENT_PADDING_X;

pub(super) const MAX_EMBED_DEPTH: u8 = 3;
pub(super) const MAX_QUERY_HITS: usize = 50;
pub(super) const MAX_EMBED_BLOCKS: usize = 100;

impl PageView {
    pub(super) fn sync_preferences(&mut self, cx: &mut Context<Self>) {
        let children = crate::appearance::ref_children(cx);
        if self.ref_children_limit != children {
            self.ref_children_limit = children;
            self.cycle
                .invalidate(Invalidation::prefs() | Invalidation::rows());
        }
    }

    pub(super) fn rebuild_if_dirty(&mut self, cx: &mut Context<Self>) {
        self.sync_preferences(cx);
        if self.cycle.dirty() {
            self.rebuild(cx);
        }
    }

    pub(super) fn replace_items(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        let old_len = self.items.len();
        self.items = items;
        self.splice_items(old_len, cx);
    }

    pub(super) fn splice_items(&mut self, old_len: usize, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let host = cx.entity_id();
        let editor = self.editor.read(cx);
        let handle = editor.focus_handle(cx);
        let property_editing = self.property_edit.is_some();
        let handles: Vec<Option<FocusHandle>> = self
            .items
            .iter()
            .map(|i| match i {
                Item::Row(r)
                    if editor.is_editing(host, &r.page, &r.block)
                        && !self.edits_in_reference(&r.block) =>
                {
                    Some(handle.clone())
                }
                Item::Hit { panel, hit, .. } if self.hit_is_edited(panel, hit, host, editor) => {
                    Some(handle.clone())
                }
                Item::Header
                    if property_editing && editor.target().is_some_and(|t| t.host == host) =>
                {
                    Some(handle.clone())
                }
                _ => None,
            })
            .collect();
        self.focused_rows = handles.iter().filter(|h| h.is_some()).count();
        self.list.splice_focusable(0..old_len, handles);
        if top.item_ix > 0 || top.offset_in_item > px(0.) {
            self.list.scroll_to(top);
        }
    }

    pub(super) fn rebuild(&mut self, cx: &mut Context<Self>) {
        #[cfg(debug_assertions)]
        {
            self.rebuilds += 1;
            if self.in_render {
                self.frame_rebuilds += 1;
            }
        }
        self.sync_preferences(cx);
        self.drop_stale_reference_edit(cx);
        let store = self.app.read(cx).version;
        self.rebuild_rows(cx);
        self.refresh_block_selection(cx);
        self.interest = self.interest_after_build();
        self.cycle.built(store);
    }

    pub(super) fn rebuild_rows(&mut self, cx: &mut Context<Self>) {
        if !self.is_journal() {
            self.day_headings.clear();
        }
        let (page, zoom, feed) = match &self.mode {
            Mode::Empty => {
                self.replace_items(Vec::new(), cx);
                return;
            }
            Mode::Page { page } => (page.clone(), None, None),
            Mode::Zoomed { page, root } => (page.clone(), Some(root.clone()), None),
            Mode::Journal { today, journal } => {
                (today.clone(), None, Some(journal.feed.want_through()))
            }
        };
        if let Some(want_through) = feed {
            self.rebuild_journal(page, want_through, cx);
            return;
        }
        let open_embeds = self.open_embeds.clone();
        let refs_version = self.app.read(cx).refs_version;
        let need_refs = self.refs_key != Some((page.clone(), zoom.clone(), refs_version));
        let query = self.query.clone();
        let (header, rows, refs) = self.app.update(cx, |app, _| {
            let mut header = Header::default();
            let collapsed = app.store.collapsed_set().clone();
            let Ok(st) = app.store.page_state(&page).cloned() else {
                header.missing = true;
                return (header, Vec::new(), None);
            };
            header.title = utopia_store::display_title(&st, app.store.date_format());
            header.deleted = st.meta.deleted_at.is_some();
            header.kind = st.meta.kind;
            header.draft = app.store.is_draft(&page);
            let config_page = app.store.property_config_page();
            header.icon_config_page = app.report(config_page).flatten();
            if zoom.is_none() {
                let choices = app.store.property_icon_choices();
                let choices = app.report(choices).unwrap_or_default();
                let fmt = app.store.date_format().clone();
                header.properties = leading_properties(&st, &choices, &fmt);
                header.first_mentioned = chrono::Local
                    .timestamp_millis_opt(st.meta.created_at)
                    .single()
                    .map(|dt| dt.date_naive())
                    .filter(|_| st.meta.created_at > 0 && st.meta.daily_date.is_none())
                    .map(|d| (d, fmt.format(d)));
            }
            header.date = st.meta.daily_date;
            header.aliases = st.meta.aliases.clone();
            if let Some(z) = &zoom {
                for a in st
                    .ancestors(z)
                    .into_iter()
                    .chain(std::iter::once(z.clone()))
                {
                    let t = st
                        .block(&a)
                        .map(|b| plain_text(&b.text))
                        .unwrap_or_default();
                    header.zoom_path.push((a, t));
                }
            }
            let mut rows = Vec::new();
            let mut skip: Vec<BlockId> =
                header.properties.iter().map(|p| p.block.clone()).collect();
            if let Some(pending) = &self.pending_property {
                skip.push(pending.clone());
            }
            if let Some(editing) = &self.property_edit {
                skip.push(editing.clone());
            }
            push_page_rows(
                app,
                &st,
                &page,
                zoom.as_ref(),
                &collapsed,
                &open_embeds,
                &skip,
                &mut rows,
            );
            let refs = if need_refs {
                Some(match &zoom {
                    Some(z) => {
                        let hits = app.store.block_backlinks(z).unwrap_or_default();
                        let mut groups: Vec<utopia_store::RefGroup> = Vec::new();
                        for h in hits {
                            match groups.iter_mut().find(|g| g.page.id == h.page) {
                                Some(g) => g.hits.push(h),
                                None => {
                                    if let Ok(Some(p)) = app.store.page_row(&h.page) {
                                        groups.push(utopia_store::RefGroup {
                                            page: p,
                                            hits: vec![h],
                                        });
                                    }
                                }
                            }
                        }
                        let total = groups.iter().map(|g| g.hits.len()).sum();
                        LinkedRefs { total, groups }
                    }
                    None => app
                        .store
                        .linked_references(&page, &query)
                        .unwrap_or_default(),
                })
            } else {
                None
            };
            (header, rows, refs)
        });
        if let Some(refs) = refs {
            self.refs_read_from_index(cx);
            self.refs = refs;
            self.refs_key = Some((page.clone(), zoom.clone(), refs_version));
            self.suggestions = self.compute_suggestions(&page, cx);
        }
        self.header = header;
        self.self_titles = std::iter::once(self.header.title.clone())
            .chain(self.header.aliases.iter().cloned())
            .filter(|t| !t.is_empty())
            .map(|t| utopia_core::title::normalize_title(&t))
            .collect();
        let mut items = vec![Item::Header];
        if self.header.missing {
            self.replace_items(items, cx);
            return;
        }
        if !rows.iter().any(|i| matches!(i, Item::Row(_))) {
            items.push(Item::Empty);
        }
        for r in rows {
            items.push(r);
        }
        self.push_refs(&mut items, cx);
        if zoom.is_none() {
            let current = self
                .unlinked
                .as_ref()
                .filter(|(v, _)| *v == refs_version)
                .filter(|_| self.unlinked_open);
            let count = current.map(|(_, m)| m.len());
            let mentions = current.map(|(_, m)| m.clone());
            items.push(Item::UnlinkedHeader {
                count,
                open: self.unlinked_open,
            });
            if self.unlinked_open {
                match mentions {
                    Some(m) if !m.is_empty() => items.extend(m.into_iter().map(Item::Mention)),
                    Some(_) => items.push(Item::NoMentions),
                    None => {}
                }
                items.push(Item::UnlinkedEnd);
            }
        }
        self.replace_items(items, cx);
    }

    pub(super) fn render_body_item(
        &mut self,
        ix: usize,
        item: Item,
        th: &crate::theme::Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            Item::Notice { depth, text } => div()
                .pl(px(self.text_left(depth, cx)))
                .text_size(px(crate::theme::BODY_SIZE))
                .text_color(th.muted)
                .child(text)
                .into_any_element(),
            Item::QueryHeader { depth, label } => div()
                .debug_selector(|| "query-header".into())
                .pl(px(self.text_left(depth, cx)))
                .pt_1()
                .text_size(px(crate::theme::CAPTION_SIZE))
                .text_color(th.muted)
                .child(label)
                .into_any_element(),
            Item::QueryHit { depth, hit } => {
                let page = hit.page.clone();
                let block = hit.block.clone();
                let text = self.render_rich(
                    &hit.text,
                    &hit.block,
                    None,
                    crate::appearance::density(cx).line_height(),
                    0,
                    cx,
                );
                div()
                    .id(("query-hit", ix))
                    .pl(px(self.text_left(depth, cx)))
                    .pr_4()
                    .py_0p5()
                    .flex()
                    .gap_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover))
                    .child(
                        div()
                            .flex_none()
                            .w(px(crate::theme::REF_TITLE_WIDTH))
                            .overflow_hidden()
                            .text_size(px(crate::theme::BODY_SIZE))
                            .text_color(th.link)
                            .child(hit.page_title.clone()),
                    )
                    .child(div().flex_1().child(text))
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                        this.editor.update(cx, |ed, cx| ed.end(cx));
                        cx.emit(open_event(
                            page.clone(),
                            None,
                            Some(block.clone()),
                            &e.modifiers(),
                        ));
                    }))
                    .into_any_element()
            }
            Item::Attachment {
                depth,
                blob,
                path,
                size,
                present,
                host,
            } => {
                use utopia_core::attach::BlobKind;
                let pad = px(self.text_left(depth, cx));
                let open_path = path.clone();
                let kind = blob.kind;
                match (kind, path.clone()) {
                    (BlobKind::Image, Some(p)) => div()
                        .id(("attachment", ix))
                        .debug_selector(|| "attachment-image".into())
                        .pl(pad)
                        .py_1()
                        .cursor_pointer()
                        .child(
                            gpui::img(p)
                                .max_w(px(480.))
                                .max_h(px(320.))
                                .rounded(px(crate::theme::RADIUS_CONTROL))
                                .object_fit(gpui::ObjectFit::Contain),
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            if let Some(p) = &open_path {
                                cx.open_with_system(p);
                            }
                        }))
                        .into_any_element(),
                    _ => {
                        let icon = match kind {
                            BlobKind::Image => "🖼",
                            BlobKind::Pdf => "📄",
                            BlobKind::File => "📎",
                        };
                        let detail = match (present, size) {
                            (false, _) => "waiting for sync".to_string(),
                            (true, Some(n)) => human_size(n),
                            (true, None) => String::new(),
                        };
                        let (hash, name) = (blob.hash.clone(), blob.name.clone());
                        let host = host.clone();
                        div()
                            .id(("attachment", ix))
                            .debug_selector(|| "attachment-chip".into())
                            .pl(pad)
                            .py_0p5()
                            .flex()
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(crate::theme::RADIUS_CONTROL))
                                    .bg(th.line_soft)
                                    .text_size(px(crate::theme::BODY_SIZE))
                                    .when(path.is_some(), |d| {
                                        d.cursor_pointer().hover(|s| s.bg(th.hover))
                                    })
                                    .child(icon)
                                    .child(blob.name.clone())
                                    .child(
                                        div()
                                            .text_size(px(crate::theme::CAPTION_SIZE))
                                            .text_color(th.ink_3)
                                            .child(detail),
                                    ),
                            )
                            .on_click(cx.listener(move |_, _, _, cx| match (kind, &open_path) {
                                (BlobKind::Pdf, Some(_)) => cx.emit(PageViewEvent::OpenPdf {
                                    hash: hash.clone(),
                                    name: name.clone(),
                                    page: None,
                                    host: Some(host.clone()),
                                }),
                                (_, Some(p)) => cx.open_with_system(p),
                                _ => {}
                            }))
                            .into_any_element()
                    }
                }
            }
            Item::Empty => div()
                .id("empty")
                .debug_selector(|| "empty".into())
                .px(px(CONTENT_PADDING_X))
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .cursor_text()
                .child(
                    div()
                        .debug_selector(|| "empty-bullet".into())
                        .size(px(6.))
                        .flex_none()
                        .rounded_full()
                        .bg(th.line_strong),
                )
                .child(div().text_color(th.muted).child("Click to start writing"))
                .on_click(cx.listener(|this, _, window, cx| this.focus_first(window, cx)))
                .into_any_element(),
            _ => unreachable!("non-body item passed to render_body_item"),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_page_rows(
    app: &mut AppState,
    st: &utopia_core::PageState,
    page: &PageId,
    zoom: Option<&BlockId>,
    collapsed: &HashSet<BlockId>,
    open_embeds: &HashSet<(BlockId, String)>,
    skip: &[BlockId],
    out: &mut Vec<Item>,
) {
    let mut folded: Option<usize> = None;
    for (id, depth) in st.visible_rows(zoom, &|b| collapsed.contains(b)) {
        if folded.is_some_and(|d| depth > d) {
            continue;
        }
        folded = None;
        let Some(b) = st.block(&id) else { continue };
        if skip.contains(&id) {
            folded = Some(depth);
            continue;
        }
        let item = RowItem {
            page: page.clone(),
            block: id.clone(),
            text: b.text.clone(),
            depth,
            has_children: st.has_live_children(&id),
            collapsed: collapsed.contains(&id),
            embed: 0,
            kind: b.kind,
            checked: b.checked,
            number: st.index_in_parent(&id, true).map_or(1, |i| i + 1),
        };
        push_with_embeds(
            app,
            item,
            open_embeds,
            collapsed,
            &mut vec![id.clone()],
            out,
        );
    }
}

pub(super) fn embed_uids(text: &str) -> Vec<String> {
    fn walk(nodes: &[utopia_core::inline::Inline], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                utopia_core::inline::Inline::Embed { uid, .. } => out.push(uid.clone()),
                utopia_core::inline::Inline::Emph { children, .. } => walk(children, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&utopia_core::inline::parse(text), &mut out);
    out
}

pub(super) fn push_with_embeds(
    app: &mut AppState,
    item: RowItem,
    open: &HashSet<(BlockId, String)>,
    collapsed: &HashSet<BlockId>,
    chain: &mut Vec<BlockId>,
    out: &mut Vec<Item>,
) {
    let embedded = embed_uids(&item.text);
    let refs: Vec<String> = extract_refs(&item.text)
        .into_iter()
        .filter(|r| r.kind == utopia_core::inline::RefKind::Block)
        .map(|r| r.target)
        .filter(|uid| embedded.contains(uid) || open.contains(&(item.block.clone(), uid.clone())))
        .collect();
    let depth = item.depth;
    let embed = item.embed;
    let query = utopia_core::query::query_block(&item.text);
    let mut blobs = utopia_core::attach::blob_refs(&item.text);
    let host_block = item.block.clone();
    let mut seen = HashSet::new();
    blobs.retain(|b| seen.insert(b.hash.clone()));
    out.push(Item::Row(item));
    for blob in blobs {
        let path = app.store.blob_path(&blob.hash);
        let size = app
            .store
            .attachment(&blob.hash)
            .ok()
            .flatten()
            .map(|a| a.size);
        let present = app.store.has_blob(&blob.hash);
        out.push(Item::Attachment {
            depth: depth + 1,
            blob,
            path,
            size,
            present,
            host: host_block.clone(),
        });
    }
    match query {
        Some(Ok(expr)) => match app.store.run_query(&expr, MAX_QUERY_HITS) {
            Ok(r) => {
                let shown = if r.total > r.hits.len() {
                    format!("{} of {}", r.hits.len(), r.total)
                } else {
                    r.total.to_string()
                };
                out.push(Item::QueryHeader {
                    depth: depth + 1,
                    label: format!("Query {expr} · {shown} results").into(),
                });
                out.extend(r.hits.into_iter().map(|hit| Item::QueryHit {
                    depth: depth + 1,
                    hit,
                }));
            }
            Err(e) => out.push(Item::Notice {
                depth: depth + 1,
                text: format!("Query failed: {e}").into(),
            }),
        },
        Some(Err(e)) => out.push(Item::Notice {
            depth: depth + 1,
            text: format!("Query syntax: {e}").into(),
        }),
        None => {}
    }
    for uid in refs {
        let target = BlockId(uid.clone());
        if chain.contains(&target) || embed >= MAX_EMBED_DEPTH {
            out.push(Item::Notice {
                depth: depth + 1,
                text: "↻ cyclic reference".into(),
            });
            continue;
        }
        let Ok(Some(row)) = app.store.block_row(&target) else {
            out.push(Item::Notice {
                depth: depth + 1,
                text: format!("Missing block (({uid}))").into(),
            });
            continue;
        };
        let Ok(st) = app.store.page_state(&row.page_id).cloned() else {
            continue;
        };
        if !st.is_live(&target) {
            out.push(Item::Notice {
                depth: depth + 1,
                text: "deleted block".into(),
            });
            continue;
        }
        let mut count = 0;
        let mut rows: Vec<(BlockId, usize)> = vec![(target.clone(), 0)];
        rows.extend(
            st.visible_rows(Some(&target), &|b| collapsed.contains(b))
                .into_iter()
                .map(|(id, d)| (id, d + 1)),
        );
        for (id, d) in rows {
            count += 1;
            if count > MAX_EMBED_BLOCKS {
                break;
            }
            let Some(b) = st.block(&id) else { continue };
            let child = RowItem {
                page: row.page_id.clone(),
                block: id.clone(),
                text: b.text.clone(),
                depth: depth + 1 + d,
                has_children: st.has_live_children(&id),
                collapsed: collapsed.contains(&id),
                embed: embed + 1,
                kind: b.kind,
                checked: b.checked,
                number: st.index_in_parent(&id, true).map_or(1, |i| i + 1),
            };
            chain.push(target.clone());
            push_with_embeds(app, child, open, collapsed, chain, out);
            chain.pop();
        }
    }
}
