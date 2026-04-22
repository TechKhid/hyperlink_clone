use axum::{
    routing::{get, post},
    Router,
};
use aws_config::BehaviorVersion;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::Client as S3Client;
use sqlx::PgPool;

pub mod db;
pub mod handlers;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub s3: S3Client,
}

#[tokio::main]
async fn main() {
    println!("Starting RAG Knowledge Graph Backend...");

    let pool = db::establish_connection().await;
    println!("Connected to PostgreSQL.");

    // MinIO Setup
    let s3_config = aws_config::defaults(BehaviorVersion::latest())
        .endpoint_url("http://127.0.0.1:9000")
        .region(Region::new("us-east-1"))
        .credentials_provider(Credentials::new(
            "minioadmin",
            "minioadmin",
            None,
            None,
            "Static",
        ))
        .load()
        .await;
    let s3_client = S3Client::new(&s3_config);
    println!("Configured MinIO client.");

    // Ensure documents bucket exists
    let bucket_name = "documents";
    let _ = s3_client.create_bucket().bucket(bucket_name).send().await;

    let state = AppState {
        db: pool,
        s3: s3_client,
    };

    let app = Router::new()
        .route("/health", get(|| async { "API is healthy!" }))
        .route("/api/upload", post(handlers::document::upload_document))
        .route("/api/workspaces", get(handlers::workspace::list_workspaces))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    println!("Listening on port 8000");
    axum::serve(listener, app).await.unwrap();
}
