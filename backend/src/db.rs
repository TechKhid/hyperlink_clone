use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::env;

pub async fn establish_connection() -> PgPool {
    // Default to the docker-compose postgres credentials if not set
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://rag_user:password@localhost:5432/rag_metadata".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("Failed to create PostgreSQL connection pool");

    ensure_schema(&pool).await;
    pool
}

async fn ensure_schema(pool: &PgPool) {
    for schema in [
        include_str!("../migrations/20260421000000_initial_schema.sql"),
        include_str!("../migrations/20260422000000_knowledge_graph.sql"),
    ] {
        for statement in schema
            .split(';')
            .map(str::trim)
            .filter(|statement| !statement.is_empty())
        {
            if let Err(error) = sqlx::query(statement).execute(pool).await {
                let message = error.to_string();
                if message.contains("already exists") || message.contains("duplicate key value") {
                    continue;
                }

                panic!("Failed to apply schema statement `{statement}`: {error}");
            }
        }
    }
}
