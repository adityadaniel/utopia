use std::collections::HashMap;

use gpui::{
    anchored, deferred, div, point, prelude::*, px, AnyElement, Context, Corner, SharedString,
};
use utopia_core::{BlockId, PageId, PageKind};
use utopia_store::{LinkedRefs, Mention, RefSort};

use super::model::{ControlChoice, ControlMenu, Invalidation, Item, Mode};
use super::PageView;
use crate::theme::{quiet_menu, ref_type_label, theme, MENU_OFFSET};

pub(super) const GROUP_PREVIEW: usize = 3;
const REF_FILTER_WIDTH: f32 = 240.;
const REF_FILTER_MIN_WIDTH: f32 = 80.;

#[derive(Debug, Clone, PartialEq)]
pub struct RefContext {
    pub page: Option<PageId>,
    pub query: String,
    pub controls_open: bool,
    pub expanded: Vec<BlockId>,
    pub scroll: (usize, f32),
}

impl PageView {
    pub fn reference_context(&self) -> RefContext {
        let mut expanded: Vec<BlockId> = self.expanded_children.iter().cloned().collect();
        expanded.sort();
        let top = self.list.logical_scroll_top();
        RefContext {
            page: self.page(),
            query: format!("{:?}", self.query),
            controls_open: self.controls_open,
            expanded,
            scroll: (top.item_ix, f32::from(top.offset_in_item)),
        }
    }

    #[cfg(debug_assertions)]
    pub fn ref_children_queries(&self) -> usize {
        self.ref_children_queries.get()
    }

    #[cfg(debug_assertions)]
    pub fn ref_children_frame_queries(&self) -> usize {
        self.ref_children_frame_queries.get()
    }

    pub(super) fn show_reference_checked(&mut self, block: &BlockId, checked: bool) {
        let journal = self.mode.journal_mut().into_iter();
        let cached = journal.flat_map(|j| j.refs.values_mut());
        let hits = std::iter::once(&mut self.refs)
            .chain(cached)
            .flat_map(|r| r.groups.iter_mut())
            .flat_map(|g| g.hits.iter_mut())
            .filter(|h| &h.block == block);
        hits.for_each(|h| h.checked = checked);
        let children = self
            .ref_children_cache
            .values_mut()
            .flat_map(|c| c.shown.iter_mut());
        let shown = self.items.iter_mut().flat_map(|item| match item {
            Item::Hit { hit, children, .. } => {
                if &hit.block == block {
                    hit.checked = checked;
                }
                children.iter_mut()
            }
            _ => Default::default(),
        });
        children
            .chain(shown)
            .filter(|c| &c.block == block)
            .for_each(|c| c.checked = checked);
    }

    pub(super) fn refresh_unlinked(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        if !matches!(self.mode, Mode::Page { .. }) || !self.unlinked_open {
            return;
        }
        let version = self.app.read(cx).refs_version;
        if self.unlinked.as_ref().is_some_and(|(v, _)| *v == version) {
            return;
        }
        let found = self.app.update(cx, |app, _| {
            let r = app.store.unlinked_references_now(&page);
            app.report(r).unwrap_or_default()
        });
        self.unlinked = Some((version, found));
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }

    pub(super) fn filtering(&self) -> bool {
        self.query.text.is_some()
            || !self.query.also.is_empty()
            || self.query.since.is_some()
            || self.query.sort != RefSort::default()
    }

    pub(super) fn controls_shown(&self) -> bool {
        self.controls_open || self.filtering()
    }

    pub(super) fn push_refs(&mut self, items: &mut Vec<Item>, cx: &mut Context<Self>) {
        let Some(panel) = self.page() else {
            return;
        };
        let refs = std::mem::take(&mut self.refs);
        let pinned = self.keep_pinned(&panel, &refs);
        let title = if self.zoom().is_some() {
            "Referenced by"
        } else {
            "Linked references"
        };
        items.push(Item::RefsHeader {
            title: title.into(),
            count: pinned.shown(),
            date: None,
            collapsed: false,
            scheduled: self.header.kind == PageKind::Daily && self.zoom().is_none(),
        });
        if self.zoom().is_none() && self.controls_shown() {
            items.push(Item::RefsControls);
        }
        if pinned.groups.is_empty() {
            items.push(Item::NoRefs);
        } else {
            self.push_ref_groups(&panel, &pinned, None, items, cx);
        }
        items.push(Item::RefsEnd);
        drop(pinned);
        self.refs = refs;
    }

