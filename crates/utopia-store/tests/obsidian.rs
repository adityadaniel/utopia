use std::collections::BTreeSet;
use std::path::Path;

use chrono::NaiveDate;
use utopia_core::outline;
use utopia_core::{BlockId, BlockKind, PageId};
use utopia_store::Store;

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

fn store() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path().join("g.utopia")).unwrap();
    s.set_today(Some(day(30)));
    (s, dir)
}

fn write_under(s: &mut Store, page: &PageId, parent: Option<&BlockId>, text: &str) -> BlockId {
    let plan = outline::append_block(s.page_state(page).unwrap(), parent);
    let id = s.execute_plan(page, plan, None).unwrap().unwrap().block;
    s.set_block_text(page, &id, text, None, None).unwrap();
    s.commit_block(page, &id).unwrap();
    id
}

fn write(s: &mut Store, page: &PageId, text: &str) -> BlockId {
    write_under(s, page, None, text)
}

fn export(s: &mut Store, dir: &tempfile::TempDir) -> std::path::PathBuf {
    let out = dir.path().join("vault");
    let snapshot = s.export_snapshot().unwrap();
    utopia_store::write_export(&snapshot, &out).unwrap();
    out
}

fn read(out: &Path, file: &str) -> String {
    std::fs::read_to_string(out.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn without_code(md: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in md.lines() {
        let body = line.trim_start().trim_start_matches("- ").trim_start();
        if body.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut code = false;
        for c in line.chars() {
            if c == '`' {
                code = !code;
            } else if !code {
                out.push(c);
            }
        }
        out.push('\n');
    }
    out
}

fn wikilinks(md: &str) -> Vec<String> {
    let text = without_code(md);
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("[[") {
        let escaped = rest[..at].ends_with('\\');
        let after = &rest[at + 2..];
        let Some(end) = after.find("]]") else { break };
        if !escaped {
            out.push(after[..end].to_string());
        }
        rest = &after[end + 2..];
    }
    out
}

fn dangling(out: &Path) -> BTreeSet<String> {
    let pages: Vec<String> = std::fs::read_dir(out)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".md"))
        .collect();
    let mut missing = BTreeSet::new();
    for page in &pages {
        for link in wikilinks(&read(out, page)) {
            let target = link.split('|').next().unwrap();
            let (path, frag) = target.split_once('#').unwrap_or((target, ""));
            let file = if path.contains('/') {
                out.join(path).is_file().then(|| path.to_string())
            } else {
                let want = format!("{path}.md").to_lowercase();
                pages.iter().find(|p| p.to_lowercase() == want).cloned()
            };
            let Some(file) = file else {
                missing.insert(target.to_string());
                continue;
            };
            if let Some(id) = frag.strip_prefix('^') {
                let body = read(out, &file);
                let anchored = body
                    .lines()
                    .any(|l| l.ends_with(&format!(" ^{id}")) || l.trim() == format!("^{id}"));
                if !anchored {
                    missing.insert(target.to_string());
                }
            } else if !frag.is_empty() && !frag.starts_with("page=") {
                missing.insert(target.to_string());
            }
        }
    }
    missing
}

