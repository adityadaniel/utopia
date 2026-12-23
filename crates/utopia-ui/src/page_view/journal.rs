use std::collections::HashMap;

use chrono::NaiveDate;
use gpui::{div, prelude::*, px, AnyElement, Context, ListOffset, SharedString, Window};
use utopia_core::{PageId, PageKind};
use utopia_store::RefQuery;

use super::model::{
    start_note, weekday_label, DayHeading, Feed, FeedDay, Header, Invalidation, Item, Journal, Mode,
};
use super::rebuild::push_page_rows;
use super::{open_event, PageView};
use crate::theme::{
    label_mono, today_pill, CONTENT_PADDING_X, DAY_CAPTION_LINE, DAY_DIVIDER_BELOW, DAY_GAP,
    DAY_HEADER_GAP, EMPTY_DAY_GAP, EMPTY_DAY_HEIGHT, EMPTY_DAY_WEEKDAY_WIDTH, LABEL,
    ROW_HOVER_BLEED,
};

pub(super) const JOURNAL_BATCH: usize = 10;
pub(super) const STICKY_HEIGHT: f32 = EMPTY_DAY_HEIGHT + 1.;

impl PageView {
    pub fn open_journal(&mut self, today: PageId, cx: &mut Context<Self>) {
        let today_date = self.app.read(cx).store.today();
        let shown_through = today_date
            .checked_sub_days(chrono::Days::new((JOURNAL_BATCH - 1) as u64))
            .unwrap_or(today_date);
        self.set_mode(
            Mode::Journal {
                today,
                journal: Journal {
                    feed: Feed::Idle { shown_through },
                    pages: Vec::new(),
                    refs: HashMap::new(),
                    refs_version: 0,
                },
            },
            cx,
        );
    }

    pub fn is_journal(&self) -> bool {
        self.mode.is_journal()
    }

    pub fn journal_days(&self) -> Vec<PageId> {
        self.journal().map(|j| j.pages.clone()).unwrap_or_default()
    }

    pub fn journal_shown_through(&self) -> Option<NaiveDate> {
        self.journal().map(|j| j.feed.shown_through())
    }

    pub(super) fn sticky_heading(&self) -> Option<&DayHeading> {
        self.journal()?;
        let top = self.list.logical_scroll_top();
        let at = self
            .day_headings
            .partition_point(|h| h.ix <= top.item_ix)
            .checked_sub(1)?;
        let heading = &self.day_headings[at];
        if top.item_ix >= heading.end {
            return None;
        }
        let title_visible = heading.ix == top.item_ix
            && top.offset_in_item < px(self.day_title_bottom(heading.first) - self.sticky_height());
        (!title_visible).then_some(heading)
    }

    pub fn sticky_day(&self) -> Option<NaiveDate> {
        self.sticky_heading().map(|h| h.date)
    }

