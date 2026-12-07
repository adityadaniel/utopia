use utopia_core::outline;
use utopia_core::property::{PropertyIcon, PROPERTY_CONFIG_PAGE};
use utopia_core::{BlockId, DateFormat, PageId};
use utopia_store::Store;

fn store() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path().join("g.utopia")).unwrap();
    (s, dir)
}

fn write(s: &mut Store, page: &PageId, text: &str) -> BlockId {
    let plan = outline::append_block(s.page_state(page).unwrap(), None);
    let id = s.execute_plan(page, plan, None).unwrap().unwrap().block;
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
    id
}

fn roots(s: &mut Store, page: &PageId) -> Vec<String> {
    let st = s.page_state(page).unwrap().clone();
    st.live_roots()
        .into_iter()
        .map(|id| st.block(&id).unwrap().text.clone())
        .collect()
}

fn doctor_ok(s: &mut Store) {
    let r = s.doctor().unwrap();
    assert!(r.is_ok(), "{:#?}", r.problems);
}

#[test]
fn pi_3_choosing_an_icon_writes_one_line_on_the_config_page() {
    let (mut s, _d) = store();
    assert!(s.property_config_page().unwrap().is_none());
    assert!(s.property_icon_choices().unwrap().is_empty());

    let page = s
        .set_property_icon("Author", Some(PropertyIcon::Star))
        .unwrap()
        .expect("the config page is made on the first choice");
    assert_eq!(
        s.find_page(PROPERTY_CONFIG_PAGE).unwrap(),
        Some(page.clone())
    );
    assert_eq!(roots(&mut s, &page), ["Author:: star"]);

    let choices = s.property_icon_choices().unwrap();
    let fmt = DateFormat::default();
    let author = choices.resolve("author", "John Steinbeck", &fmt);
    assert_eq!(author.icon, PropertyIcon::Star);
    assert_eq!(author.automatic, PropertyIcon::Person);
    assert!(author.chosen);

    s.set_property_icon("rating", Some(PropertyIcon::Flag))
        .unwrap();
    s.set_property_icon("author", Some(PropertyIcon::Book))
        .unwrap();
    assert_eq!(
        roots(&mut s, &page),
        ["Author:: book", "rating:: flag"],
        "a key already on the page is changed in place, a new one joins the leading lines"
    );
    doctor_ok(&mut s);
}

#[test]
fn pi_3_automatic_removes_the_line_and_one_undo_brings_it_back() {
    let (mut s, _d) = store();
    let page = s
        .set_property_icon("author", Some(PropertyIcon::Star))
        .unwrap()
        .unwrap();
    s.set_property_icon("rating", Some(PropertyIcon::Flag))
        .unwrap();

    s.set_property_icon("AUTHOR", None).unwrap();
    assert_eq!(roots(&mut s, &page), ["rating:: flag"]);
    assert_eq!(s.property_icon_choices().unwrap().chosen("author"), None);

    s.undo().unwrap();
    assert_eq!(roots(&mut s, &page), ["author:: star", "rating:: flag"]);
    s.undo().unwrap();
    assert_eq!(roots(&mut s, &page), ["author:: star"]);
    doctor_ok(&mut s);
}

#[test]
fn pi_3_automatic_without_a_config_page_writes_nothing() {
    let (mut s, _d) = store();
    assert_eq!(s.set_property_icon("author", None).unwrap(), None);
    assert!(s.property_config_page().unwrap().is_none());
    assert_eq!(
        s.set_property_icon("  ", Some(PropertyIcon::Star)).unwrap(),
        None
    );
    assert!(s.property_config_page().unwrap().is_none());
}

#[test]
fn pi_3_a_hand_written_config_page_is_read_and_duplicates_are_folded() {
    let (mut s, _d) = store();
    let page = s.create_page(PROPERTY_CONFIG_PAGE).unwrap();
    write(&mut s, &page, "author:: star");
    write(&mut s, &page, "mood:: rocket");
    write(&mut s, &page, "Icons for my book pages");
    write(&mut s, &page, "Author:: book");

    let choices = s.property_icon_choices().unwrap();
    assert_eq!(choices.chosen("author"), Some(PropertyIcon::Star));
    assert_eq!(
        choices.chosen("mood"),
        None,
        "an unknown name is not a choice"
    );

    s.set_property_icon("author", Some(PropertyIcon::Person))
        .unwrap();
    assert_eq!(
        roots(&mut s, &page),
        [
            "author:: person",
            "mood:: rocket",
            "Icons for my book pages"
        ],
        "two devices that both wrote the key end with one line"
    );

    s.set_property_icon("tags", Some(PropertyIcon::Tag))
        .unwrap();
    assert_eq!(
        roots(&mut s, &page),
        [
            "author:: person",
            "mood:: rocket",
            "tags:: tag",
            "Icons for my book pages"
        ]
    );
    doctor_ok(&mut s);
}

#[test]
fn pi_5_the_config_page_stays_out_of_lists_search_queries_and_the_graph() {
    use utopia_core::query::parse;
    use utopia_store::GraphOptions;
    let (mut s, _d) = store();
    let star = s.create_page("Star").unwrap();
    let novel = s.create_page("Novel").unwrap();
    write(&mut s, &novel, "author:: [[Star]]");
    let config = s
        .set_property_icon("author", Some(PropertyIcon::Star))
        .unwrap()
        .unwrap();
    write(&mut s, &config, "genre:: [[Star]] and star");
    let ids = |pages: Vec<utopia_store::PageRow>| -> Vec<PageId> {
        pages.into_iter().map(|p| p.id).collect()
    };

    assert!(!ids(s.recent_pages(50).unwrap()).contains(&config));
    assert!(!ids(s.visible_pages(true).unwrap()).contains(&config));
    assert!(
        ids(s.list_pages(true).unwrap()).contains(&config),
        "export and the API still list every page"
    );

    let titles = |s: &Store, q: &str| -> Vec<PageId> {
        s.search_titles(q, 20)
            .unwrap()
            .into_iter()
            .map(|h| h.page)
            .collect()
    };
    assert!(!titles(&s, "prop").contains(&config));
    assert!(!titles(&s, "config").contains(&config));
    assert!(
        titles(&s, "config/").contains(&config),
        "typing its namespace finds it"
    );

    let hits = s.search_blocks("star", 50).unwrap();
    assert!(hits.iter().all(|h| h.page != config));
    assert!(hits.iter().any(|h| h.page == novel));

    let q = s.run_query(&parse("{attr: author}").unwrap(), 50).unwrap();
    assert!(q.hits.iter().all(|h| h.page != config));
    assert!(q.hits.iter().any(|h| h.page == novel));

    let g = s.page_graph(&GraphOptions::default()).unwrap();
    let nodes: Vec<&PageId> = g.nodes.iter().map(|n| &n.page).collect();
    assert!(nodes.contains(&&star));
    assert!(!nodes.contains(&&config));

    let mentions = s.unlinked_references_now(&star).unwrap();
    assert!(mentions.iter().all(|m| m.page != config));
    doctor_ok(&mut s);
}
