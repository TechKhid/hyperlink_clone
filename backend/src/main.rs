use aws_config::BehaviorVersion;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::Client as S3Client;
use axum::{
    routing::{get, post},
    Router,
};
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};

pub mod db;
pub mod handlers;
pub mod knowledge_graph;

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

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(|| async { "API is healthy!" }))
        .route("/api/upload", post(handlers::document::upload_document))
        .route("/api/workspaces", get(handlers::workspace::list_workspaces))
        .route(
            "/api/workspaces/:workspace_id/overview",
            get(handlers::workspace::workspace_overview),
        )
        .route(
            "/api/workspaces/:workspace_id/graph",
            get(handlers::workspace::workspace_graph),
        )
        .route(
            "/api/workspaces/:workspace_id/query",
            post(handlers::workspace::query_workspace_graph),
        )
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    println!("Listening on port 8000");
    axum::serve(listener, app).await.unwrap();
}