#[test]
fn ex_1_every_link_that_resolves_in_utopia_resolves_in_the_vault() {
    let (mut s, dir) = store();
    let ana = s.create_page("Ana Lovelace").unwrap();
    let summary = write(&mut s, &ana, "Prefers a written summary");
    let atlas = s.create_page("Atlas Launch").unwrap();
    s.add_alias(&atlas, "the board").unwrap();
    let scope = write(&mut s, &atlas, "Scope");
    s.set_block_kind(&atlas, &scope, BlockKind::Heading(2), false)
        .unwrap();
    write_under(&mut s, &atlas, Some(&scope), "owner:: [[ana lovelace]]");
    write(&mut s, &atlas, &format!("As (({})) says", summary.as_str()));
    write(
        &mut s,
        &atlas,
        &format!("{{{{embed: (({}))}}}}", summary.as_str()),
    );
    let code = write(&mut s, &atlas, "rust\nlet x = \"[[Not a link]]\";");
    s.set_block_kind(&atlas, &code, BlockKind::Code, false)
        .unwrap();
    s.create_page("beta").unwrap();
    s.create_page("Multi Word").unwrap();
    let q1 = s.create_page("Q&A?").unwrap();
    write(&mut s, &q1, "one");
    let q2 = s.create_page("Q&A*").unwrap();
    write(&mut s, &q2, "two");
    let cat = s.add_blob("cat.png", b"\x89PNG\r\n\x1a\nmeow").unwrap();
    let reading = s.create_page("Reading").unwrap();
    write(
        &mut s,
        &reading,
        &format!(
            "[[Q&A?]] [[Q&A*]] [[the board]] [[Someday]] #beta #2026 #[[Multi Word]] {}",
            utopia_core::attach::markup(&cat.name, &cat.hash, &cat.mime)
        ),
    );
    let earlier = s.ensure_daily_page(day(28)).unwrap();
    write(&mut s, &earlier, "[[Atlas Launch]]");
    let today = s.ensure_daily_page(day(30)).unwrap();
    write(
        &mut s,
        &today,
        "From [[November 28th, 2026]] to [[December 11th, 2026]], see [[Reading]]",
    );

    let plan = outline::append_block(s.page_state(&today).unwrap(), None);
    let raw = s.execute_plan(&today, plan, None).unwrap().unwrap().block;
    s.set_block_text(
        &today,
        &raw,
        "Never committed: [[Nowhere]] [[December 12th, 2026]] #Elsewhere",
        None,
        None,
    )
    .unwrap();

    let out = export(&mut s, &dir);
    assert_eq!(
        dangling(&out),
        ["2026-12-12", "Nowhere"]
            .map(String::from)
            .into_iter()
            .collect(),
        "only the links Utopia itself leaves unresolved may dangle"
    );
    for f in ["graph.json", "graph.opml", "attachments/cat.png"] {
        assert!(out.join(f).is_file(), "{f}");
    }
    for name in ["Atlas Launch.md", "Reading.md", "2026-11-30.md"] {
        assert!(
            !read(&out, name).starts_with("# "),
            "{name} has no title line"
        );
    }
    assert!(
        wikilinks(&read(&out, "Atlas Launch.md"))
            .iter()
            .all(|l| l != "Not a link"),
        "code stays code"
    );
}

#[test]
fn ex_4_a_link_to_a_day_names_the_day_file() {
    let (mut s, dir) = store();
    let d = s.ensure_daily_page(day(2)).unwrap();
    write(&mut s, &d, "the day");
    let p = s.create_page("Notes").unwrap();
    write(&mut s, &p, "On [[November 2nd, 2026]] and [[2026-11-02]]");
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        "On [[2026-11-02|November 2nd, 2026]] and [[2026-11-02]]\n"
    );
    assert_eq!(read(&out, "2026-11-02.md"), "the day\n");
}

#[test]
fn ex_4_an_alias_link_names_the_page_file() {
    let (mut s, dir) = store();
    let atlas = s.create_page("Atlas Launch").unwrap();
    s.add_alias(&atlas, "the board").unwrap();
    write(&mut s, &atlas, "body");
    let p = s.create_page("Notes").unwrap();
    write(&mut s, &p, "Ask [[the board]] and [[  atlas   LAUNCH ]]");
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        "Ask [[Atlas Launch|the board]] and [[Atlas Launch|atlas   LAUNCH]]\n"
    );
    assert_eq!(
        read(&out, "Atlas Launch.md"),
        "---\naliases:\n  - \"the board\"\n---\n\nbody\n"
    );
}

#[test]
fn ex_3_a_sanitized_title_and_a_clash_keep_their_titles_and_links() {
    let (mut s, dir) = store();
    let a = s.create_page("Q&A?").unwrap();
    write(&mut s, &a, "first");
    let b = s.create_page("Q&A*").unwrap();
    write(&mut s, &b, "second");
    let p = s.create_page("Notes").unwrap();
    write(&mut s, &p, "[[Q&A?]] [[Q&A*]]");
    let out = export(&mut s, &dir);
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("Q&A"))
        .collect();
    names.sort();
    assert_eq!(names, ["Q&A- (2).md", "Q&A-.md"]);
    let notes = read(&out, "Notes.md");
    for (file, title, body) in [("Q&A-", "Q&A*", "second"), ("Q&A- (2)", "Q&A?", "first")] {
        assert!(notes.contains(&format!("[[{file}|{title}]]")), "{notes}");
        assert_eq!(
            read(&out, &format!("{file}.md")),
            format!("---\naliases:\n  - \"{title}\"\n---\n\n{body}\n")
        );
    }
}

