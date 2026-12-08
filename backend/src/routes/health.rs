use crate::state::AppState;
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use serde_json::json;

pub async fn health_check(State(state): State<AppState>) -> impl IntoResponse {
    let body = Json(json!({
        "status": "healthy",
        "service": "polaris-backend",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": state.uptime_seconds(),
        "indexer": {
            "enabled": state.config.indexer_enabled,
            "latest_ledger": state.store.latest_indexed_ledger(),
            "events_processed": state.store.events_processed(),
        },
        "escrows_indexed": state.store.escrow_count().await,
    }));

    (StatusCode::OK, body)
}

pub async fn metrics(State(state): State<AppState>) -> impl IntoResponse {
    let escrows = state.store.escrow_count().await;
    let disputes = state.store.dispute_count().await;
    let events = state.store.events_processed();
    let ledger = state.store.latest_indexed_ledger();
    let uptime = state.uptime_seconds();

    let body = format!(
        "# HELP polaris_escrows_total Number of escrows in the read cache.\n\
         # TYPE polaris_escrows_total gauge\n\
         polaris_escrows_total {escrows}\n\
         # HELP polaris_disputes_total Number of disputes in the read cache.\n\
         # TYPE polaris_disputes_total gauge\n\
         polaris_disputes_total {disputes}\n\
         # HELP polaris_events_processed_total Soroban contract events observed since start.\n\
         # TYPE polaris_events_processed_total counter\n\
         polaris_events_processed_total {events}\n\
         # HELP polaris_latest_indexed_ledger Highest ledger observed by the indexer.\n\
         # TYPE polaris_latest_indexed_ledger gauge\n\
         polaris_latest_indexed_ledger {ledger}\n\
         # HELP polaris_uptime_seconds Process uptime in seconds.\n\
         # TYPE polaris_uptime_seconds gauge\n\
         polaris_uptime_seconds {uptime}\n"
    );

    (
        StatusCode::OK,
        [("content-type", "text/plain; version=0.0.4; charset=utf-8")],
        body,
    )
}
