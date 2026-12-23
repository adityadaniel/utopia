use utopia_store::Store;
use utopia_sync::SyncReport;

pub const MAX_IDLE_ROUNDS: usize = 3;
pub const MAX_ROUNDS: usize = 100_000;

pub fn moved(report: &SyncReport) -> bool {
    !report.is_quiet() || report.blobs_up > 0 || report.blobs_down > 0
}

pub fn drive(
    store: &mut Store,
    mut round: impl FnMut(&mut Store) -> Option<SyncReport>,
) -> anyhow::Result<()> {
    let mut idle = 0;
    for _ in 0..MAX_ROUNDS {
        let Some(report) = round(store) else {
            return Ok(());
        };
        if moved(&report) {
            idle = 0;
            continue;
        }
        if store.outbox_count()? == 0 {
            return Ok(());
        }
        idle += 1;
        if idle >= MAX_IDLE_ROUNDS {
            return Ok(());
        }
    }
    Ok(())
}

pub fn missing_attachments(missing: usize) -> Option<String> {
    (missing > 0).then(|| {
        format!(
            "{missing} attachment(s) are linked here but could not be downloaded; the device \
             that added them has not uploaded them yet, or the destination does not have them."
        )
    })
}
