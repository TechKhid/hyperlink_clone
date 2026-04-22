use crate::AppState;
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};

pub async fn list_workspaces(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Query PostgreSQL for list of workspaces
    (StatusCode::OK, Json(vec!["Default Workspace"]))
}
