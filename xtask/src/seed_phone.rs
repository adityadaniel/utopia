use std::path::Path;

use anyhow::Result;
use chrono::NaiveDate;
use utopia_core::{BlockId, BlockKind};
use utopia_store::Store;

use crate::{insert_tree, insert_tree_after};

fn local_ms(day: NaiveDate, hour: u32, minute: u32) -> Option<i64> {
    day.and_hms_opt(hour, minute, 0)?
        .and_local_timezone(chrono::Local)
        .earliest()
        .map(|t| t.timestamp_millis())
}

pub(crate) fn seed_phone_graph(path: &Path) -> Result<()> {
    use BlockKind::{Bullet, Quote, Todo};
    let mut s = Store::open(path)?;
    let today = chrono::Local::now().date_naive();
    for (title, rows) in [
        (
            "Dana",
            vec![
                (0, Bullet, "design lead, Atlas Launch"),
                (0, Bullet, "asked about the old phone"),
            ],
        ),
        (
            "Atlas Launch",
            vec![
                (0, Bullet, "status:: in progress"),
                (0, Bullet, "owner:: [[Dana]]"),
                (0, Bullet, "Send the deck by Friday"),
            ],
        ),
        (
            "Budget",
            vec![
                (0, Bullet, "approved up to 12k for the beta"),
                (0, Bullet, "[[Relay]] hosting is in this line"),
            ],
        ),
        (
            "Relay",
            vec![(0, Bullet, "the sync relay: https://relay.example.com")],
        ),
    ] {
        let page = s.create_page(title)?;
        insert_tree(&mut s, &page, &rows)?;
    }
    let day = s.ensure_daily_page(today)?;
    let yesterday = s.ensure_daily_page(today - chrono::Duration::days(1))?;
    insert_tree(
        &mut s,
        &yesterday,
        &[
            (0, Bullet, "Read the [[Brief]] twice"),
            (1, Quote, "Ship small, ship often"),
        ],
    )?;
    let entries: [&[(usize, BlockKind, &str)]; 4] = [
        &[
            (0, Bullet, "Planning with [[Dana]]"),
            (1, Bullet, "Budget is approved"),
            (1, Bullet, "Send the [[Atlas Launch]] deck by Friday"),
        ],
        &[(0, Todo, "Call the bank")],
        &[(0, Todo, "Pay rent")],
        &[
            (0, Bullet, "Ideas from the [[Relay]] standup"),
            (1, Todo, "Check the sync log"),
        ],
    ];
    let mut ids = Vec::new();
    let mut after: Option<BlockId> = None;
    for (rows, (hour, minute)) in entries
        .into_iter()
        .zip([(9, 10), (11, 30), (14, 5), (16, 40)])
    {
        s.set_clock(local_ms(today, hour, minute));
        let entry = insert_tree_after(&mut s, &day, rows, after.clone())?;
        after = entry.first().cloned();
        ids.extend(entry);
    }
    s.set_clock(None);
    let pay_rent = ids
        .iter()
        .find(|id| {
            s.page_state(&day)
                .ok()
                .and_then(|st| st.block(id))
                .is_some_and(|b| b.text == "Pay rent")
        })
        .cloned();
    if let Some(id) = pay_rent {
        s.update_block(&day, &id, None, None, Some(true))?;
    }
    for id in &ids {
        s.commit_block(&day, id)?;
    }
    s.sync_index()?;
    println!("seeded {}", path.display());
    Ok(())
}