    pub fn scroll_to_adjacent_day(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.journal().is_none() {
            return;
        }
        let top = self.list.logical_scroll_top().item_ix;
        let stops: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| match item {
                Item::DayHeader { .. } => Some(ix),
                Item::EmptyDay { first: true, .. } => Some(ix),
                _ => None,
            })
            .collect();
        let current = stops.iter().rposition(|ix| *ix <= top);
        let target = if delta < 0 {
            match current {
                Some(i) => stops.get(i + 1).copied(),
                None => stops.first().copied(),
            }
        } else {
            current.and_then(|i| i.checked_sub(1)).map(|i| stops[i])
        };
        if let Some(ix) = target {
            self.list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: px(0.),
            });
            cx.notify();
            return;
        }
        if delta < 0
            && self
                .items
                .last()
                .is_some_and(|i| matches!(i, Item::JournalEnd))
        {
            self.list.scroll_to(ListOffset {
                item_ix: self.items.len() - 1,
                offset_in_item: px(0.),
            });
            cx.notify();
        }
    }

    pub fn scroll_to_today(&mut self, cx: &mut Context<Self>) {
        if self.journal().is_none() {
            return;
        }
        self.list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    pub fn empty_day_rows(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, Item::EmptyDay { .. }))
            .count()
    }

    pub fn open_day_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, Item::DayHeader { .. }))
            .count()
    }

    pub(super) fn rebuild_journal(
        &mut self,
        today: PageId,
        want_through: NaiveDate,
        cx: &mut Context<Self>,
    ) {
        let open_embeds = self.open_embeds.clone();
        let refs_version = self.app.read(cx).refs_version;
        let mut refs_cache = match self.mode.journal_mut() {
            Some(j) if j.refs_version == refs_version => Some(std::mem::take(&mut j.refs)),
            _ => None,
        }
        .unwrap_or_else(|| {
            self.refs_read_from_index(cx);
            HashMap::new()
        });
        let (header, days, today_date, shown_through, oldest) = self.app.update(cx, |app, _| {
            let collapsed = app.store.collapsed_set().clone();
            let fmt = app.store.date_format().clone();
            let today_date = app.store.today();
            let from = want_through.min(today_date);
            let mut pages = app.store.days_between(from, today_date).unwrap_or_default();
            let oldest = app.report(app.store.oldest_daily());
            pages.insert(today_date, today.clone());
            let mut header = Header {
                kind: PageKind::Daily,
                date: Some(today_date),
                ..Default::default()
            };
            let mut days = Vec::new();
            let mut date = today_date;
            loop {
                let mut day = FeedDay {
                    date,
                    page: None,
                    title: fmt.format(date),
                    rows: Vec::new(),
                };
                let st = pages
                    .get(&date)
                    .and_then(|p| Some((p.clone(), app.store.page_state(p).ok()?.clone())))
                    .filter(|(_, st)| st.meta.deleted_at.is_none());
                if let Some((page, st)) = st {
                    day.title = utopia_store::display_title(&st, &fmt);
                    push_page_rows(
                        app,
                        &st,
                        &page,
                        None,
                        &collapsed,
                        &open_embeds,
                        &[],
                        &mut day.rows,
                    );
                    if !refs_cache.contains_key(&page) {
                        let refs = app
                            .store
                            .linked_references(&page, &RefQuery::default())
                            .unwrap_or_default();
                        refs_cache.insert(page.clone(), refs);
                    }
                    day.page = Some(page);
                }
                if date == today_date {
                    header.title = day.title.clone();
                }
                days.push(day);
                match date.pred_opt() {
                    Some(d) if date > from => date = d,
                    _ => break,
                }
            }
            (header, days, today_date, from, oldest)
        });
        self.header = header;
        let mut items = Vec::new();
        let mut ids = Vec::new();
        let mut headings = Vec::new();
        let mut previous_empty = false;
        for (i, day) in days.into_iter().enumerate() {
            let refs = day
                .page
                .as_ref()
                .and_then(|p| Some(self.keep_pinned(p, refs_cache.get(p)?)))
                .filter(|r| !r.groups.is_empty());
            let open = !day.rows.is_empty() || refs.is_some();
            if open {
                previous_empty = false;
                let weekday: SharedString = weekday_label(day.date).into();
                let heading_ix = headings.len();
                headings.push(DayHeading {
                    ix: items.len(),
                    end: items.len(),
                    date: day.date,
                    title: day.title.clone().into(),
                    weekday: weekday.clone(),
                    today: day.date == today_date,
                    first: i == 0,
                });
                items.push(Item::DayHeader {
                    date: day.date,
                    page: day.page.clone(),
                    title: day.title.into(),
                    weekday,
                    today: day.date == today_date,
                    first: i == 0,
                });
                if !day.rows.iter().any(|i| matches!(i, Item::Row(_))) {
                    items.push(Item::DayEmpty { date: day.date });
                }
                items.extend(day.rows);
                if let Some(page) = day.page {
                    if let Some(refs) = refs {
                        let collapsed = self.collapsed_ref_days.contains(&day.date);
                        items.push(Item::RefsHeader {
                            title: "Linked references".into(),
                            count: refs.shown(),
                            date: Some(day.date),
                            collapsed,
                            scheduled: true,
                        });
                        if !collapsed {
                            let day_title = headings[heading_ix].title.clone();
                            self.push_ref_groups(&page, &refs, Some(day_title), &mut items, cx);
                            items.push(Item::RefsEnd);
                        }
                    }
                    ids.push(page);
                }
                headings[heading_ix].end = items.len();
            } else {
                items.push(Item::EmptyDay {
                    date: day.date,
                    weekday: weekday_label(day.date).into(),
                    title: day.title.into(),
                    first: !previous_empty,
                });
                previous_empty = true;
            }
        }
        let next_feed = match (self.journal(), oldest) {
            (Some(j), Some(oldest)) => j.feed.clone().settle(shown_through, oldest),
            (Some(_), None) | (None, _) => Feed::Idle { shown_through },
        };
        items.push(if next_feed.sentinel() {
            Item::JournalEnd
        } else {
            Item::JournalExhausted
        });
        self.day_headings = headings;
        if let Some(j) = self.mode.journal_mut() {
            j.pages = ids;
            j.refs = refs_cache;
            j.refs_version = refs_version;
            j.feed = next_feed;
        }
        self.replace_items(items, cx);
    }

    pub(super) fn load_older_days(&mut self, cx: &mut Context<Self>) {
        let Some(j) = self.mode.journal_mut() else {
            return;
        };
        let Some(next) = j.feed.request() else { return };
        j.feed = next;
        self.cycle.invalidate(Invalidation::rows());
        cx.notify();
    }

    pub(super) fn start_day(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.app.update(cx, |app, cx| {
            let r = app.store.draft_daily(date).and_then(|page| {
                let note = start_note(&mut app.store, &page)?;
                Ok((page, note))
            });
            let structural = match &r {
                Ok((_, note)) => note.wrote,
                Err(_) => true,
            };
            let t = app.report(r).map(|(page, note)| (page, note.block));
            app.changed(Vec::new(), structural, cx);
            t
        });
        self.rebuild(cx);
        if let Some((page, block)) = target {
            self.edit(page, block, Some(0), None, window, cx);
        }
    }

    pub(super) fn render_journal_item(
        &mut self,
        ix: usize,
        item: Item,
        th: &crate::theme::Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            Item::DayHeader {
                date,
                page,
                title,
                weekday,
                today,
                first,
            } => div()
                .debug_selector(move || if first { "today-title" } else { "day-title" }.into())
                .px(px(CONTENT_PADDING_X))
                .when(first, |d| d.pt(px(self.pad_top(false))))
                .when(!first, |d| {
                    d.mt(px(DAY_GAP))
                        .border_t_1()
                        .border_color(th.line_soft)
                        .pt(px(DAY_DIVIDER_BELOW))
                })
                .pb(px(DAY_HEADER_GAP))
                .child(
                    div()
                        .debug_selector(move || {
                            format!("day-caption-{}", utopia_core::date::iso(date))
                        })
                        .h(px(DAY_CAPTION_LINE))
                        .flex()
                        .items_center()
                        .gap_1()
                        .font_family(label_mono())
                        .text_size(px(LABEL.size))
                        .text_color(th.muted)
                        .child(
                            div()
                                .debug_selector(move || {
                                    format!("day-weekday-{}", utopia_core::date::iso(date))
                                })
                                .child(weekday),
                        )
                        .when(today, |d| {
                            d.child(
                                today_pill("Today", th)
                                    .id("today-pill")
                                    .debug_selector(|| "today-pill".into())
                                    .cursor_pointer()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.scroll_to_today(cx)),
                                    ),
                            )
                        }),
                )
                .child(
                    div()
                        .id(("day-title", ix))
                        .debug_selector(move || {
                            format!("day-date-{}", utopia_core::date::iso(date))
                        })
                        .text_size(px(self.day_title_role().size))
                        .line_height(px(self.day_title_role().line))
                        .font_weight(self.day_title_role().weight)
                        .cursor_pointer()
                        .hover(|s| s.text_color(th.link))
                        .child(title)
                        .on_click(cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                            this.editor.update(cx, |ed, cx| ed.end(cx));
                            let page = page.clone().or_else(|| {
                                this.app.update(cx, |app, _| {
                                    let r = app.store.draft_daily(date);
                                    app.report(r)
                                })
                            });
                            if let Some(page) = page {
                                cx.emit(open_event(page, None, None, &e.modifiers()));
                            }
                        })),
                )
                .into_any_element(),
            Item::EmptyDay {
                date,
                weekday,
                title,
                first,
            } => {
                let iso = utopia_core::date::iso(date);
                let write = date;
                let row_sel = format!("empty-day-{iso}");
                let title_sel = format!("empty-title-{iso}");
                let write_sel = format!("empty-write-{iso}");
                let weekday_sel = format!("empty-weekday-{iso}");
                let row = div()
                    .id(gpui::ElementId::Name(format!("empty-day-{iso}").into()))
                    .debug_selector(move || row_sel.clone())
                    .px(px(ROW_HOVER_BLEED))
                    .h(px(EMPTY_DAY_HEIGHT))
                    .rounded(px(crate::theme::RADIUS_CONTROL))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(th.hover))
                    .child(
                        div()
                            .debug_selector(move || weekday_sel.clone())
                            .w(px(EMPTY_DAY_WEEKDAY_WIDTH))
                            .font_family(label_mono())
                            .text_size(px(LABEL.size))
                            .text_color(th.muted)
                            .child(weekday),
                    )
                    .child(
                        crate::theme::EMPTY_DAY_TITLE
                            .apply(div())
                            .debug_selector(move || title_sel.clone())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(th.ink)
                            .child(title),
                    )
                    .child(
                        crate::theme::quiet_control_in_row(
                            gpui::ElementId::Name(format!("empty-write-{iso}").into()),
                            "Write",
                            th,
                        )
                        .debug_selector(move || write_sel.clone())
                        .ml_2()
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.start_day(write, window, cx);
                            },
                        )),
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.start_day(date, window, cx)),
                    );
                div()
                    .px(px(CONTENT_PADDING_X - ROW_HOVER_BLEED))
                    .when(first, |d| {
                        d.mt(px(DAY_GAP))
                            .border_t_1()
                            .border_color(th.line_soft)
                            .pt(px(DAY_DIVIDER_BELOW))
                    })
                    .when(!first, |d| d.pt(px(EMPTY_DAY_GAP)))
                    .child(row)
                    .into_any_element()
            }
            Item::DayEmpty { date } => div()
                .id(("day-empty", ix))
                .debug_selector(|| "day-empty".into())
                .px(px(CONTENT_PADDING_X))
                .py_1()
                .text_color(th.muted)
                .cursor_text()
                .child("Click to start writing")
                .on_click(cx.listener(move |this, _, window, cx| this.start_day(date, window, cx)))
                .into_any_element(),
            Item::JournalEnd => {
                let this = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = this.update(cx, |v, cx| v.load_older_days(cx));
                });
                div()
                    .debug_selector(|| "journal-end".into())
                    .px(px(CONTENT_PADDING_X))
                    .pt_8()
                    .pb(px(self.pad_bottom()))
                    .text_size(px(crate::theme::BODY_SIZE))
                    .text_color(th.muted)
                    .child("Loading older days…")
                    .into_any_element()
            }
            Item::JournalExhausted => div()
                .debug_selector(|| "feed-end".into())
                .px(px(CONTENT_PADDING_X))
                .pt_8()
                .pb(px(self.pad_bottom()))
                .text_size(px(crate::theme::BODY_SIZE))
                .text_color(th.muted)
                .child("No earlier notes.")
                .into_any_element(),
            _ => unreachable!("non-journal item passed to render_journal_item"),
        }
    }
}
