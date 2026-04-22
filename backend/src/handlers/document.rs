use crate::{knowledge_graph, AppState};
use aws_sdk_s3::primitives::ByteStream;
use axum::{
    extract::{Multipart, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct UploadQuery {
    pub workspace_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct UploadedDocument {
    pub id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub byte_size: i64,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct UploadResponse {
    pub uploaded_files: usize,
    pub workspace_id: Uuid,
    pub documents: Vec<UploadedDocument>,
}

pub async fn upload_document(
    State(state): State<AppState>,
    Query(query): Query<UploadQuery>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let mut uploaded_files = 0usize;
    let mut documents = Vec::new();

    let workspace_id = match query.workspace_id {
        Some(workspace_id) => workspace_id,
        None => match knowledge_graph::ensure_default_workspace(&state.db).await {
            Ok(workspace_id) => workspace_id,
            Err(error) => {
                eprintln!("Failed to resolve default workspace: {error}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": "Failed to resolve workspace" })),
                )
                    .into_response();
            }
        },
    };

    if let Err(error) = knowledge_graph::seed_workspace_graph(&state.db, workspace_id).await {
        eprintln!("Failed to seed workspace graph: {error}");
    }

    while let Some(field) = multipart.next_field().await.unwrap() {
        let file_name = field.file_name().unwrap_or("unknown").to_string();
        let content_type = field
            .content_type()
            .unwrap_or("application/octet-stream")
            .to_string();

        let data = field.bytes().await.unwrap();
        let byte_size = data.len() as i64;

        println!(
            "Received file: {} (type: {}, length: {} bytes)",
            file_name,
            content_type,
            data.len()
        );

        let file_uuid = Uuid::new_v4();
        let s3_key = format!("{}/{}", workspace_id, file_uuid);

        let body = ByteStream::from(data.to_vec());
        match state
            .s3
            .put_object()
            .bucket("documents")
            .key(&s3_key)
            .body(body)
            .content_type(&content_type)
            .send()
            .await
        {
            Ok(_) => println!("Uploaded {} to MinIO as {}", file_name, s3_key),
            Err(e) => {
                println!("Failed to upload to MinIO: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": "Failed to upload file" })),
                )
                    .into_response();
            }
        }

        let inserted = match sqlx::query_as::<_, (Uuid,)>(
            "INSERT INTO documents (
                workspace_id,
                filename,
                s3_key,
                content_type,
                byte_size,
                status,
                graph_status,
                summary
            ) VALUES ($1, $2, $3, $4, $5, 'pending', 'queued', $6)
            RETURNING id",
        )
        .bind(workspace_id)
        .bind(&file_name)
        .bind(&s3_key)
        .bind(&content_type)
        .bind(byte_size)
        .bind(format!(
            "{} is ready for OCR, entity extraction, and knowledge graph linking.",
            file_name
        ))
        .fetch_one(&state.db)
        .await
        {
            Ok(record) => {
                println!("Inserted document record into DB");
                record.0
            }
            Err(e) => {
                println!("Failed to insert into DB: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": "Database error" })),
                )
                    .into_response();
            }
        };

        if let Err(error) = knowledge_graph::seed_document_graph(
            &state.db,
            workspace_id,
            inserted,
            &file_name,
            &content_type,
            byte_size,
        )
        .await
        {
            eprintln!("Failed to build document graph for {}: {error}", file_name);
            let _ = sqlx::query(
                "UPDATE documents
                SET status = 'error', graph_status = 'failed', updated_at = NOW()
                WHERE id = $1",
            )
            .bind(inserted)
            .execute(&state.db)
            .await;

            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to build knowledge graph for uploaded file" })),
            )
                .into_response();
        }

        uploaded_files += 1;
        documents.push(UploadedDocument {
            id: inserted,
            filename: file_name,
            content_type,
            byte_size,
            status: "completed".to_string(),
        });
    }

    if uploaded_files > 0 {
        (
            StatusCode::OK,
            Json(UploadResponse {
                uploaded_files,
                workspace_id,
                documents,
            }),
        )
            .into_response()
    } else {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "No files uploaded" })),
        )
            .into_response()
    }
}
