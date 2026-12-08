use crate::state::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde_json::json;

pub async fn list_milestones(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> impl IntoResponse {
    match state.store.get_escrow(id).await {
        Some(escrow) => (
            StatusCode::OK,
            Json(json!({ "status": "success", "data": escrow.milestones })),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "status": "error", "message": "Escrow not found" })),
        ),
    }
}
