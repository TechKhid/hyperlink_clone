use crate::{knowledge_graph, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct WorkspaceQueryRequest {
    pub question: String,
}

pub async fn list_workspaces(State(state): State<AppState>) -> impl IntoResponse {
    let workspace_id = match knowledge_graph::ensure_default_workspace(&state.db).await {
        Ok(workspace_id) => workspace_id,
        Err(error) => {
            eprintln!("Failed to ensure workspace: {error}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to load workspaces" })),
            )
                .into_response();
        }
    };

    if let Err(error) = knowledge_graph::seed_workspace_graph(&state.db, workspace_id).await {
        eprintln!("Failed to seed workspace graph: {error}");
    }

    match knowledge_graph::list_workspaces(&state.db).await {
        Ok(workspaces) => (StatusCode::OK, Json(workspaces)).into_response(),
        Err(error) => {
            eprintln!("Failed to load workspaces: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to load workspaces" })),
            )
                .into_response()
        }
    }
}

pub async fn workspace_overview(
    State(state): State<AppState>,
    Path(workspace_id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(error) = knowledge_graph::seed_workspace_graph(&state.db, workspace_id).await {
        eprintln!("Failed to seed workspace graph: {error}");
    }

    match knowledge_graph::workspace_overview(&state.db, workspace_id).await {
        Ok(overview) => (StatusCode::OK, Json(overview)).into_response(),
        Err(error) => {
            eprintln!("Failed to load workspace overview: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to load workspace overview" })),
            )
                .into_response()
        }
    }
}

pub async fn workspace_graph(
    State(state): State<AppState>,
    Path(workspace_id): Path<Uuid>,
) -> impl IntoResponse {
    if let Err(error) = knowledge_graph::seed_workspace_graph(&state.db, workspace_id).await {
        eprintln!("Failed to seed workspace graph: {error}");
    }

    match knowledge_graph::workspace_graph(&state.db, workspace_id).await {
        Ok(graph) => (StatusCode::OK, Json(graph)).into_response(),
        Err(error) => {
            eprintln!("Failed to load workspace graph: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to load workspace graph" })),
            )
                .into_response()
        }
    }
}

pub async fn query_workspace_graph(
    State(state): State<AppState>,
    Path(workspace_id): Path<Uuid>,
    Json(payload): Json<WorkspaceQueryRequest>,
) -> impl IntoResponse {
    if let Err(error) = knowledge_graph::seed_workspace_graph(&state.db, workspace_id).await {
        eprintln!("Failed to seed workspace graph: {error}");
    }

    match knowledge_graph::query_workspace_graph(&state.db, workspace_id, &payload.question).await {
        Ok(answer) => (StatusCode::OK, Json(answer)).into_response(),
        Err(error) => {
            eprintln!("Failed to query workspace graph: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to query workspace graph" })),
            )
                .into_response()
        }
    }
}
