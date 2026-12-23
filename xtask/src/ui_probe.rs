use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::Report;

fn run(graph: &Path, config: &Path, probe: &str, prefix: &str) -> Result<String> {
    let exe = std::env::current_exe()?.with_file_name("utopia");
    if !exe.exists() {
        bail!("build the app first: cargo build --release -p utopia-app");
    }
    let out = std::process::Command::new(&exe)
        .env("UTOPIA_PROBE", probe)
        .env("UTOPIA_GRAPH", graph)
        .env("UTOPIA_CONFIG_DIR", config)
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .find(|l| l.starts_with(prefix))
        .with_context(|| {
            format!(
                "probe printed nothing: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })?
        .to_string();
    if let Some(e) = line.split_once(" error=").map(|(_, e)| e) {
        bail!("probe failed: {e}");
    }
    Ok(line)
}

fn field(line: &str, k: &str) -> Result<f64> {
    line.split_whitespace()
        .find_map(|kv| kv.strip_prefix(&format!("{k}=")))
        .with_context(|| format!("probe field {k}"))?
        .parse::<f64>()
        .map_err(Into::into)
}

fn ms(v: f64) -> Duration {
    Duration::from_secs_f64(v / 1000.0)
}

pub fn startup(graph: &Path, config: &Path) -> Result<(f64, f64, f64)> {
    let line = run(graph, config, "1", "probe ")?;
    Ok((
        field(&line, "first_frame_ms")?,
        field(&line, "key_to_frame_p50_ms")?,
        field(&line, "key_to_frame_p95_ms")?,
    ))
}

pub fn edited_reference(r: &mut Report, graph: &Path, config: &Path, title: &str) -> Result<()> {
    let line = run(graph, config, &format!("refs:{title}"), "probe_refs ")?;
    println!("edited reference on {title}: {line}");
    if field(&line, "typed")? < field(&line, "keys")? {
        bail!("the keystrokes did not all reach the edited reference: {line}");
    }
    r.ms(
        "Open a page with 2,000 refs → panel drawn (AC-3.1)",
        100.0,
        ms(field(&line, "panel_ms")?),
    );
    r.ms(
        "  … one ref edited: index update after a flush (AC-LE-12, p95)",
        100.0,
        ms(field(&line, "edited_panel_p95_ms")?),
    );
    r.ms(
        "  … one ref edited: new ref from another page drawn (AC-3.1)",
        200.0,
        ms(field(&line, "new_ref_ms")?),
    );
    r.ms(
        "  … one ref edited: keystroke → paint in it (AC-LE-12, p50)",
        8.0,
        ms(field(&line, "key_p50_ms")?),
    );
    r.ms(
        "  … one ref edited: keystroke → paint in it (AC-LE-12, p95)",
        16.0,
        ms(field(&line, "key_p95_ms")?),
    );
    Ok(())
}