#[test]
fn ex_3_a_page_named_like_a_day_never_takes_the_days_file() {
    let (mut s, dir) = store();
    let p = s.create_page("2026-11-02.").unwrap();
    write(&mut s, &p, "not a day");
    let d = s.ensure_daily_page(day(2)).unwrap();
    write(&mut s, &d, "the day");
    let out = export(&mut s, &dir);
    assert_eq!(read(&out, "2026-11-02.md"), "the day\n");
    assert_eq!(
        read(&out, "2026-11-02 (2).md"),
        "---\naliases:\n  - \"2026-11-02.\"\n---\n\nnot a day\n"
    );
}

#[test]
fn ex_6_block_refs_point_at_an_anchor_that_exists() {
    let (mut s, dir) = store();
    let ana = s.create_page("Ana").unwrap();
    let parent = write(&mut s, &ana, "A **summary** first");
    write_under(&mut s, &ana, Some(&parent), "a child");
    let gone = write(&mut s, &ana, "doomed");
    write(&mut s, &ana, "unreferenced");
    let p = s.create_page("Notes").unwrap();
    write(
        &mut s,
        &p,
        &format!("See (({})) and (({}))", parent.as_str(), gone.as_str()),
    );
    write(
        &mut s,
        &p,
        &format!("{{{{embed: (({}))}}}}", parent.as_str()),
    );
    s.delete_block(&ana, &gone).unwrap();
    let out = export(&mut s, &dir);
    let id = parent.as_str();
    assert_eq!(
        read(&out, "Notes.md"),
        format!(
            "See [[Ana#^{id}|A summary first]] and (({}))\n\n![[Ana#^{id}]]\n",
            gone.as_str()
        )
    );
    assert_eq!(
        read(&out, "Ana.md"),
        format!("A **summary** first ^{id}\n- a child\n\nunreferenced\n")
    );
    assert!(dangling(&out).is_empty());
}

#[test]
fn ex_5_tags_of_each_kind() {
    let (mut s, dir) = store();
    for t in ["beta", "Multi Word", "2026"] {
        s.create_page(t).unwrap();
    }
    let p = s.create_page("Notes").unwrap();
    write(&mut s, &p, "#beta #[[Multi Word]] #2026 #[[beta]]");
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        "#beta [[Multi Word]] [[2026]] #beta\n"
    );
}

#[test]
fn ex_7_attachments_keep_a_name_an_extension_and_stay_in_the_folder() {
    let (mut s, dir) = store();
    let png = b"\x89PNG\r\n\x1a\nmeow";
    let cat = s.add_blob("cat.png", png).unwrap();
    let other = s.add_blob("cat.png", b"\x89PNG\r\n\x1a\npurr").unwrap();
    let bare = s.add_blob("scan", b"\x89PNG\r\n\x1a\nbare").unwrap();
    let evil = s.add_blob("../../evil.txt", b"text").unwrap();
    let pdf = s.add_blob("paper.pdf", b"%PDF-1.4\n").unwrap();
    let p = s.create_page("Pets").unwrap();
    for a in [&cat, &other, &bare, &evil] {
        write(
            &mut s,
            &p,
            &utopia_core::attach::markup(&a.name, &a.hash, &a.mime),
        );
    }
    let pdf_block = write(&mut s, &p, &format!("{{{{pdf: blob:{}}}}}", pdf.hash));
    write_under(
        &mut s,
        &p,
        Some(&pdf_block),
        &utopia_core::attach::highlight_markup(&pdf.hash, 0, &[[0.1, 0.1, 0.2, 0.2]]),
    );
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Pets.md"),
        "![[attachments/cat.png]]\n\n![[attachments/cat (2).png]]\n\n![[attachments/scan.png]]\n\n[[attachments/-..-evil.txt|../../evil.txt]]\n\n![[attachments/paper.pdf]]\n- [[attachments/paper.pdf#page=1|p. 1]]\n"
    );
    assert_eq!(std::fs::read(out.join("attachments/cat.png")).unwrap(), png);
    let mut files: Vec<String> = std::fs::read_dir(out.join("attachments"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "-..-evil.txt",
            "cat (2).png",
            "cat.png",
            "paper.pdf",
            "scan.png"
        ]
    );
    assert!(dangling(&out).is_empty());
}

