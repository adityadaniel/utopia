use std::path::Path;

use anyhow::{Context, Result};
use utopia_core::property::PropertyIcon;
use utopia_core::BlockKind::{Bullet, Heading, Todo};
use utopia_store::Store;

use crate::{insert_tree, seed_tasks_graph};

pub fn seed_demo_graph(path: &Path) -> Result<()> {
    anyhow::ensure!(
        !path.exists(),
        "{} exists: seed-demo writes a new graph only, so delete it first",
        path.display()
    );
    seed_tasks_graph(path)?;
    let mut s = Store::open(path)?;

    let journal = s.create_page("templates/journal")?;
    insert_tree(
        &mut s,
        &journal,
        &[
            (0, Heading(3), "Plan"),
            (1, Todo, "The one thing that matters today"),
            (0, Heading(3), "Log"),
            (1, Bullet, "What happened"),
            (0, Heading(3), "Grateful for"),
            (1, Bullet, "One small good thing"),
        ],
    )?;

    let meeting = s.create_page("templates/meeting")?;
    insert_tree(
        &mut s,
        &meeting,
        &[
            (0, Bullet, "type:: meeting"),
            (0, Bullet, "room:: to be decided"),
            (0, Heading(3), "Agenda"),
            (1, Bullet, "First topic"),
            (0, Heading(3), "Decisions"),
            (0, Heading(3), "Actions"),
            (1, Todo, "Owner and next step"),
        ],
    )?;

    let kickoff = s.create_page("Beta Kickoff")?;
    let kickoff_ids = insert_tree(
        &mut s,
        &kickoff,
        &[
            (0, Bullet, "type:: meeting"),
            (0, Bullet, "room:: Studio 4"),
            (0, Bullet, "priority:: high"),
            (0, Heading(3), "Agenda"),
            (1, Bullet, "Who gets the first invites for [[Atlas Launch]]"),
            (1, Bullet, "What [[Ana Lovelace]] needs before her review"),
            (0, Heading(3), "Decisions"),
            (
                1,
                Bullet,
                "Invite the twenty testers by hand; a form can wait #beta",
            ),
            (0, Heading(3), "Actions"),
            (1, Todo, "Send the invite list to [[Ana Lovelace]]"),
        ],
    )?;
    let decision = &kickoff_ids[7];
    let embed = format!("{{{{embed: (({decision}))}}}}");

    let dashboard = s.create_page("Dashboard")?;
    insert_tree(
        &mut s,
        &dashboard,
        &[
            (0, Heading(2), "Open to-dos on Atlas"),
            (1, Bullet, "{{query: {and: [[TODO]] [[Atlas Launch]]}}}"),
            (0, Heading(2), "High priority"),
            (1, Bullet, "{{query: {attr: priority high}}}"),
            (0, Heading(2), "The decision from the kickoff"),
            (1, Bullet, embed.as_str()),
        ],
    )?;

    s.set_property_icon("priority", Some(PropertyIcon::Flag))?;
    s.set_property_icon("room", Some(PropertyIcon::Place))?;
    s.set_property_icon("type", Some(PropertyIcon::Tag))?;

    s.sync_index()?;
    let config = s
        .find_page(utopia_core::property::PROPERTY_CONFIG_PAGE)?
        .context("the icon choices create the config/properties page")?;
    anyhow::ensure!(
        s.page_state(&config)?.live_roots().len() == 3,
        "config/properties holds one block for each icon choice"
    );
    println!("seeded the demo graph {}", path.display());
    Ok(())
}