    pub(super) fn push_ref_groups(
        &mut self,
        panel: &PageId,
        refs: &LinkedRefs,
        day_title: Option<SharedString>,
        items: &mut Vec<Item>,
        cx: &mut Context<Self>,
    ) {
        let shown = |g: &utopia_store::RefGroup| {
            if self.expanded_groups.contains(&g.page.id) {
                usize::MAX
            } else {
                GROUP_PREVIEW
            }
        };
        let mut folded: Vec<BlockId> = Vec::new();
        let mut opened: Vec<BlockId> = Vec::new();
        for g in &refs.groups {
            for h in g.hits.iter().take(shown(g)) {
                if self.expanded_children.contains(&h.block) {
                    opened.push(h.block.clone());
                } else {
                    folded.push(h.block.clone());
                }
            }
        }
        let key = (self.app.read(cx).refs_version, self.ref_children_limit);
        if self.ref_children_cache_key != Some(key) {
            self.ref_children_cache.clear();
            self.ref_children_cache_key = Some(key);
        }
        let mut children = HashMap::new();
        let mut missing_folded = Vec::new();
        let mut missing_opened = Vec::new();
        for id in &folded {
            match self.ref_children_cache.get(&(id.clone(), false)) {
                Some(c) => {
                    children.insert(id.clone(), c.clone());
                }
                None => missing_folded.push(id.clone()),
            }
        }
        for id in &opened {
            match self.ref_children_cache.get(&(id.clone(), true)) {
                Some(c) => {
                    children.insert(id.clone(), c.clone());
                }
                None => missing_opened.push(id.clone()),
            }
        }
        let (folded_read, opened_read) = {
            let store = &self.app.read(cx).store;
            let folded_read = if missing_folded.is_empty() {
                HashMap::new()
            } else {
                #[cfg(debug_assertions)]
                {
                    self.ref_children_queries
                        .set(self.ref_children_queries.get() + 1);
                    if self.in_render {
                        self.ref_children_frame_queries
                            .set(self.ref_children_frame_queries.get() + 1);
                    }
                }
                store
                    .ref_children(&missing_folded, self.ref_children_limit)
                    .unwrap_or_default()
            };
            let opened_read = if missing_opened.is_empty() {
                HashMap::new()
            } else {
                #[cfg(debug_assertions)]
                {
                    self.ref_children_queries
                        .set(self.ref_children_queries.get() + 1);
                    if self.in_render {
                        self.ref_children_frame_queries
                            .set(self.ref_children_frame_queries.get() + 1);
                    }
                }
                store
                    .ref_children(&missing_opened, usize::MAX)
                    .unwrap_or_default()
            };
            (folded_read, opened_read)
        };
        for (id, c) in folded_read {
            self.ref_children_cache
                .insert((id.clone(), false), c.clone());
            children.insert(id, c);
        }
        for (id, c) in opened_read {
            self.ref_children_cache
                .insert((id.clone(), true), c.clone());
            children.insert(id, c);
        }
        let mut first_group = true;
        for g in &refs.groups {
            items.push(Item::GroupHeader {
                page: g.page.clone(),
                count: g.hits.len(),
                first: std::mem::take(&mut first_group),
            });
            let limit = shown(g);
            for h in g.hits.iter().take(limit) {
                let kids = children.get(&h.block).cloned().unwrap_or_default();
                let hidden = kids.total.saturating_sub(kids.shown.len());
                items.push(Item::Hit {
                    panel: panel.clone(),
                    hit: h.clone(),
                    children: kids.shown,
                    hidden,
                    day_title: day_title.clone(),
                });
            }
            if g.hits.len() > limit {
                items.push(Item::More {
                    page: g.page.id.clone(),
                    title: g.page.title.clone().into(),
                    hidden: g.hits.len() - limit,
                });
            }
        }
    }

    pub(super) fn set_expanded(&mut self, group: PageId, cx: &mut Context<Self>) {
        self.expanded_groups.insert(group);
        if let Some(page) = self.page() {
            let list: Vec<&str> = self.expanded_groups.iter().map(|p| p.as_str()).collect();
            let json = serde_json::to_string(&list).unwrap_or_default();
            let _ = self
                .app
                .read(cx)
                .store
                .local_set(&format!("refs_expanded:{page}"), &json);
        }
        self.rebuild(cx);
        cx.notify();
    }

