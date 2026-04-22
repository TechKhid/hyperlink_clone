use crate::AppState;
use axum::{extract::{Multipart, State}, http::StatusCode, response::IntoResponse};
use aws_sdk_s3::primitives::ByteStream;
use uuid::Uuid;

pub async fn upload_document(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let mut uploaded_files = 0;

    let workspace_result = sqlx::query!("SELECT id FROM workspaces LIMIT 1")
        .fetch_optional(&state.db)
        .await
        .unwrap_or(None);

    let workspace_id = match workspace_result {
        Some(w) => w.id,
        None => {
            let new_workspace = sqlx::query!("INSERT INTO workspaces (name) VALUES ($1) RETURNING id", "Default Workspace")
                .fetch_one(&state.db)
                .await
                .unwrap();
            new_workspace.id
        }
    };

    while let Some(field) = multipart.next_field().await.unwrap() {
        let file_name = field.file_name().unwrap_or("unknown").to_string();
        let content_type = field.content_type().unwrap_or("application/octet-stream").to_string();

        let data = field.bytes().await.unwrap();

        println!("Received file: {} (type: {}, length: {} bytes)", file_name, content_type, data.len());

        let file_uuid = Uuid::new_v4();
        let s3_key = format!("{}/{}", workspace_id, file_uuid);

        let body = ByteStream::from(data.to_vec());
        match state.s3.put_object()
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
                return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to upload file").into_response();
            }
        }

        match sqlx::query!(
            "INSERT INTO documents (workspace_id, filename, s3_key, status) VALUES ($1, $2, $3, 'pending')",
            workspace_id,
            file_name,
            s3_key
        )
        .execute(&state.db)
        .await
        {
            Ok(_) => println!("Inserted document record into DB"),
            Err(e) => {
                println!("Failed to insert into DB: {}", e);
                return (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response();
            }
        }

        uploaded_files += 1;
    }

    if uploaded_files > 0 {
        (StatusCode::OK, format!("{} files uploaded successfully", uploaded_files)).into_response()
    } else {
        (StatusCode::BAD_REQUEST, "No files uploaded").into_response()
    }
}
