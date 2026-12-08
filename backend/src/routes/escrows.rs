use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::json;

pub async fn list_escrows(State(state): State<AppState>) -> Json<serde_json::Value> {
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
) -> ApiResult<Json<serde_json::Value>> {
    let escrow = state
        .store
        .get_escrow(id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("escrow {id} not found")))?;

    Ok(Json(json!({ "status": "success", "data": escrow })))
}
