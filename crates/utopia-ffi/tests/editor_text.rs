use std::sync::Arc;

use utopia_ffi::{
    editor_parts, EditorCompletion, EditorLine, EditorPart, EditorPartKind as Kind, EditorTarget,
    Graph,
};

fn phone() -> Arc<Graph> {
    let g = Graph::in_memory().unwrap();
    g.set_today(Some("2026-12-25".into())).unwrap();
    g
}

fn line(text: &str) -> EditorLine {
    EditorLine {
        id: utopia_core::BlockId::new().0,
        text: text.into(),
        depth: 0,
        kind: "bullet".into(),
        level: 0,
        checked: false,
        collapsed: false,
        deadline: None,
    }
}

fn write(g: &Graph, title: &str, lines: Vec<EditorLine>) -> String {
    g.editor_apply(
        EditorTarget::Title {
            title: title.into(),
        },
        Vec::new(),
        lines,
        false,
        None,
    )
    .unwrap()
}

fn complete(g: &Graph, text: &str) -> Option<EditorCompletion> {
    let caret = text.encode_utf16().count() as u32;
    g.editor_complete(text.into(), caret, 6).unwrap()
}

fn inserts(g: &Graph, text: &str) -> Vec<String> {
    let found = complete(g, text).unwrap();
    found.choices.into_iter().map(|c| c.insert).collect()
}

fn part(text: &str) -> EditorPart {
    let mut parts = editor_parts(text.into());
    assert_eq!(parts.len(), 1, "{parts:?}");
    parts.remove(0)
}

#[test]
fn c1_a_markdown_link_shows_its_name_and_opens_its_address() {
    let link = part("[Example Domain](https://example.com)");
    assert_eq!(link.kind, Kind::Link);
    assert_eq!(link.text, "Example Domain");
    assert_eq!(link.target.as_deref(), Some("https://example.com"));
    assert_eq!(part("https://example.com").text, "https://example.com");
    let file = part(&format!("[notes](blob:{})", "a".repeat(64)));
    assert_eq!((file.text.as_str(), file.target), ("notes", None));
}

#[test]
fn c1_marks_are_styles_and_not_characters() {
    let parts = editor_parts("a **b _c_** ~~d~~ ^^e^^ `f`".into());
    let shown: String = parts.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(shown, "a b c d e f");
    let c = parts.iter().find(|p| p.text == "c").unwrap();
    assert!(c.bold && c.italic && !c.strike);
    assert!(parts.iter().any(|p| p.text == "d" && p.strike));
    assert!(parts.iter().any(|p| p.text == "e" && p.highlight));
    assert_eq!(parts.last().unwrap().kind, Kind::Code);
}

#[test]
fn c1_a_link_range_is_in_utf16_units() {
    let parts = editor_parts("🌱 [[Utopia]] #idea".into());
    let page = parts.iter().find(|p| p.kind == Kind::Page).unwrap();
    assert_eq!((page.start, page.end), (Some(3), Some(13)));
    assert_eq!(page.target.as_deref(), Some("Utopia"));
    let tag = parts.last().unwrap();
    assert_eq!(
        (tag.text.as_str(), tag.target.as_deref()),
        ("#idea", Some("idea"))
    );
}

#[test]
fn c1_a_block_reference_shows_the_text_of_its_block() {
    let g = phone();
    let source = line("Ship the **relay**");
    let id = source.id.clone();
    write(&g, "Source", vec![source]);
    let page = write(&g, "Reader", vec![line(&format!("see (({id}))"))]);
    let pages = g.editor_pages().unwrap();
    let quotes = &pages.iter().find(|p| p.id == page).unwrap().quotes;
    assert_eq!(quotes.len(), 1);
    assert_eq!(
        (&quotes[0].block, quotes[0].text.as_str()),
        (&id, "Ship the relay")
    );
    assert_eq!(editor_parts(format!("(({id}))"))[0].target, Some(id));
}

#[test]
fn fr_2_17_brackets_offer_pages_then_a_new_page() {
    let g = phone();
    write(&g, "Utopia", vec![line("x")]);
    write(&g, "Utopia ideas", vec![line("x")]);
    assert_eq!(
        inserts(&g, "🌱 see [[uto"),
        ["[[Utopia]]", "[[Utopia ideas]]", "[[uto]]"]
    );
    assert_eq!(complete(&g, "🌱 see [[uto").unwrap().start, 7);
    assert_eq!(inserts(&g, "[[utopia"), ["[[Utopia]]", "[[Utopia ideas]]"]);
    assert_eq!(inserts(&g, "#[[Fresh page"), ["#[[Fresh page]]"]);
    assert_eq!(inserts(&g, "#uto"), ["#Utopia", "#[[Utopia ideas]]"]);
    assert!(inserts(&g, "[[").contains(&"[[Utopia]]".to_string()));
}

#[test]
fn fr_2_17_text_that_is_not_an_open_link_offers_nothing() {
    let g = phone();
    for text in ["plain", "[[Done]] and more", "array[[ 0", "C#"] {
        assert_eq!(complete(&g, text), None, "{text}");
    }
    let closed = g
        .editor_complete("[[Uto]] x".into(), 5, 6)
        .unwrap()
        .unwrap();
    assert_eq!((closed.query.as_str(), closed.closes), ("Uto", 2));
}

#[test]
fn ac_4_12_a_day_in_words_offers_that_day_first() {
    let g = phone();
    let found = complete(&g, "start [[tomorrow").unwrap();
    assert_eq!(found.choices[0].day.as_deref(), Some("2026-12-26"));
    assert_eq!(found.choices[0].insert, "[[December 26th, 2026]]");
}
