use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use polaris_backend::{
    app::build_router,
    config::AppConfig,
    state::AppState,
    store::{EscrowModel, EscrowStatus, MilestoneModel, MilestoneStatus},
};
use serde_json::Value;
use tower::ServiceExt;

fn test_state() -> AppState {
    AppState::new(AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        rpc_url: "https://soroban-testnet.stellar.org".to_string(),
        contract_id: format!("C{}", "A".repeat(55)),
        network_passphrase: "Test SDF Network ; September 2015".to_string(),
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        indexer_enabled: false,
        indexer_start_ledger: 0,
        indexer_poll_interval_secs: 5,
    })
}

fn sample_escrow() -> EscrowModel {
    EscrowModel {
        id: 7,
        client: "GCLIENT".to_string(),
        contractor: "GCONTRACTOR".to_string(),
        arbiter: "GARBITER".to_string(),
        token: "CUSDC".to_string(),
        total_amount: 5_0000000,
        remaining_balance: 2_5000000,
        released_amount: 2_5000000,
        refunded_amount: 0,
        status: EscrowStatus::Active,
        milestones: vec![MilestoneModel {
            index: 0,
            description: "Deliverable".to_string(),
            amount: 2_5000000,
            deadline: 1_800_000_000,
            status: MilestoneStatus::Submitted,
            proof_hash: "ipfs://proof".to_string(),
            submitted_at: 1_700_000_000,
            approved_at: 0,
        }],
        created_at: 1_700_000_000,
        title: "Test escrow".to_string(),
    }
}

async fn get(app: axum::Router, uri: &str) -> (StatusCode, Option<String>, Vec<u8>) {
    let response = app
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (status, content_type, body.to_vec())
}

#[tokio::test]
async fn health_reports_live_process_info() {
    let state = test_state();
    let (status, _, body) = get(build_router(state), "/health").await;
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "healthy");
    assert_eq!(json["service"], "polaris-backend");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(json["indexer"]["enabled"], false);
    assert!(json["uptime_seconds"].as_u64().is_some());
}

#[tokio::test]
async fn metrics_are_prometheus_text_with_live_counts() {
    let state = test_state();
    state.store.insert_escrow(sample_escrow()).await;

    let (status, content_type, body) = get(build_router(state), "/metrics").await;
    let text = String::from_utf8(body).unwrap();

    assert_eq!(status, StatusCode::OK);
    assert!(content_type.unwrap().starts_with("text/plain"));
    assert!(text.contains("polaris_escrows_total 1"));
    assert!(text.contains("polaris_latest_indexed_ledger"));
}

#[tokio::test]
async fn escrows_are_listed_and_fetched_by_id() {
    let state = test_state();
    state.store.insert_escrow(sample_escrow()).await;

    let (status, _, body) = get(build_router(state.clone()), "/api/v1/escrows").await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["count"], 1);
    assert_eq!(json["data"][0]["title"], "Test escrow");

    let (status, _, body) = get(build_router(state), "/api/v1/escrows/7").await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["data"]["id"], 7);
    assert_eq!(json["data"]["refunded_amount"], 0);
}

#[tokio::test]
async fn missing_escrows_return_structured_errors() {
    let (status, _, body) = get(build_router(test_state()), "/api/v1/escrows/99").await;
    let json: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["status"], "error");
    assert_eq!(json["error"]["code"], "not_found");
}

#[tokio::test]
async fn anchor_quotes_validate_input_and_are_marked_indicative() {
    let state = test_state();

    let (status, _, body) = get(
        build_router(state.clone()),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=NGN&amount=500",
    )
    .await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["quote"]["indicative"], true);
    assert_eq!(json["quote"]["dest_currency"], "NGN");

    let (status, _, body) = get(
        build_router(state.clone()),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=USD&amount=500",
    )
    .await;
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"]["code"], "bad_request");

    let (status, _, _) = get(
        build_router(state),
        "/api/v1/anchors/quote?source_asset=USDC&dest_currency=NGN&amount=-5",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
