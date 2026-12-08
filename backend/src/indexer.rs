use crate::rpc_client::SorobanRpcClient;
use crate::store::EscrowStore;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{error, info, warn};

/// How far back to start when no explicit ledger is configured.
const DEFAULT_LOOKBACK_LEDGERS: u32 = 100;
const MAX_BACKOFF_SECS: u64 = 60;

pub struct EventIndexer {
    rpc_client: SorobanRpcClient,
    pub store: EscrowStore,
    contract_id: String,
    start_ledger: u32,
    poll_interval: Duration,
}

impl EventIndexer {
    pub fn new(
        rpc_client: SorobanRpcClient,
        store: EscrowStore,
        contract_id: String,
        start_ledger: u32,
        poll_interval_secs: u64,
    ) -> Self {
        Self {
            rpc_client,
            store,
            contract_id,
            start_ledger,
            poll_interval: Duration::from_secs(poll_interval_secs.max(1)),
        }
    }

    pub fn start(self: Arc<Self>) {
        tokio::spawn(async move {
            info!(
                contract_id = %self.contract_id,
                start_ledger = self.start_ledger,
                poll_interval_secs = self.poll_interval.as_secs(),
                "Starting Soroban event indexer"
            );

            let mut start_ledger = if self.start_ledger == 0 {
                match self.rpc_client.get_latest_ledger().await {
                    Ok(latest) => latest
                        .saturating_sub(DEFAULT_LOOKBACK_LEDGERS)
                        .max(1),
                    Err(error) => {
                        warn!(
                            error = %error,
                            "Could not determine latest ledger; indexing from genesis"
                        );
                        1
                    }
                }
            } else {
                self.start_ledger
            };

            let mut backoff_secs = 1u64;

            loop {
                match self
                    .rpc_client
                    .get_events(start_ledger, std::slice::from_ref(&self.contract_id))
                    .await
                {
                    Ok(page) => {
                        backoff_secs = 1;
                        let event_count = page.events.len() as u64;
                        let mut highest_ledger = start_ledger;

                        for event in &page.events {
                            let ledger = event.ledger as u32;
                            highest_ledger = highest_ledger.max(ledger);
                            info!(event_id = %event.id, ledger, "Indexed Soroban contract event");
                        }

                        if let Some(last) = page.events.last() {
                            start_ledger = (last.ledger as u32).saturating_add(1);
                        } else if page.latest_ledger >= start_ledger {
                            // No events in the scanned range: skip ahead rather
                            // than rescanning the same ledgers forever.
                            start_ledger = page.latest_ledger;
                        }

                        self.store
                            .record_indexed_events(highest_ledger, event_count);
                    }
                    Err(error) => {
                        error!(
                            error = %error,
                            retry_in_secs = backoff_secs,
                            "Indexer poll failed"
                        );
                        sleep(Duration::from_secs(backoff_secs)).await;
                        backoff_secs = (backoff_secs * 2).min(MAX_BACKOFF_SECS);
                        continue;
                    }
                }

                sleep(self.poll_interval).await;
            }
        });
    }
}
