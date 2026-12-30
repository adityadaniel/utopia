use std::collections::{BTreeMap, HashMap, HashSet};

mod block_selection;
mod editing;
mod header;
mod journal;
mod model;
mod navigation;
mod properties;
mod rebuild;
mod ref_edit;
mod reference_items;
mod references;
mod vault;
pub use references::RefContext;
mod row;

use chrono::NaiveDate;
use gpui::{
    div, list, prelude::*, px, AnyElement, Context, Entity, EventEmitter, FocusHandle, Focusable,
    ListAlignment, ListState, SharedString, Subscription, Window,
};
use utopia_core::title::normalize_title;
use utopia_core::{BlockId, BlockKind, PageId, PageKind};
use utopia_store::{LinkedRefs, Mention, RefChildren, RefQuery};

use crate::app_state::{AppState, Changed, IndexUpdated, PageReplaced};
use crate::editor::BlockEditor;
use crate::line_input::{LineInput, LineInputEvent};
use crate::pane_stack::Click;
use crate::rich::LinkTarget;
use crate::theme::{
    label_mono, theme, today_pill, BLOCK_TEXT_LEFT, BULLET_SLOT, CARET_SLOT, COMPACT_INDENT,
    CONTENT_MAX_WIDTH, CONTENT_PADDING_BOTTOM, CONTENT_PADDING_TOP, CONTENT_PADDING_TOP_PAGE,
    CONTENT_PADDING_X, DAY_CAPTION_LINE, DAY_DIVIDER_BELOW, DAY_GAP, DAY_TITLE,
    EMPTY_DAY_WEEKDAY_WIDTH, LABEL, MAX_VISUAL_DEPTH,
};
use block_selection::BlockSelection;
use journal::STICKY_HEIGHT;
use model::{
    ControlMenu, DayHeading, Header, Interest, Invalidation, Item, Journal, Mode, RebuildCycle,
};

pub(crate) use utopia_core::markdown::code_language;

#[derive(Debug, Clone)]
pub enum PageViewEvent {
    Open {
        page: PageId,
        zoom: Option<BlockId>,
        focus: Option<BlockId>,
        sidebar: bool,
        click: Click,
        replace: bool,
    },
    Close,
    Navigated,
    BlockMenu {
        page: PageId,
        block: BlockId,
        position: gpui::Point<gpui::Pixels>,
    },
    RequestExtract {
        page: PageId,
        block: BlockId,
    },
    OpenGraph {
        page: PageId,
    },
    TogglePin {
        page: PageId,
    },
    OpenPdf {
        hash: String,
        name: String,
        page: Option<usize>,
        host: Option<BlockId>,
    },
}

#[derive(Debug, Clone)]
pub struct RowItem {
    pub page: PageId,
    pub block: BlockId,
    pub text: String,
    pub depth: usize,
    pub has_children: bool,
    pub collapsed: bool,
    pub embed: u8,
    pub kind: BlockKind,
    pub checked: bool,
    pub number: usize,
}

