use utopia_store::Destination;
use utopia_sync::http::destination_origin;
use utopia_sync::setup::probe::probe;
use utopia_sync::setup::verified_target::{VerifiedTarget, UNREADABLE};
use utopia_sync::setup::{may_freeze_key, verify_passphrase};
use utopia_sync::Transport;

use crate::{relay_transport, Graph, Result, SyncOutcome};

const KEY_CHECK: &str = "setup_e2e_check";
const GRAPH_ID: &str = "setup_graph";

pub(crate) enum Verified {
    Ready(Box<dyn Transport>),
    Refused(SyncOutcome),
}

pub(crate) struct RelayTarget {
    pub url: String,
    pub graph_id: String,
    pub token: Option<String>,
    pub passphrase: Option<String>,
}

impl RelayTarget {
    pub(crate) fn verify(self, graph: &Graph) -> Result<Verified> {
        let (marker, frozen_id) =
            graph.with(|store| Ok((store.sync_get(KEY_CHECK)?, store.sync_get(GRAPH_ID)?)))?;
        if let (Some(_), Some(frozen)) = (&marker, &frozen_id) {
            if *frozen != self.graph_id {
                return Ok(Verified::Refused(SyncOutcome::LocalError {
                    message: format!(
                        "This graph already syncs as {frozen:?}, and its encrypted data is \
                         sealed under that id. Use the original graph id on every device."
                    ),
                }));
            }
        }
        let key_check = match verify_passphrase(
            self.passphrase.as_deref(),
            &self.graph_id,
            marker.as_deref(),
        ) {
            Ok(key_check) => key_check,
            Err(message) => return Ok(Verified::Refused(SyncOutcome::LocalError { message })),
        };
        let encrypted = self.passphrase.is_some();
        let mut transport = VerifiedTarget::new(relay_transport(
            &self.url,
            &self.graph_id,
            self.token,
            self.passphrase,
        )?);
        let connected = probe(&mut transport);
        if transport.unreadable {
            return Ok(Verified::Refused(SyncOutcome::LocalError {
                message: UNREADABLE.into(),
            }));
        }
        let freeze =
            key_check.filter(|_| marker.is_none() && encrypted && may_freeze_key(&connected));
        let destination = Destination::new(
            destination_origin(&self.url, &self.graph_id),
            connected.instance,
        );
        graph.with(|store| {
            if let Some(marker) = &freeze {
                store.sync_set(GRAPH_ID, &self.graph_id)?;
                store.sync_set(KEY_CHECK, marker)?;
            }
            store.prepare_sync_destination(&destination)?;
            Ok(())
        })?;
        Ok(Verified::Ready(Box::new(transport)))
    }
}
