use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::env;

pub async fn establish_connection() -> PgPool {
    // Default to the docker-compose postgres credentials if not set
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://rag_user:password@localhost:5432/rag_metadata".to_string());

    PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to create PostgreSQL connection pool")
}