pub struct PageView {
    app: Entity<AppState>,
    editor: Entity<BlockEditor>,
    mode: Mode,
    pub compact: bool,
    close: bool,
    in_pane: bool,
    next_link: Option<NextLink>,
    active: bool,
    items: Vec<Item>,
    list: ListState,
    header: Header,
    refs: LinkedRefs,
    refs_key: Option<(PageId, Option<BlockId>, u64)>,
    query: RefQuery,
    suggestions: Vec<(PageId, String, usize)>,
    filter_titles: BTreeMap<PageId, String>,
    expanded_groups: HashSet<PageId>,
    expanded_children: HashSet<BlockId>,
    ref_children_limit: usize,
    #[cfg(debug_assertions)]
    ref_children_queries: std::cell::Cell<usize>,
    #[cfg(debug_assertions)]
    ref_children_frame_queries: std::cell::Cell<usize>,
    in_render: bool,
    ref_children_cache: HashMap<(BlockId, bool), RefChildren>,
    ref_children_cache_key: Option<(u64, usize)>,
    controls_menu: Option<ControlMenu>,
    controls_open: bool,
    open_embeds: HashSet<(BlockId, String)>,
    rename: Option<Entity<LineInput>>,
    filter: Entity<LineInput>,
    show_calendar: bool,
    unlinked_open: bool,
    unlinked: Option<(u64, Vec<Mention>)>,
    alias_input: Option<Entity<LineInput>>,
    calendar_month: NaiveDate,
    day_headings: Vec<DayHeading>,
    self_titles: Vec<String>,
    property_edit: Option<BlockId>,
    property_icon_menu: Option<BlockId>,
    pending_property: Option<BlockId>,
    page_menu: bool,
    collapsed_ref_days: HashSet<NaiveDate>,
    hovered_row: Option<BlockId>,
    block_selection: Option<BlockSelection>,
    selected_rows: HashSet<BlockId>,
    selection_focus: FocusHandle,
    press: Option<BlockId>,
    ref_edit: Option<ref_edit::RefEdit>,
    vanished_ref_edit: Option<ref_edit::RefEdit>,
    changed_beyond_ref_edit: bool,
    refs_behind: bool,
    interest: Interest,
    focused_rows: usize,
    cycle: RebuildCycle,
    #[cfg(debug_assertions)]
    rebuilds: usize,
    #[cfg(debug_assertions)]
    frame_rebuilds: usize,
    #[cfg(debug_assertions)]
    refs_queries: usize,
    _subs: Vec<Subscription>,
}

impl EventEmitter<PageViewEvent> for PageView {}

#[derive(Debug, Clone, PartialEq)]
pub struct NextLink {
    pub keys: Vec<String>,
    pub date: Option<NaiveDate>,
    pub block: Option<BlockId>,
    pub date_format: utopia_core::date::DateFormat,
}

impl NextLink {
    pub fn matches(&self, target: &LinkTarget) -> bool {
        match target {
            LinkTarget::Page(title) => {
                self.keys.contains(&normalize_title(title))
                    || self.date.is_some_and(|d| {
                        utopia_core::date::parse_unambiguous_date(title, &self.date_format)
                            == Some(d)
                    })
            }
            LinkTarget::Block(uid) => self.block.as_ref().is_some_and(|b| &b.0 == uid),
            LinkTarget::Url(_) => false,
        }
    }
}

pub fn click_of(m: &gpui::Modifiers) -> Click {
    if m.secondary() {
        Click::Secondary
    } else {
        Click::Plain
    }
}

pub fn open_event(
    page: PageId,
    zoom: Option<BlockId>,
    focus: Option<BlockId>,
    m: &gpui::Modifiers,
) -> PageViewEvent {
    let click = click_of(m);
    PageViewEvent::Open {
        page,
        zoom,
        focus,
        sidebar: m.shift && click == Click::Plain,
        click,
        replace: false,
    }
}

impl crate::reference::RefRowHost for PageView {
    const EDITS_IN_PLACE: bool = true;

    fn edit_reference(
        &mut self,
        spot: crate::reference::RefSpot,
        caret: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_reference_at(spot, Some(caret), window, cx);
    }

    fn open_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        sidebar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor.update(cx, |e, cx| e.end(cx));
        self.emit_open(page, None, Some(block), sidebar, window, cx);
    }

    fn follow_reference(
        &mut self,
        target: LinkTarget,
        sidebar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow(target, None, sidebar, window, cx);
    }

    fn open_reference_page(
        &mut self,
        page: PageId,
        block: Option<BlockId>,
        sidebar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor.update(cx, |e, cx| e.end(cx));
        self.emit_open(page, None, block, sidebar, window, cx);
    }

    fn expand_reference_children(
        &mut self,
        block: &BlockId,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.expanded_children.insert(block.clone()) {
            self.rebuild(cx);
            cx.notify();
        }
    }

    fn tick_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        checked: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_reference_checked(&block, checked);
        self.app.update(cx, |app, cx| {
            app.set_block_kind(&page, &block, BlockKind::Todo, checked, cx)
        });
        cx.notify();
    }
}

