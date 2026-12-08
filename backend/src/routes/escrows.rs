use crate::state::AppState;
use crate::store::EscrowModel;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde_json::json;

pub async fn list_escrows(State(state): State<AppState>) -> impl IntoResponse {
    let list = state.store.list_escrows().await;
    Json(json!({
        "status": "success",
        "data": list,
        "count": list.len()
    }))
}

pub async fn get_escrow(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> impl IntoResponse {
    match state.store.get_escrow(id).await {
        Some(escrow) => (
            StatusCode::OK,
            Json(json!({ "status": "success", "data": escrow })),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(
                json!({ "status": "error", "message": format!("Escrow with ID {} not found", id) }),
            ),
        ),
    }
}

pub async fn create_escrow_record(
    State(state): State<AppState>,
    Json(payload): Json<EscrowModel>,
) -> impl IntoResponse {
    let id = payload.id;
    state.store.insert_escrow(payload).await;
    (
        StatusCode::CREATED,
        Json(json!({ "status": "success", "message": "Escrow recorded successfully", "id": id })),
    )
}