    pub(super) fn promote(&mut self, m: &Mention, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        self.app.update(cx, |app, cx| {
            let r = app.store.promote_mention(&m.block, m.range.clone(), &page);
            app.report(r);
            app.changed(vec![m.page.clone(), page.clone()], true, cx);
        });
        self.unlinked = None;
        if self.unlinked_open {
            self.refresh_unlinked(cx);
        }
        self.cycle
            .invalidate(Invalidation::rows() | Invalidation::unlinked());
        cx.notify();
    }

    pub(super) fn promote_all(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        if self.unlinked.as_ref().is_none_or(|(_, m)| m.is_empty()) {
            return;
        }
        self.app.update(cx, |app, cx| {
            let linked = app.store.promote_all_mentions(&page);
            app.report(linked);
            app.changed(vec![page.clone()], true, cx);
        });
        self.unlinked = None;
        if self.unlinked_open {
            self.refresh_unlinked(cx);
        }
        self.cycle
            .invalidate(Invalidation::rows() | Invalidation::unlinked());
        cx.notify();
    }

    pub(super) fn render_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let th = theme(cx).clone();
        let sort_label = sort_label(self.query.sort);
        let mut chips = div()
            .debug_selector(|| "refs-chips".into())
            .flex()
            .flex_wrap()
            .gap_1()
            .items_center()
            .when(
                !self.query.also.is_empty() || !self.suggestions.is_empty(),
                |d| {
                    d.child(
                        div()
                            .debug_selector(|| "refs-chips-label".into())
                            .mr_1()
                            .text_size(px(crate::theme::CAPTION_SIZE))
                            .text_color(th.ink_3)
                            .child("Also mentions"),
                    )
                },
            );
        for (i, f) in self.query.also.iter().enumerate() {
            let id = f.clone();
            let title = self
                .filter_titles
                .get(f)
                .cloned()
                .unwrap_or_else(|| f.to_string());
            chips = chips.child(
                div()
                    .id(("filter", i))
                    .debug_selector(move || format!("filter-chip-{i}"))
                    .px_2()
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .bg(th.line_soft)
                    .text_color(th.link)
                    .cursor_pointer()
                    .child(format!("{title} ×"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.query.also.retain(|p| *p != id);
                        this.refs_key = None;
                        this.controls_open = true;
                        this.cycle
                            .invalidate(Invalidation::rows() | Invalidation::refs());
                        cx.notify();
                    })),
            );
        }
        for (i, (id, title, count)) in self.suggestions.iter().enumerate() {
            let id = id.clone();
            let t = title.clone();
            chips = chips.child(
                div()
                    .id(("suggest", i))
                    .debug_selector(move || format!("suggest-chip-{i}"))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .text_color(th.muted)
                    .border_1()
                    .border_color(th.line)
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover))
                    .child(title.clone())
                    .child(
                        div()
                            .debug_selector(move || format!("suggest-count-{i}-{count}"))
                            .text_size(px(crate::theme::CAPTION_SIZE))
                            .text_color(th.muted)
                            .child(count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.query.also.push(id.clone());
                        this.filter_titles.insert(id.clone(), t.clone());
                        this.refs_key = None;
                        this.controls_open = true;
                        this.cycle
                            .invalidate(Invalidation::rows() | Invalidation::refs());
                        cx.notify();
                    })),
            );
        }
        let (date_label, date_key) = match self.query.since {
            None => ("Any time".to_string(), "any-time"),
            Some(d) => {
                let today = self.app.read(cx).store.today();
                (
                    format!("Last {} days", (today - d).num_days() + 1),
                    match (today - d).num_days() + 1 {
                        7 => "last-7-days",
                        30 => "last-30-days",
                        _ => "custom",
                    },
                )
            }
        };
        let sort_key = match self.query.sort {
            RefSort::Title => "title",
            RefSort::Recency => "recent",
        };
        let date_open = self.controls_menu == Some(ControlMenu::Date);
        let sort_open = self.controls_menu == Some(ControlMenu::Sort);
        div()
            .debug_selector(|| "refs-controls".into())
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .pb_2()
            .child(
                div()
                    .debug_selector(|| "refs-control-row".into())
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "refs-filter".into())
                            .w(px(REF_FILTER_WIDTH))
                            .min_w(px(REF_FILTER_MIN_WIDTH))
                            .whitespace_nowrap()
                            .px_2()
                            .border_1()
                            .border_color(th.line)
                            .rounded(px(crate::theme::RADIUS_CONTROL))
                            .text_size(px(crate::theme::BODY_SIZE))
                            .child(self.filter.clone()),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(
                                quiet_menu("date-filter", date_label, &th)
                                    .debug_selector(move || format!("refs-date-menu-{date_key}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.controls_menu = if date_open {
                                            None
                                        } else {
                                            Some(ControlMenu::Date)
                                        };
                                        cx.notify();
                                    })),
                            )
                            .children(date_open.then(|| {
                                deferred(
                                    anchored()
                                        .anchor(Corner::TopLeft)
                                        .offset(point(px(0.), px(MENU_OFFSET)))
                                        .child(self.controls_menu_popup(ControlMenu::Date, cx)),
                                )
                                .with_priority(1)
                            })),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .child(
                                quiet_menu("sort", sort_label, &th)
                                    .debug_selector(move || format!("refs-sort-menu-{sort_key}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.controls_menu = if sort_open {
                                            None
                                        } else {
                                            Some(ControlMenu::Sort)
                                        };
                                        cx.notify();
                                    })),
                            )
                            .children(sort_open.then(|| {
                                deferred(
                                    anchored()
                                        .anchor(Corner::TopLeft)
                                        .offset(point(px(0.), px(MENU_OFFSET)))
                                        .child(self.controls_menu_popup(ControlMenu::Sort, cx)),
                                )
                                .with_priority(1)
                            })),
                    ),
            )
            .child(chips)
            .into_any_element()
    }

    pub(super) fn controls_menu_popup(
        &self,
        menu: ControlMenu,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let th = theme(cx).clone();
        let today = self.app.read(cx).store.today();
        let date_span = self.query.since.map(|d| (today - d).num_days() + 1);
        let items = match menu {
            ControlMenu::Date => vec![
                ControlChoice {
                    selector: "refs-date-option-any-time",
                    label: "Any time",
                    days: None,
                    sort: None,
                    selected: date_span.is_none(),
                },
                ControlChoice {
                    selector: "refs-date-option-last-7-days",
                    label: "Last 7 days",
                    days: Some(7),
                    sort: None,
                    selected: date_span == Some(7),
                },
                ControlChoice {
                    selector: "refs-date-option-last-30-days",
                    label: "Last 30 days",
                    days: Some(30),
                    sort: None,
                    selected: date_span == Some(30),
                },
            ],
            ControlMenu::Sort => vec![
                ControlChoice {
                    selector: "refs-sort-option-title",
                    label: sort_label(RefSort::Title),
                    days: None,
                    sort: Some(RefSort::Title),
                    selected: self.query.sort == RefSort::Title,
                },
                ControlChoice {
                    selector: "refs-sort-option-recent",
                    label: sort_label(RefSort::Recency),
                    days: None,
                    sort: Some(RefSort::Recency),
                    selected: self.query.sort == RefSort::Recency,
                },
            ],
        };
        let rows = items.into_iter().map(|choice| {
            let ControlChoice {
                selector,
                label,
                days,
                sort,
                selected,
            } = choice;
            div()
                .id(selector)
                .debug_selector(|| selector.into())
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .px_2()
                .py_1()
                .rounded(px(crate::theme::RADIUS_CONTROL))
                .text_size(px(crate::theme::CONTROL_SIZE))
                .text_color(th.ink)
                .cursor_pointer()
                .hover(|s| s.bg(th.hover))
                .child(label)
                .child(if selected {
                    div().text_color(th.link).child("✓")
                } else {
                    div()
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(days) = days {
                        this.query.since = this
                            .app
                            .read(cx)
                            .store
                            .today()
                            .checked_sub_days(chrono::Days::new(days - 1));
                    } else if let Some(sort) = sort {
                        this.query.sort = sort;
                    } else {
                        this.query.since = None;
                    }
                    this.controls_menu = None;
                    this.refs_key = None;
                    this.controls_open = true;
                    this.cycle
                        .invalidate(Invalidation::rows() | Invalidation::refs());
                    cx.notify();
                }))
        });
        div()
            .id("refs-menu-popup")
            .debug_selector(|| "refs-menu-popup".into())
            .occlude()
            .w(px(crate::theme::REFS_MENU_WIDTH))
            .p_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .bg(th.well)
            .border_1()
            .border_color(th.line)
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .children(rows)
    }
}

pub(super) fn sort_label(sort: RefSort) -> &'static str {
    match sort {
        RefSort::Title => "Days, then A–Z",
        RefSort::Recency => "Last edited",
    }
}

pub(super) fn scheduled_label(th: &crate::theme::Theme) -> impl IntoElement {
    ref_type_label("Scheduled for this day", th).debug_selector(|| "ref-type-label".into())
}