impl PageView {
    pub fn new(
        app: Entity<AppState>,
        editor: Entity<BlockEditor>,
        compact: bool,
        close: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| LineInput::new("Filter references…", cx));
        let selection_focus = cx.focus_handle();
        let subs = vec![
            cx.on_focus_out(&selection_focus, window, |this, _, _, cx| {
                this.clear_block_selection(cx)
            }),
            cx.subscribe(&app, |this, _, e: &Changed, cx| {
                let own = this.note_change(e);
                let shown = this.page().is_some_and(|p| e.pages.contains(&p))
                    || this
                        .journal()
                        .is_some_and(|j| j.pages.iter().any(|d| e.pages.contains(d)));
                let icon_choices_changed = this
                    .header
                    .icon_config_page
                    .as_ref()
                    .is_some_and(|c| e.pages.contains(c));
                let relevant = (e.structural && !own)
                    || e.pages.is_empty()
                    || shown
                    || icon_choices_changed
                    || this.interest == Interest::AllPages;
                if relevant && this.cycle.store_changed(e.version, Invalidation::rows()) {
                    if !this.active {
                        return;
                    }
                    if this.interest == Interest::AllPages || icon_choices_changed {
                        this.rebuild(cx);
                    }
                    cx.notify();
                }
            }),
            cx.subscribe(&app, |this, _, e: &PageReplaced, cx| {
                if this.page().as_ref() == Some(&e.from) {
                    this.mode.retarget(&e.from, &e.to);
                    cx.emit(PageViewEvent::Navigated);
                    this.refs_key = None;
                    this.open_embeds.clear();
                    this.interest = Interest::ThisPage;
                    this.cycle.invalidate(Invalidation::rows());
                    cx.notify();
                }
            }),
            cx.subscribe(&app, |this, _, _: &IndexUpdated, cx| {
                if this.active && this.only_the_edited_reference_changed() {
                    this.follow_edited_reference(cx);
                    return;
                }
                this.cycle
                    .invalidate(Invalidation::refs() | Invalidation::unlinked());
                if !this.active {
                    return;
                }
                if this.unlinked_open {
                    this.refresh_unlinked(cx);
                }
                this.rebuild(cx);
                cx.notify();
            }),
            cx.observe_global::<crate::appearance::Appearance>(|this, cx| {
                this.sync_preferences(cx);
                if this.active && this.cycle.dirty() {
                    this.rebuild(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&editor, window, Self::on_editor_event),
            cx.subscribe(&filter, |this, _, e: &LineInputEvent, cx| {
                if let LineInputEvent::Changed(t) = e {
                    this.query.text = (!t.trim().is_empty()).then(|| t.clone());
                    this.controls_open |= this.query.text.is_some();
                    this.refs_key = None;
                    this.cycle
                        .invalidate(Invalidation::rows() | Invalidation::refs());
                    cx.notify();
                }
            }),
        ];
        let today = app.read(cx).store.today();
        let list = ListState::new(0, ListAlignment::Top, px(400.));
        Self {
            app,
            editor,
            mode: Mode::Empty,
            compact,
            close,
            in_pane: false,
            next_link: None,
            active: true,
            items: Vec::new(),
            list,
            header: Header::default(),
            refs: LinkedRefs::default(),
            refs_key: None,
            query: RefQuery::default(),
            suggestions: Vec::new(),
            filter_titles: BTreeMap::new(),
            expanded_groups: HashSet::new(),
            expanded_children: HashSet::new(),
            ref_children_limit: crate::appearance::ref_children(cx),
            #[cfg(debug_assertions)]
            ref_children_queries: std::cell::Cell::new(0),
            #[cfg(debug_assertions)]
            ref_children_frame_queries: std::cell::Cell::new(0),
            in_render: false,
            ref_children_cache: HashMap::new(),
            ref_children_cache_key: None,
            controls_menu: None,
            controls_open: false,
            open_embeds: HashSet::new(),
            rename: None,
            filter,
            show_calendar: false,
            unlinked_open: false,
            unlinked: None,
            alias_input: None,
            calendar_month: today,
            day_headings: Vec::new(),
            self_titles: Vec::new(),
            property_edit: None,
            property_icon_menu: None,
            pending_property: None,
            page_menu: false,
            collapsed_ref_days: HashSet::new(),
            hovered_row: None,
            block_selection: None,
            selected_rows: HashSet::new(),
            selection_focus,
            press: None,
            ref_edit: None,
            vanished_ref_edit: None,
            changed_beyond_ref_edit: true,
            refs_behind: false,
            interest: Interest::ThisPage,
            focused_rows: 0,
            cycle: RebuildCycle::new(),
            #[cfg(debug_assertions)]
            rebuilds: 0,
            #[cfg(debug_assertions)]
            frame_rebuilds: 0,
            #[cfg(debug_assertions)]
            refs_queries: 0,
            _subs: subs,
        }
    }

    pub fn set_in_pane(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.in_pane != on {
            self.in_pane = on;
            cx.notify();
        }
    }

    pub fn in_pane(&self) -> bool {
        self.in_pane
    }

    pub fn holds_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.rename
            .iter()
            .chain(self.alias_input.iter())
            .chain(std::iter::once(&self.filter))
            .any(|i| i.read(cx).focus_handle(cx).is_focused(window))
    }

    pub fn set_active(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.active == on {
            return;
        }
        self.active = on;
        if on {
            self.sync_preferences(cx);
            if self.unlinked_open {
                self.refresh_unlinked(cx);
            }
            if self.cycle.dirty() {
                self.rebuild(cx);
            }
            cx.notify();
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_next_link(&mut self, next: Option<NextLink>, cx: &mut Context<Self>) {
        if self.next_link != next {
            self.next_link = next;
            cx.notify();
        }
    }

    pub fn next_link(&self) -> Option<&NextLink> {
        self.next_link.as_ref()
    }

    fn page_title_role(&self) -> crate::theme::TypeRole {
        if self.in_pane {
            crate::theme::PANE_PAGE_TITLE
        } else {
            crate::theme::PAGE_TITLE
        }
    }

    fn day_title_role(&self) -> crate::theme::TypeRole {
        if self.in_pane {
            crate::theme::PANE_DAY_TITLE
        } else {
            DAY_TITLE
        }
    }

    fn sticky_height(&self) -> f32 {
        STICKY_HEIGHT
    }

    fn day_title_bottom(&self, first: bool) -> f32 {
        let above = if first {
            self.pad_top(false)
        } else {
            DAY_GAP + 1. + DAY_DIVIDER_BELOW
        };
        above + DAY_CAPTION_LINE + self.day_title_role().line
    }

    fn refs_pad(&self) -> f32 {
        if self.compact {
            crate::theme::SPACING[3]
        } else {
            CONTENT_PADDING_X
        }
    }

    fn pad_top(&self, page: bool) -> f32 {
        match (self.in_pane, page) {
            (true, _) => 0.,
            (false, true) => CONTENT_PADDING_TOP_PAGE,
            (false, false) => CONTENT_PADDING_TOP,
        }
    }

    fn pad_bottom(&self) -> f32 {
        if self.in_pane {
            crate::theme::PANE_PADDING_BOTTOM
        } else {
            CONTENT_PADDING_BOTTOM
        }
    }

    fn emit_open(
        &mut self,
        page: PageId,
        zoom: Option<BlockId>,
        focus: Option<BlockId>,
        shift: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mut m = window.modifiers();
        m.shift = shift;
        cx.emit(open_event(page, zoom, focus, &m));
    }

    #[cfg(debug_assertions)]
    pub fn rebuilds(&self) -> usize {
        self.rebuilds
    }

    #[cfg(debug_assertions)]
    pub fn frame_rebuilds(&self) -> usize {
        self.frame_rebuilds
    }

    #[cfg(debug_assertions)]
    pub fn refs_queries(&self) -> usize {
        self.refs_queries
    }

    #[cfg(debug_assertions)]
    pub fn focused_rows(&self) -> usize {
        self.focused_rows
    }

    #[cfg(debug_assertions)]
    pub fn interested_in_all_pages(&self) -> bool {
        self.interest == Interest::AllPages
    }

    fn interest_after_build(&self) -> Interest {
        let query = self
            .items
            .iter()
            .any(|i| matches!(i, Item::QueryHeader { .. }));
        if query || !self.open_embeds.is_empty() {
            Interest::AllPages
        } else {
            Interest::ThisPage
        }
    }

    pub fn page(&self) -> Option<PageId> {
        self.mode.page().cloned()
    }

    pub fn zoom(&self) -> Option<BlockId> {
        self.mode.zoom().cloned()
    }

    fn journal(&self) -> Option<&Journal> {
        self.mode.journal()
    }

    #[cfg(debug_assertions)]
    pub fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    #[cfg(debug_assertions)]
    pub fn calendar_is_open(&self) -> bool {
        self.show_calendar
    }

    pub fn open(&mut self, page: PageId, zoom: Option<BlockId>, cx: &mut Context<Self>) {
        self.set_mode(
            match zoom {
                Some(root) => Mode::Zoomed { page, root },
                None => Mode::Page { page },
            },
            cx,
        );
    }

    fn set_mode(&mut self, next: Mode, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| e.end(cx));
        self.finish_property_edit(cx);
        self.clear_block_selection(cx);
        let prev = std::mem::replace(&mut self.mode, next);
        let page_changed = prev.page() != self.mode.page() || self.mode.is_journal();
        let zoom_changed = prev.zoom() != self.mode.zoom();
        if page_changed {
            self.reset_page_ui(cx);
        }
        if page_changed || zoom_changed {
            self.rename = None;
            self.show_calendar = false;
        }
        self.page_menu = false;
        self.controls_menu = None;
        self.property_icon_menu = None;
        self.refs_key = None;
        self.cycle
            .invalidate(Invalidation::rows() | Invalidation::refs() | Invalidation::unlinked());
        self.rebuild(cx);
        self.list.reset(self.items.len());
        cx.emit(PageViewEvent::Navigated);
        cx.notify();
    }

    fn reset_page_ui(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.page() else {
            return;
        };
        self.query = RefQuery::default();
        self.controls_open = false;
        self.filter_titles.clear();
        self.unlinked = None;
        self.unlinked_open = false;
        self.property_edit = None;
        self.pending_property = None;
        self.alias_input = None;
        self.filter.update(cx, |f, cx| f.set_text("", cx));
        let saved = self
            .app
            .read(cx)
            .store
            .local_get(&format!("refs_expanded:{page}"))
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default();
        self.expanded_groups = saved.into_iter().map(PageId).collect();
        self.expanded_children.clear();
        self.open_embeds.clear();
        self.interest = Interest::ThisPage;
    }

    pub(crate) fn page_title(&self) -> SharedString {
        self.header.title.clone().into()
    }

    pub(crate) fn page_kind(&self) -> PageKind {
        self.header.kind
    }

    pub(crate) fn has_aliases(&self) -> bool {
        !self.header.aliases.is_empty()
    }

    pub(crate) fn is_draft(&self) -> bool {
        self.header.draft
    }

    pub(crate) fn request_open_graph(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.page() {
            self.editor.update(cx, |e, cx| e.end(cx));
            cx.emit(PageViewEvent::OpenGraph { page });
        }
    }

    fn indent_step(&self, cx: &gpui::App) -> f32 {
        if self.compact {
            COMPACT_INDENT
        } else {
            crate::appearance::indent(cx).step()
        }
    }

    fn text_left(&self, depth: usize, cx: &gpui::App) -> f32 {
        let base = if self.compact {
            CARET_SLOT + BULLET_SLOT
        } else {
            BLOCK_TEXT_LEFT
        };
        base + depth.min(MAX_VISUAL_DEPTH) as f32 * self.indent_step(cx)
    }

    fn render_item(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let was = self.in_render;
        self.in_render = true;
        let item = self.render_item_inner(ix, window, cx);
        self.in_render = was;
        item
    }

    fn render_item_inner(
        &mut self,
        ix: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = theme(cx).clone();
        let Some(item) = self.items.get(ix).cloned() else {
            return div().into_any_element();
        };
        match item {
            Item::Header => self.render_header(cx),
            Item::Row(r) => self.render_row(ix, &r, cx),
            Item::Notice { .. }
            | Item::QueryHeader { .. }
            | Item::QueryHit { .. }
            | Item::Attachment { .. }
            | Item::Empty => self.render_body_item(ix, item, &th, cx),
            Item::DayHeader { .. }
            | Item::EmptyDay { .. }
            | Item::DayEmpty { .. }
            | Item::JournalEnd
            | Item::JournalExhausted => self.render_journal_item(ix, item, &th, cx),
            Item::RefsHeader { .. }
            | Item::UnlinkedEnd
            | Item::RefsEnd
            | Item::RefsControls
            | Item::GroupHeader { .. }
            | Item::Hit { .. }
            | Item::More { .. }
            | Item::NoRefs
            | Item::UnlinkedHeader { .. }
            | Item::Mention(_)
            | Item::NoMentions => self.render_ref_item(ix, item, &th, cx),
        }
    }
}

impl Render for PageView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.in_render = true;
        self.rebuild_if_dirty(cx);
        self.in_render = false;
        let th = theme(cx).clone();
        let view = cx.entity();
        let sticky = self.sticky_heading().cloned();
        div()
            .size_full()
            .relative()
            .on_scroll_wheel(cx.listener(|_, _: &gpui::ScrollWheelEvent, _, cx| cx.notify()))
            .child(self.render_selection_keys(cx))
            .child(
                list(self.list.clone(), move |ix, window, cx| {
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div().w_full().max_w(px(CONTENT_MAX_WIDTH)).child(
                                view.update(cx, |this, cx| this.render_item(ix, window, cx)),
                            ),
                        )
                        .into_any_element()
                })
                .size_full(),
            )
            .when_some(sticky, |d, h| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .debug_selector(|| "sticky-day".into())
                                .w_full()
                                .max_w(px(CONTENT_MAX_WIDTH))
                                .h(px(STICKY_HEIGHT))
                                .px(px(CONTENT_PADDING_X))
                                .flex()
                                .items_center()
                                .bg(th.paper)
                                .rounded_t(px(crate::theme::RADIUS_CARD))
                                .border_b_1()
                                .border_color(th.line)
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(EMPTY_DAY_WEEKDAY_WIDTH))
                                        .font_family(label_mono())
                                        .text_size(px(LABEL.size))
                                        .text_color(th.muted)
                                        .child(h.weekday.clone()),
                                )
                                .child(
                                    crate::theme::EMPTY_DAY_TITLE
                                        .apply(div())
                                        .debug_selector(|| "sticky-day-title".into())
                                        .min_w_0()
                                        .truncate()
                                        .text_color(th.ink)
                                        .child(h.title.clone()),
                                )
                                .when(h.today, |d| {
                                    d.child(
                                        today_pill("Today", &th)
                                            .id("sticky-today-pill")
                                            .debug_selector(|| "sticky-today-pill".into())
                                            .ml_2()
                                            .flex_none()
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.scroll_to_today(cx)
                                            })),
                                    )
                                }),
                        ),
                )
            })
    }
}
