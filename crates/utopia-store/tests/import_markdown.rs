use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use utopia_core::command::PageMetaPatch;
use utopia_core::{BlockId, BlockKind, Command, PageId};
use utopia_store::{EditOpts, MarkdownReport, Store};
use BlockKind::{Bullet, Code, Heading, Numbered, Quote, Todo};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n one picture";
const PDF: &[u8] = b"%PDF-1.4 one paper";

fn graph(dir: &Path, name: &str) -> Store {
    let mut s = Store::open(dir.join(format!("{name}.utopia"))).unwrap();
    s.set_today(NaiveDate::from_ymd_opt(2026, 11, 30));
    s
}

fn quiet() -> EditOpts {
    EditOpts {
        no_undo: true,
        ..Default::default()
    }
}

fn add(s: &mut Store, page: &PageId, blocks: &[(usize, BlockKind, &str, &str)]) {
    let mut cmds = Vec::new();
    let mut stack: Vec<BlockId> = Vec::new();
    for (n, (depth, kind, id, text)) in blocks.iter().enumerate() {
        let id = if id.is_empty() {
            BlockId::new()
        } else {
            BlockId(id.to_string())
        };
        let after = match stack.get(*depth) {
            Some(b) => Some(b.clone()),
            None if n == 0 => s.page_state(page).unwrap().last_child(None, false),
            None => None,
        };
        cmds.push(Command::InsertBlock {
            id: id.clone(),
            parent: depth.checked_sub(1).map(|d| stack[d].clone()),
            after,
            text: text.to_string(),
            kind: *kind,
        });
        stack.truncate(*depth);
        stack.push(id);
    }
    s.execute(page, cmds, quiet()).unwrap();
}

fn export(s: &mut Store, out: &Path) {
    let snapshot = s.export_snapshot().unwrap();
    utopia_store::write_export(&snapshot, out).unwrap();
}

fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let rel = path.strip_prefix(root).unwrap().to_string_lossy();
            if !matches!(rel.as_ref(), "graph.json" | "graph.opml") {
                out.insert(rel.to_string(), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn assert_same(a: &Path, b: &Path) {
    let (a, b) = (files(a), files(b));
    let names = |m: &BTreeMap<String, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>();
    let changed: Vec<String> = a
        .iter()
        .filter(|(name, bytes)| b.get(*name) != Some(bytes))
        .map(|(name, bytes)| {
            let other = b.get(name).map(|b| String::from_utf8_lossy(b).to_string());
            format!(
                "=== {name}\n{}\n=== again\n{}",
                String::from_utf8_lossy(bytes),
                other.unwrap_or("(no file)".into())
            )
        })
        .collect();
    assert!(
        changed.is_empty(),
        "{} of {} files changed\n{}",
        changed.len(),
        a.len(),
        changed[..changed.len().min(3)].join("\n")
    );
    assert_eq!(names(&a), names(&b));
}

fn healthy(s: &mut Store) {
    s.sync_index().unwrap();
    let report = s.doctor().unwrap();
    assert!(report.is_ok(), "{:?}", report.problems);
}

fn round_trip(s: &mut Store, dir: &Path) -> MarkdownReport {
    let (first, second) = (dir.join("first"), dir.join("second"));
    export(s, &first);
    let mut back = graph(dir, "back");
    let report = back.import_markdown(&first).unwrap();
    healthy(&mut back);
    export(&mut back, &second);
    assert_same(&first, &second);
    report
}

fn vault(dir: &Path, notes: &[(&str, &str)]) -> PathBuf {
    let root = dir.join("vault");
    for (path, text) in notes {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn outline(s: &mut Store, title: &str) -> Vec<String> {
    let page = s
        .find_page(title)
        .unwrap()
        .unwrap_or_else(|| panic!("no page {title}"));
    let st = s.page_state(&page).unwrap();
    let mut out = Vec::new();
    for root in st.live_roots() {
        for id in st.subtree(&root, true) {
            let b = st.block(&id).unwrap();
            let mut depth = 0;
            let mut up = b.parent.clone();
            while let Some(p) = up {
                depth += 1;
                up = st.block(&p).unwrap().parent.clone();
            }
            out.push(format!("{}{}", "  ".repeat(depth), b.text));
        }
    }
    out
}

#[test]
fn mi_7_round_trip_is_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = graph(dir.path(), "g");
    let png = s.add_blob("photo: one.png", PNG).unwrap().hash;
    let pdf = s.add_blob("paper.pdf", PDF).unwrap().hash;
    let zip = s.add_blob("notes.md", b"# not a note").unwrap().hash;
    let lost = "c".repeat(64);
    let ana = s.create_page("Ana Lovelace").unwrap();
    add(
        &mut s,
        &ana,
        &[
            (0, Bullet, "summary1", "Prefers a **written** summary"),
            (0, Heading(2), "", "Scope\nand more"),
            (1, Bullet, "", "owner:: [[atlas launch]]"),
            (1, Todo, "todo-1", "Call #work #[[area/home]] #a/b"),
            (2, Numbered, "", "one\ntwo\n\n\nthree ^2"),
            (0, Quote, "", "- said\n\ntwice"),
            (0, Code, "", "rust\nlet x = \"[[Not a link]]\";"),
            (0, Code, "", &format!("![x](blob:{zip})")),
        ],
    );
    let atlas = s.create_page("Atlas Launch").unwrap();
    s.add_alias(&atlas, "the board").unwrap();
    let day = s
        .ensure_daily_page(NaiveDate::from_ymd_opt(2026, 11, 3).unwrap())
        .unwrap();
    for page in [&atlas, &day] {
        add(
            &mut s,
            page,
            &[
                (0, Bullet, "", "As ((summary1)) says, ((nothing-here))"),
                (0, Bullet, "", "{{embed: ((todo-1))}} and ![[Ana Lovelace]]"),
                (0, Bullet, "", "[[the board]] [[Nobody/Yet]] [[Q&A? #1]]"),
                (
                    0,
                    Bullet,
                    "",
                    "[[November 3rd, 2026]] [[2026-11-03]] [[2026-11-04]]",
                ),
                (
                    0,
                    Bullet,
                    "",
                    &format!("![a photo](blob:{png}) {{{{pdf: blob:{pdf}}}}}"),
                ),
                (
                    0,
                    Bullet,
                    "",
                    &format!("[paper](blob:{pdf}) ![gone](blob:{lost})"),
                ),
                (
                    0,
                    Bullet,
                    "",
                    "^^hot^^ _it_ ~~old~~ `==code==` https://e.com/#x",
                ),
            ],
        );
    }
    for title in ["Q&A?", "Q&A*", "Q&A-", "a/b", "...", "nothing in it"] {
        let page = s.create_page(title).unwrap();
        if title != "nothing in it" {
            add(
                &mut s,
                &page,
                &[(0, Bullet, "", &format!("I am [[{title}]]"))],
            );
        }
    }
    let report = round_trip(&mut s, dir.path());
    assert_eq!(report.created, 9);
    assert_eq!((report.appended, report.linked), (0, 0));
    assert_eq!(report.attachments, 3);
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn seeded_title(n: usize) -> String {
    match n % 10 {
        0 => format!("Q&A? {}", n / 20),
        1 => format!("Q&A* {}", n / 20),
        2 => format!("area/{n}"),
        3 => format!("Project #{n}"),
        4 => format!("Notes: {n} [draft]"),
        _ => format!("Page {n}"),
    }
}

fn seeded_text(d: &mut Dice, pages: usize, ids: usize, blobs: &[String]) -> String {
    let mut out = String::new();
    for _ in 0..1 + d.roll(4) {
        let piece = match d.roll(24) {
            0 => format!("[[{}]]", seeded_title(d.roll(pages))),
            1 => format!("[[{}]]", seeded_title(d.roll(pages)).to_lowercase()),
            2 => format!("[[Nobody {}]]", d.roll(50)),
            3 => format!("((seed-{}))", d.roll(ids)),
            4 => format!("{{{{embed: ((seed-{}))}}}}", d.roll(ids)),
            5 => format!("#tag{} #[[two words]]", d.roll(9)),
            6 => format!("#[[{}]]", seeded_title(d.roll(pages))),
            7 => format!("![pic](blob:{})", blobs[d.roll(blobs.len())]),
            8 => format!("[file](blob:{})", blobs[d.roll(blobs.len())]),
            9 => format!("{{{{pdf: blob:{}}}}}", blobs[0]),
            10 => format!("[[2026-0{}-1{}]]", 1 + d.roll(9), d.roll(9)),
            11 => format!("[[alias {}]]", d.roll(pages)),
            12 => "^^marked^^ and _slanted_ and **bold**".into(),
            13 => "`[[code]] ==x==` a == b == c".into(),
            14 => "- dash\n# hash".into(),
            15 => "status:: open".into(),
            16 => "x\n\ny ^tail".into(),
            17 => "[web](https://e.com/a_b#c) https://e.com/[[x]]".into(),
            18 => "| a | b |\n|---|---|".into(),
            19 => "{{query: [[Page 5]]}} \\[[Page 6]] !".into(),
            20 => "2 * 3 * 4 ~~gone~~ $x^2$ ends #".into(),
            _ => format!("plain words {}", d.roll(1000)),
        };
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&piece);
    }
    out
}

#[test]
fn mi_7_a_seeded_thousand_page_graph_round_trips() {
    const PAGES: usize = 1000;
    const IDS: usize = 4000;
    let dir = tempfile::tempdir().unwrap();
    let mut s = graph(dir.path(), "g");
    let blobs: Vec<String> = [
        ("p.pdf", PDF),
        ("p.png", PNG),
        ("p.PNG", b"other"),
        ("z", b"zz"),
    ]
    .iter()
    .map(|(name, bytes)| s.add_blob(name, bytes).unwrap().hash)
    .collect();
    s.set_debounced(true).unwrap();
    let mut d = Dice(0x5eed_1234_5678_9abc);
    let mut next = 0;
    for n in 0..PAGES {
        let page = if n % 12 == 5 {
            let first = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            s.ensure_daily_page(first + chrono::Days::new(n as u64 / 4))
        } else {
            s.create_page(&seeded_title(n))
        }
        .unwrap();
        let mut cmds = Vec::new();
        if n % 7 == 0 {
            cmds.push(Command::SetPageMeta(PageMetaPatch {
                aliases: Some(vec![format!("alias {n}"), format!("Alt: {n}")]),
                ..Default::default()
            }));
        }
        let mut stack: Vec<BlockId> = Vec::new();
        for _ in 0..d.roll(9) {
            let depth = d.roll(stack.len().min(4) + 1);
            let kind = [
                Bullet,
                Bullet,
                Bullet,
                Bullet,
                Todo,
                Numbered,
                Quote,
                Code,
                Heading(1),
                Heading(2),
                Heading(3),
            ][d.roll(11)];
            let id = BlockId(format!("seed-{next}"));
            next += 1;
            cmds.push(Command::InsertBlock {
                id: id.clone(),
                parent: depth.checked_sub(1).map(|p| stack[p].clone()),
                after: stack.get(depth).cloned(),
                text: seeded_text(&mut d, PAGES, IDS, &blobs),
                kind,
            });
            if kind == Todo && d.roll(2) == 0 {
                cmds.push(Command::SetBlockKind {
                    id: id.clone(),
                    kind,
                    checked: true,
                });
            }
            stack.truncate(depth);
            stack.push(id);
        }
        s.execute(&page, cmds, quiet()).unwrap();
    }
    s.set_debounced(false).unwrap();
    let report = round_trip(&mut s, dir.path());
    assert_eq!((report.appended, report.linked), (0, 0));
    assert!(report.created > 900 && report.blocks > 3000, "{report:?}");
}

#[test]
fn mi_8_a_plain_vault_comes_in_without_losing_a_line() {
    let dir = tempfile::tempdir().unwrap();
    let home = "---\ntags: [work, area/home]\nstatus: active\naliases:\n  - Start\n---\nWelcome to [[Note|shown text]].\n\n# Tasks\n- [ ] Buy milk\n\t- [x] Oat milk\n- [ ] Call [[projects/Plan]]\n\n> [!tip] Remember\n> to rest\n\n| a | b |\n|---|---|\n| 1 | [[Note\\|n]] |\n\nSee [[Note#^abc|The point]] and [[Note#^abc|my words]].\n\n![[Note#^abc]]\n\n![[photo.png]]\n\n![[gone.png]] ![](attachments/photo.png)\n\n[md](projects/Plan.md) ==hot== *it* [[New idea]] [[Start]]\n";
    let root = vault(
        dir.path(),
        &[
            ("Home.md", home),
            ("Note.md", "The point ^abc\n\n###### Deep\nend\n"),
            ("projects/Plan.md", "Back to [[Home#Tasks]]\n"),
            ("projects/deep/Plan.md", "Other plan\n"),
            ("daily/2026-12-01.md", "A day\n"),
            (".obsidian/workspace.md", "hidden\n"),
            ("loose.txt", "text"),
            ("graph.json", "{}"),
        ],
    );
    std::fs::create_dir_all(root.join("attachments")).unwrap();
    std::fs::write(root.join("attachments/photo.png"), PNG).unwrap();
    let mut s = graph(dir.path(), "g");
    let report = s.import_markdown(&root).unwrap();
    healthy(&mut s);
    let png = utopia_store::sha256_hex(PNG);
    assert_eq!(
        outline(&mut s, "Home"),
        [
            "tags:: #work #[[area/home]]".to_string(),
            "status:: active".into(),
            "Welcome to shown text ([[Note]]).".into(),
            "Tasks".into(),
            "  Buy milk".into(),
            "    Oat milk".into(),
            "  Call [[projects/Plan]]".into(),
            "  [!tip] Remember\nto rest".into(),
            "  | a | b |\n|---|---|\n| 1 | n ([[Note]]) |".into(),
            "  See ((abc)) and my words ((abc)).".into(),
            "  {{embed: ((abc))}}".into(),
            format!("  ![photo.png](blob:{png})"),
            format!("  !\\[[gone.png]] ![photo.png](blob:{png})"),
            "  md ([[projects/Plan]]) ^^hot^^ _it_ [[New idea]] [[Start]]".into(),
        ]
    );
    assert_eq!(
        outline(&mut s, "projects/Plan"),
        ["Back to [[Home]] > Tasks"]
    );
    assert_eq!(outline(&mut s, "projects/deep/Plan"), ["Other plan"]);
    assert_eq!(outline(&mut s, "December 1st, 2026"), ["A day"]);
    assert_eq!(outline(&mut s, "New idea"), [""; 0]);
    assert_eq!(s.find_page("Start").unwrap(), s.find_page("Home").unwrap());
    assert_eq!(s.blob(&png).unwrap().as_deref(), Some(PNG));
    assert!(s.find_page("workspace").unwrap().is_none());
    assert_eq!(
        (report.created, report.appended, report.attachments),
        (5, 0, 1)
    );
    let problems: Vec<String> = report
        .problems
        .iter()
        .map(|(file, why)| format!("{file} {why}"))
        .collect();
    assert_eq!(
        problems,
        [
            "Home.md the file gone.png is not in the folder",
            "Note.md 1 heading deeper than ### became ### headings",
            "loose.txt is not linked from a note, so it was not imported",
        ]
    );
}

#[test]
fn mi_4_titles_come_from_the_alias_the_file_and_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = vault(
        dir.path(),
        &[
            ("Q&A-.md", "---\naliases: [\"Q&A?\", other]\n---\n"),
            ("Atlas.md", "---\nalias: the board\n---\nx"),
            (
                "Work/Atlas.md",
                "[[Atlas]] [[Work/Atlas]] [[Q&A-]] [[other]]",
            ),
            ("2026-12-01.md", "first"),
            ("log/2026-12-01.md", "second"),
        ],
    );
    let mut s = graph(dir.path(), "g");
    let report = s.import_markdown(&root).unwrap();
    healthy(&mut s);
    assert_eq!((report.created, report.appended), (4, 1));
    assert_eq!(report.appended_to, [""; 0]);
    let qa = s.find_page("Q&A?").unwrap();
    assert!(qa.is_some() && qa == s.find_page("other").unwrap());
    assert_eq!(
        s.find_page("the board").unwrap(),
        s.find_page("Atlas").unwrap()
    );
    assert_eq!(
        outline(&mut s, "Work/Atlas"),
        ["[[Atlas]] [[Work/Atlas]] [[Q&A?]] [[other]]"]
    );
    assert_eq!(outline(&mut s, "2026-12-01"), ["first", "second"]);
}

#[test]
fn mi_4_a_note_in_a_folder_has_a_short_title_and_keeps_its_folder_as_a_property() {
    let dir = tempfile::tempdir().unwrap();
    let book =
        "---\nauthor: \"[[Kevin Kelly]]\"\nyear: 1992\n---\n## Quotes ^q\n- one ^o\n\nend ^e\n";
    let root = vault(
        dir.path(),
        &[
            ("References/Out of Control.md", book),
            ("People/Kevin Kelly.md", "- top\n  - child ^c\n"),
            (
                "Notes/deep/Log.md",
                "[[Out of Control]] [[References/Out of Control|the book]] [[References/Out of Control|Out of Control]] [[Out of Control#^o]] [[Kevin Kelly#^c]]\n",
            ),
            ("Notes/Mine.md", "---\nfolder: my own\n---\ntext\n"),
            ("Daily/2026-12-01.md", "a day\n"),
            ("a/Same.md", "in a\n"),
            ("b/same.md", "in b, see [[a/Same]]\n"),
        ],
    );
    let mut s = graph(dir.path(), "g");
    s.import_markdown(&root).unwrap();
    healthy(&mut s);
    let outlines = [
        (
            "Out of Control",
            vec![
                "author:: [[Kevin Kelly]]",
                "year:: 1992",
                "folder:: References",
                "Quotes",
                "  one",
                "  end",
            ],
        ),
        ("Kevin Kelly", vec!["folder:: People", "top", "  child"]),
        (
            "Log",
            vec![
                "folder:: Notes/deep",
                "[[Out of Control]] the book ([[Out of Control]]) [[Out of Control]] ((o)) ((c))",
            ],
        ),
        ("Mine", vec!["folder:: my own", "text"]),
        ("2026-12-01", vec!["a day"]),
        ("a/Same", vec!["in a"]),
        ("b/same", vec!["in b, see [[a/Same]]"]),
    ];
    for (title, want) in outlines {
        assert_eq!(outline(&mut s, title), want, "{title}");
    }
    for old in ["References/Out of Control", "Same"] {
        assert!(s.find_page(old).unwrap().is_none(), "{old}");
    }
    let out = dir.path().join("out");
    export(&mut s, &out);
    assert!(out.join("Out of Control.md").is_file());
    assert!(!out.join("References").exists());
    round_trip(&mut s, dir.path());
}

#[test]
fn mi_6_an_existing_page_is_only_appended_to() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = graph(dir.path(), "g");
    let inbox = s.create_page("Inbox").unwrap();
    s.create_page("Taken").unwrap();
    add(
        &mut s,
        &inbox,
        &[(0, Bullet, "mine", "Mine"), (1, Todo, "", "my child")],
    );
    let before = s
        .page_state(&inbox)
        .unwrap()
        .block(&BlockId("mine".into()))
        .cloned();
    let root = vault(
        dir.path(),
        &[(
            "Inbox.md",
            "---\naliases: [Taken, Box]\n---\nTheirs ^mine\n- [ ] their child\n",
        )],
    );
    let report = s.import_markdown(&root).unwrap();
    healthy(&mut s);
    assert_eq!((report.created, report.appended, report.blocks), (0, 1, 2));
    assert_eq!(report.appended_to, ["Inbox"]);
    assert_eq!(
        outline(&mut s, "Inbox"),
        ["Mine", "  my child", "Theirs", "  their child"]
    );
    let after = s
        .page_state(&inbox)
        .unwrap()
        .block(&BlockId("mine".into()))
        .cloned();
    assert_eq!(before, after);
    assert_eq!(s.find_page("Box").unwrap(), Some(inbox.clone()));
    assert_ne!(s.find_page("Taken").unwrap(), Some(inbox));
    assert_eq!(report.problems.len(), 1);
}

#[test]
fn mi_9_a_second_import_adds_a_copy_that_points_to_itself() {
    let dir = tempfile::tempdir().unwrap();
    let root = vault(dir.path(), &[("A.md", "Point ^p1\n\nSee [[A#^p1]]\n")]);
    let mut s = graph(dir.path(), "g");
    s.import_markdown(&root).unwrap();
    s.import_markdown(&root).unwrap();
    healthy(&mut s);
    let page = s.find_page("A").unwrap().unwrap();
    let st = s.page_state(&page).unwrap();
    let roots = st.live_roots();
    assert_eq!(roots.len(), 4);
    assert_eq!(roots[0].as_str(), "p1");
    assert_ne!(roots[2].as_str(), "p1");
    let text = |i: usize| st.block(&roots[i]).unwrap().text.clone();
    assert_eq!(text(1), "See ((p1))");
    assert_eq!(text(3), format!("See (({}))", roots[2]));
}

#[test]
fn mi_10_a_stepped_import_equals_a_whole_one_and_survives_edits_between_steps() {
    let dir = tempfile::tempdir().unwrap();
    let root = vault(
        dir.path(),
        &[
            ("A.md", "a [[B]] [[C]]\n"),
            ("B.md", "b\n"),
            ("D.md", "d\n"),
        ],
    );
    let mut s = graph(dir.path(), "g");
    s.set_debounced(true).unwrap();
    let vault = s.vault_reader().read(&root).unwrap();
    assert_eq!(vault.notes(), 3);
    let mut import = utopia_store::MarkdownImport::new(vault);
    let mut steps = 0;
    while !s
        .import_step(&mut import, std::time::Duration::ZERO)
        .unwrap()
    {
        steps += 1;
        let mine = s.create_page("Mine").unwrap();
        add(&mut s, &mine, &[(0, Bullet, "", "typed")]);
        if let Some(b) = s.find_page("B").unwrap() {
            if s.page_state(&b).unwrap().meta.deleted_at.is_none() {
                add(&mut s, &b, &[(0, Bullet, "", "typed too")]);
            }
        }
    }
    let report = import.finish();
    s.set_debounced(false).unwrap();
    healthy(&mut s);
    assert_eq!((report.created, report.linked), (3, 1));
    assert_eq!(outline(&mut s, "Mine").len(), steps);
    assert_eq!(outline(&mut s, "B")[0], "b");
    assert_eq!(outline(&mut s, "C").len(), 0);
}
