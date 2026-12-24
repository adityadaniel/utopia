use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{ensure, Result};
use utopia_store::{MarkdownImport, Store};

use crate::{time, Report};

const PAGES: usize = 10_000;
const STEP: Duration = Duration::from_millis(8);

pub fn run(r: &mut Report, dir: &Path, exported: &Path) -> Result<()> {
    let mut s = Store::open(dir.join("imported.utopia"))?;
    let (report, d) = time(|| s.import_markdown(exported));
    let blocks = report?.blocks;
    ensure!(blocks >= 90_000, "only {blocks} blocks came in");
    r.ms("Markdown import, 100k blocks (G4, MI-11)", 10_000.0, d);
    drop(s);

    let vault = dir.join("ten-thousand");
    std::fs::create_dir_all(&vault)?;
    for i in 0..PAGES {
        let next = (i * 7 + 1) % PAGES;
        let text = format!("Note {i} links [[Note {next}]]\n- [ ] a task #work\n- **more** text\n");
        std::fs::write(vault.join(format!("Note {i}.md")), text)?;
    }
    let mut s = Store::open(dir.join("stepped.utopia"))?;
    s.set_debounced(true)?;
    let mut import = MarkdownImport::new(s.vault_reader().read(&vault)?);
    let mut steps = Vec::new();
    loop {
        s.write_ticket().wait()?;
        let started = Instant::now();
        let done = s.import_step(&mut import, STEP)?;
        steps.push(started.elapsed());
        if done {
            break;
        }
    }
    let report = import.finish();
    ensure!(report.notes() == PAGES, "{} notes", report.notes());
    steps.sort();
    r.ms(
        "  … 10,000 pages from the menu, 99th percentile UI step",
        16.0,
        steps[steps.len() * 99 / 100],
    );
    r.ms(
        "  … 10,000 pages from the menu, longest UI step",
        100.0,
        steps[steps.len() - 1],
    );
    Ok(())
}
