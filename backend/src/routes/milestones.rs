use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::json;

pub async fn list_milestones(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> ApiResult<Json<serde_json::Value>> {
    let escrow = state
        .store
        .get_escrow(id)
        .await
        .ok_or_else(|| ApiError::not_found(format!("escrow {id} not found")))?;

    Ok(Json(json!({
        "status": "success",
        "data": escrow.milestones
    })))
}