#[test]
fn ex_6_code_keeps_its_links_byte_for_byte() {
    let (mut s, dir) = store();
    let atlas = s.create_page("Atlas Launch").unwrap();
    s.add_alias(&atlas, "the board").unwrap();
    let anchor = write(&mut s, &atlas, "anchor");
    s.ensure_daily_page(day(30)).unwrap();
    let p = s.create_page("Notes").unwrap();
    let code_text = format!(
        "rust\nlet a = \"[[the board]] [[November 30th, 2026]] (({}))\";",
        anchor.as_str()
    );
    let code = write(&mut s, &p, &code_text);
    s.set_block_kind(&p, &code, BlockKind::Code, false).unwrap();
    write(
        &mut s,
        &p,
        &format!("`[[the board]] (({}))` then [[the board]]", anchor.as_str()),
    );
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        format!(
            "```rust\nlet a = \"[[the board]] [[November 30th, 2026]] (({id}))\";\n```\n\n`[[the board]] (({id}))` then [[Atlas Launch|the board]]\n",
            id = anchor.as_str()
        )
    );
    assert_eq!(read(&out, "Atlas Launch.md").matches('^').count(), 0);
}

#[test]
fn ex_6_a_reference_to_an_empty_block_stays_text() {
    let (mut s, dir) = store();
    let ana = s.create_page("Ana").unwrap();
    write(&mut s, &ana, "before");
    let empty = write(&mut s, &ana, "   ");
    let p = s.create_page("Notes").unwrap();
    write(&mut s, &p, &format!("See (({}))", empty.as_str()));
    let out = export(&mut s, &dir);
    assert_eq!(read(&out, "Ana.md"), "before\n");
    assert_eq!(
        read(&out, "Notes.md"),
        format!("See (({}))\n", empty.as_str())
    );
}

#[test]
fn ex_4_an_unresolved_link_never_lands_on_another_page() {
    let (mut s, dir) = store();
    let q = s.create_page("Q&A*").unwrap();
    write(&mut s, &q, "taken");
    let p = s.create_page("Notes").unwrap();
    let plan = outline::append_block(s.page_state(&p).unwrap(), None);
    let raw = s.execute_plan(&p, plan, None).unwrap().unwrap().block;
    s.set_block_text(&p, &raw, "[[Q&A:]] and [[Q&A*]]", None, None)
        .unwrap();
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        "[[Q&A- (2)|Q&A:]] and [[Q&A-|Q&A*]]\n"
    );
}

#[test]
fn ex_7_an_extension_is_letters_and_survives_a_long_name() {
    let (mut s, dir) = store();
    let png = s.add_blob("Report 2.0", b"\x89PNG\r\n\x1a\nv2").unwrap();
    let long = format!("{}.txt", "n".repeat(130));
    let txt = s.add_blob(&long, b"plain").unwrap();
    let p = s.create_page("Files").unwrap();
    for a in [&png, &txt] {
        write(
            &mut s,
            &p,
            &utopia_core::attach::markup(&a.name, &a.hash, &a.mime),
        );
    }
    let out = export(&mut s, &dir);
    assert!(out.join("attachments/Report 2.0.png").is_file());
    let short = format!("{}.txt", "n".repeat(120));
    assert!(out.join("attachments").join(&short).is_file());
    assert!(dangling(&out).is_empty());
}

#[test]
fn ex_4_a_missing_ref_row_still_names_the_page_it_means() {
    let (mut s, dir) = store();
    let atlas = s.create_page("Atlas Launch").unwrap();
    write(&mut s, &atlas, "body");
    let d = s.ensure_daily_page(day(2)).unwrap();
    write(&mut s, &d, "the day");
    let p = s.create_page("Notes").unwrap();
    write(
        &mut s,
        &p,
        "[[Atlas Launch]] [[atlas launch]] [[November 2nd, 2026]]",
    );
    s.sync_index().unwrap();
    s.conn().execute("DELETE FROM ref", []).unwrap();
    let out = export(&mut s, &dir);
    assert_eq!(
        read(&out, "Notes.md"),
        "[[Atlas Launch]] [[Atlas Launch|atlas launch]] [[2026-11-02|November 2nd, 2026]]\n"
    );
}
