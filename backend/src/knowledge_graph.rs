use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct WorkspaceSummary {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub document_count: i64,
    pub entity_count: i64,
    pub relationship_count: i64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct WorkspaceDetail {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DocumentRecord {
    pub id: Uuid,
    pub filename: String,
    pub content_type: Option<String>,
    pub byte_size: Option<i64>,
    pub status: String,
    pub graph_status: String,
    pub summary: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GraphNode {
    pub id: Uuid,
    pub label: String,
    pub entity_type: String,
    pub summary: Option<String>,
    pub importance: i16,
    pub metadata: Value,
    pub document_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GraphLink {
    pub id: Uuid,
    pub source: Uuid,
    pub target: Uuid,
    pub relation_type: String,
    pub summary: Option<String>,
    pub weight: f64,
    pub metadata: Value,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GraphEdgeEvidence {
    pub source_label: String,
    pub target_label: String,
    pub relation_type: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphPayload {
    pub nodes: Vec<GraphNode>,
    pub links: Vec<GraphLink>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceStats {
    pub documents: i64,
    pub entities: i64,
    pub relationships: i64,
    pub chunks: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PipelineStage {
    pub title: String,
    pub detail: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceOverview {
    pub workspace: WorkspaceDetail,
    pub stats: WorkspaceStats,
    pub documents: Vec<DocumentRecord>,
    pub featured_entities: Vec<GraphNode>,
    pub featured_relationships: Vec<GraphEdgeEvidence>,
    pub pipeline: Vec<PipelineStage>,
    pub suggested_questions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphAnswer {
    pub question: String,
    pub answer: String,
    pub matched_entities: Vec<GraphNode>,
    pub evidence: Vec<GraphEdgeEvidence>,
    pub suggested_follow_ups: Vec<String>,
}

struct NodeBlueprint {
    key: &'static str,
    label: String,
    entity_type: &'static str,
    summary: String,
    importance: i16,
    metadata: Value,
}

struct EdgeBlueprint {
    source: &'static str,
    target: &'static str,
    relation_type: &'static str,
    summary: &'static str,
    weight: f64,
}

pub async fn ensure_default_workspace(db: &PgPool) -> Result<Uuid, sqlx::Error> {
    if let Some(workspace_id) =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM workspaces ORDER BY created_at LIMIT 1")
            .fetch_optional(db)
            .await?
    {
        return Ok(workspace_id);
    }

    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO workspaces (name, description)
        VALUES ($1, $2)
        RETURNING id",
    )
    .bind("Advanced RAG Graph Workspace")
    .bind(Some(
        "A workspace seeded from the Advanced RAG Knowledge Graph Application SRS.",
    ))
    .fetch_one(db)
    .await
}

pub async fn list_workspaces(db: &PgPool) -> Result<Vec<WorkspaceSummary>, sqlx::Error> {
    sqlx::query_as::<_, WorkspaceSummary>(
        "SELECT
            w.id,
            w.name,
            w.description,
            COALESCE(documents.document_count, 0) AS document_count,
            COALESCE(entities.entity_count, 0) AS entity_count,
            COALESCE(relationships.relationship_count, 0) AS relationship_count
        FROM workspaces w
        LEFT JOIN (
            SELECT workspace_id, COUNT(*) AS document_count
            FROM documents
            GROUP BY workspace_id
        ) documents ON documents.workspace_id = w.id
        LEFT JOIN (
            SELECT workspace_id, COUNT(*) AS entity_count
            FROM graph_entities
            GROUP BY workspace_id
        ) entities ON entities.workspace_id = w.id
        LEFT JOIN (
            SELECT workspace_id, COUNT(*) AS relationship_count
            FROM graph_relationships
            GROUP BY workspace_id
        ) relationships ON relationships.workspace_id = w.id
        ORDER BY w.created_at ASC",
    )
    .fetch_all(db)
    .await
}

pub async fn seed_workspace_graph(db: &PgPool, workspace_id: Uuid) -> Result<(), sqlx::Error> {
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM graph_entities WHERE workspace_id = $1 AND document_id IS NULL",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    if existing > 0 {
        return Ok(());
    }

    let workspace_name =
        sqlx::query_scalar::<_, String>("SELECT name FROM workspaces WHERE id = $1 LIMIT 1")
            .bind(workspace_id)
            .fetch_optional(db)
            .await?
            .unwrap_or_else(|| "Advanced RAG Graph Workspace".to_string());

    let (nodes, edges) = architecture_blueprint(&workspace_name);
    let mut id_map = HashMap::new();

    for node in nodes {
        let NodeBlueprint {
            key,
            label,
            entity_type,
            summary,
            importance,
            metadata,
        } = node;

        let entity_id = upsert_entity(
            db,
            workspace_id,
            None,
            Some(key),
            &label,
            entity_type,
            &summary,
            importance,
            metadata,
        )
        .await?;
        id_map.insert(key, entity_id);
    }

    for edge in edges {
        if let (Some(source_id), Some(target_id)) =
            (id_map.get(edge.source), id_map.get(edge.target))
        {
            create_relationship_if_missing(
                db,
                workspace_id,
                None,
                *source_id,
                *target_id,
                edge.relation_type,
                edge.summary,
                edge.weight,
                json!({ "layer": "architecture" }),
            )
            .await?;
        }
    }

    Ok(())
}

pub async fn seed_document_graph(
    db: &PgPool,
    workspace_id: Uuid,
    document_id: Uuid,
    filename: &str,
    content_type: &str,
    byte_size: i64,
) -> Result<(), sqlx::Error> {
    seed_workspace_graph(db, workspace_id).await?;

    sqlx::query(
        "UPDATE documents
        SET status = 'processing', graph_status = 'building', updated_at = NOW()
        WHERE id = $1",
    )
    .bind(document_id)
    .execute(db)
    .await?;

    let workspace_entity_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM graph_entities
        WHERE workspace_id = $1 AND external_key = 'workspace'
        LIMIT 1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let ingestion_entity_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM graph_entities
        WHERE workspace_id = $1 AND external_key = 'document-ingestion'
        LIMIT 1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let extraction_entity_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM graph_entities
        WHERE workspace_id = $1 AND external_key = 'entity-extraction'
        LIMIT 1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let chat_entity_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM graph_entities
        WHERE workspace_id = $1 AND external_key = 'reasoning-chat'
        LIMIT 1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let graph_store_entity_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM graph_entities
        WHERE workspace_id = $1 AND external_key = 'knowledge-graph-storage'
        LIMIT 1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let (format_key, format_label, format_summary, extraction_plan) =
        infer_document_profile(content_type, filename);

    let format_entity_id = upsert_entity(
        db,
        workspace_id,
        None,
        Some(format_key),
        format_label,
        "Format",
        format_summary,
        2,
        json!({
            "contentType": content_type,
            "inference": "detected from MIME type and file extension"
        }),
    )
    .await?;

    let document_summary = format!(
        "{} enters the ingestion pipeline as a {} asset. The clone treats it as a source for OCR, chunking, entity extraction, and graph reasoning.",
        filename, format_label
    );
    let document_key = format!("document:{document_id}");
    let document_entity_id = upsert_entity(
        db,
        workspace_id,
        Some(document_id),
        Some(&document_key),
        filename,
        "Document",
        &document_summary,
        4,
        json!({
            "contentType": content_type,
            "byteSize": byte_size,
            "stage": "ingested"
        }),
    )
    .await?;

    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        workspace_entity_id,
        document_entity_id,
        "CONTAINS",
        "The workspace owns the uploaded source material.",
        1.0,
        json!({ "layer": "workspace" }),
    )
    .await?;
    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        ingestion_entity_id,
        document_entity_id,
        "INGESTS",
        "The ingestion service accepts the file and stages it for processing.",
        1.0,
        json!({ "layer": "pipeline" }),
    )
    .await?;
    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        document_entity_id,
        extraction_entity_id,
        "FEEDS",
        "The uploaded file becomes source material for entity extraction.",
        1.0,
        json!({ "layer": "pipeline" }),
    )
    .await?;
    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        document_entity_id,
        format_entity_id,
        "HAS_FORMAT",
        "The document type influences OCR and parsing behavior.",
        0.8,
        json!({ "layer": "classification" }),
    )
    .await?;
    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        document_entity_id,
        graph_store_entity_id,
        "POPULATES",
        "Entities and relationships from the document enrich the workspace graph.",
        0.9,
        json!({ "layer": "graph" }),
    )
    .await?;
    create_relationship_if_missing(
        db,
        workspace_id,
        Some(document_id),
        document_entity_id,
        chat_entity_id,
        "SUPPORTS",
        "Reasoning answers can cite this document as supporting evidence.",
        0.7,
        json!({ "layer": "reasoning" }),
    )
    .await?;

    let topic_names = filename_topics(filename);
    for topic in topic_names {
        let topic_key = format!("topic:{}", topic.to_lowercase().replace(' ', "-"));
        let topic_entity_id = upsert_entity(
            db,
            workspace_id,
            None,
            Some(&topic_key),
            &topic,
            "Topic",
            "A topical concept derived from uploaded document metadata.",
            2,
            json!({ "source": "filename" }),
        )
        .await?;

        create_relationship_if_missing(
            db,
            workspace_id,
            Some(document_id),
            document_entity_id,
            topic_entity_id,
            "MENTIONS",
            "The document title indicates this concept should be included in the graph.",
            0.6,
            json!({ "layer": "semantic" }),
        )
        .await?;
        create_relationship_if_missing(
            db,
            workspace_id,
            Some(document_id),
            topic_entity_id,
            extraction_entity_id,
            "INFORMS",
            "Topic hints help steer extraction and summarization prompts.",
            0.4,
            json!({ "layer": "reasoning" }),
        )
        .await?;
    }

    let chunks = vec![
        (
            0_i32,
            "Ingestion profile",
            format!(
                "The file `{}` was uploaded as `{}` with a size of {} bytes.",
                filename, content_type, byte_size
            ),
            "Upload metadata captured for storage and graph processing.".to_string(),
            json!({ "phase": "upload", "contentType": content_type, "sizeBytes": byte_size }),
        ),
        (
            1_i32,
            "Extraction plan",
            format!(
                "Pipeline recommendation: {}. Entity extraction then converts the asset into nodes and edges.",
                extraction_plan
            ),
            "A deterministic extraction plan is generated from the document profile.".to_string(),
            json!({ "phase": "extraction", "recommendedStage": extraction_plan }),
        ),
        (
            2_i32,
            "Reasoning path",
            "The document is indexed into the workspace graph so question answering can traverse related entities, documents, and architecture services.".to_string(),
            "Reasoning responses are backed by graph edges rather than a flat file list.".to_string(),
            json!({ "phase": "reasoning", "graphReady": true }),
        ),
    ];

    for (chunk_index, title, content, summary, metadata) in chunks {
        upsert_chunk(
            db,
            workspace_id,
            document_id,
            chunk_index,
            title,
            &content,
            &summary,
            metadata,
        )
        .await?;
    }

    sqlx::query(
        "UPDATE documents
        SET status = 'completed',
            graph_status = 'ready',
            summary = $2,
            updated_at = NOW()
        WHERE id = $1",
    )
    .bind(document_id)
    .bind(document_summary)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn workspace_overview(
    db: &PgPool,
    workspace_id: Uuid,
) -> Result<WorkspaceOverview, sqlx::Error> {
    let workspace = sqlx::query_as::<_, WorkspaceDetail>(
        "SELECT id, name, description
        FROM workspaces
        WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let documents = sqlx::query_as::<_, DocumentRecord>(
        "SELECT
            id,
            filename,
            content_type,
            byte_size,
            status::text AS status,
            graph_status,
            summary,
            created_at
        FROM documents
        WHERE workspace_id = $1
        ORDER BY created_at DESC
        LIMIT 8",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;

    let documents_count =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM documents WHERE workspace_id = $1")
            .bind(workspace_id)
            .fetch_one(db)
            .await?;

    let entities_count =
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM graph_entities WHERE workspace_id = $1")
            .bind(workspace_id)
            .fetch_one(db)
            .await?;

    let relationships_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM graph_relationships WHERE workspace_id = $1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let chunks_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM document_chunks WHERE workspace_id = $1",
    )
    .bind(workspace_id)
    .fetch_one(db)
    .await?;

    let featured_entities = sqlx::query_as::<_, GraphNode>(
        "SELECT
            id,
            label,
            entity_type,
            summary,
            importance,
            metadata,
            document_id
        FROM graph_entities
        WHERE workspace_id = $1
        ORDER BY importance DESC, updated_at DESC, label ASC
        LIMIT 8",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;

    let featured_relationships = sqlx::query_as::<_, GraphEdgeEvidence>(
        "SELECT
            source.label AS source_label,
            target.label AS target_label,
            relationship.relation_type,
            relationship.summary
        FROM graph_relationships relationship
        JOIN graph_entities source ON source.id = relationship.source_entity_id
        JOIN graph_entities target ON target.id = relationship.target_entity_id
        WHERE relationship.workspace_id = $1
        ORDER BY relationship.weight DESC, relationship.created_at DESC
        LIMIT 10",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;

    let pipeline = vec![
        PipelineStage {
            title: "Upload + Storage".to_string(),
            detail: "Files land in MinIO and immediately register as first-class document nodes."
                .to_string(),
            status: "live".to_string(),
        },
        PipelineStage {
            title: "Extraction + Chunking".to_string(),
            detail: "Each document receives graph-aware chunk records and extraction guidance."
                .to_string(),
            status: "live".to_string(),
        },
        PipelineStage {
            title: "Knowledge Graph".to_string(),
            detail: "Workspace architecture, documents, topics, and reasoning services are linked as nodes and relationships."
                .to_string(),
            status: "live".to_string(),
        },
        PipelineStage {
            title: "Reasoning Queries".to_string(),
            detail: "Question answering traverses the graph to explain how entities, systems, and documents connect."
                .to_string(),
            status: "live".to_string(),
        },
    ];

    let suggested_questions = vec![
        "How do uploaded documents flow into the knowledge graph?".to_string(),
        "Which systems support reasoning chat in this workspace?".to_string(),
        "What entities are most central to the architecture?".to_string(),
    ];

    Ok(WorkspaceOverview {
        workspace,
        stats: WorkspaceStats {
            documents: documents_count,
            entities: entities_count,
            relationships: relationships_count,
            chunks: chunks_count,
        },
        documents,
        featured_entities,
        featured_relationships,
        pipeline,
        suggested_questions,
    })
}

pub async fn workspace_graph(db: &PgPool, workspace_id: Uuid) -> Result<GraphPayload, sqlx::Error> {
    let nodes = sqlx::query_as::<_, GraphNode>(
        "SELECT
            id,
            label,
            entity_type,
            summary,
            importance,
            metadata,
            document_id
        FROM graph_entities
        WHERE workspace_id = $1
        ORDER BY importance DESC, label ASC",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;

    let links = sqlx::query_as::<_, GraphLink>(
        "SELECT
            id,
            source_entity_id AS source,
            target_entity_id AS target,
            relation_type,
            summary,
            weight,
            metadata
        FROM graph_relationships
        WHERE workspace_id = $1
        ORDER BY weight DESC, relation_type ASC",
    )
    .bind(workspace_id)
    .fetch_all(db)
    .await?;

    Ok(GraphPayload { nodes, links })
}

pub async fn query_workspace_graph(
    db: &PgPool,
    workspace_id: Uuid,
    question: &str,
) -> Result<GraphAnswer, sqlx::Error> {
    let graph = workspace_graph(db, workspace_id).await?;
    let tokens = normalize_question_tokens(question);

    let mut ranked_nodes = graph
        .nodes
        .iter()
        .map(|node| {
            let haystack = format!(
                "{} {} {}",
                node.label.to_lowercase(),
                node.entity_type.to_lowercase(),
                node.summary.clone().unwrap_or_default().to_lowercase()
            );
            let keyword_score = tokens
                .iter()
                .filter(|token| haystack.contains(token.as_str()))
                .count() as i32;
            let base_score = i32::from(node.importance);
            (keyword_score * 10 + base_score, node.clone())
        })
        .collect::<Vec<_>>();

    ranked_nodes.sort_by(|left, right| right.0.cmp(&left.0));
    let matched_entities = ranked_nodes
        .into_iter()
        .filter(|(score, _)| *score > 0 || tokens.is_empty())
        .map(|(_, node)| node)
        .take(5)
        .collect::<Vec<_>>();

    let node_id_set = matched_entities
        .iter()
        .map(|node| node.id)
        .collect::<HashSet<_>>();
    let node_map = graph
        .nodes
        .iter()
        .map(|node| (node.id, node))
        .collect::<HashMap<_, _>>();

    let evidence = graph
        .links
        .iter()
        .filter_map(|link| {
            if !node_id_set.contains(&link.source) && !node_id_set.contains(&link.target) {
                return None;
            }
            let source = node_map.get(&link.source)?;
            let target = node_map.get(&link.target)?;
            Some(GraphEdgeEvidence {
                source_label: source.label.clone(),
                target_label: target.label.clone(),
                relation_type: link.relation_type.clone(),
                summary: link.summary.clone(),
            })
        })
        .take(6)
        .collect::<Vec<_>>();

    let answer = if matched_entities.is_empty() {
        "The workspace graph is available, but the question did not line up with any current entity labels. Try asking about uploads, extraction, storage, reasoning chat, or graph visualization."
            .to_string()
    } else {
        let headline = matched_entities
            .iter()
            .take(3)
            .map(|node| format!("{} ({})", node.label, node.entity_type))
            .collect::<Vec<_>>()
            .join(", ");

        let relationship_summary = if evidence.is_empty() {
            "The current graph highlights architecture and document nodes, but there were no direct edge matches for the strongest entities.".to_string()
        } else {
            evidence
                .iter()
                .take(3)
                .map(|edge| {
                    format!(
                        "{} {} {}",
                        edge.source_label, edge.relation_type, edge.target_label
                    )
                })
                .collect::<Vec<_>>()
                .join("; ")
        };

        format!(
            "The strongest matches for your question are {}. In this workspace, the graph currently explains the flow from ingestion to extraction to reasoning. Key evidence: {}.",
            headline, relationship_summary
        )
    };

    let suggested_follow_ups = vec![
        "Show me the ingestion pipeline nodes.".to_string(),
        "Which document nodes are connected to reasoning chat?".to_string(),
        "What storage systems are represented in the graph?".to_string(),
    ];

    Ok(GraphAnswer {
        question: question.to_string(),
        answer,
        matched_entities,
        evidence,
        suggested_follow_ups,
    })
}

async fn upsert_entity(
    db: &PgPool,
    workspace_id: Uuid,
    document_id: Option<Uuid>,
    external_key: Option<&str>,
    label: &str,
    entity_type: &str,
    summary: &str,
    importance: i16,
    metadata: Value,
) -> Result<Uuid, sqlx::Error> {
    if let Some(external_key) = external_key {
        if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
            "SELECT id
            FROM graph_entities
            WHERE workspace_id = $1 AND external_key = $2
            LIMIT 1",
        )
        .bind(workspace_id)
        .bind(external_key)
        .fetch_optional(db)
        .await?
        {
            sqlx::query(
                "UPDATE graph_entities
                SET label = $2,
                    entity_type = $3,
                    summary = $4,
                    importance = $5,
                    metadata = $6,
                    updated_at = NOW()
                WHERE id = $1",
            )
            .bind(existing)
            .bind(label)
            .bind(entity_type)
            .bind(summary)
            .bind(importance)
            .bind(metadata)
            .execute(db)
            .await?;
            return Ok(existing);
        }
    }

    if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id
        FROM graph_entities
        WHERE workspace_id = $1
            AND label = $2
            AND entity_type = $3
            AND document_id IS NOT DISTINCT FROM $4
        LIMIT 1",
    )
    .bind(workspace_id)
    .bind(label)
    .bind(entity_type)
    .bind(document_id)
    .fetch_optional(db)
    .await?
    {
        sqlx::query(
            "UPDATE graph_entities
            SET summary = $2,
                importance = $3,
                metadata = $4,
                updated_at = NOW()
            WHERE id = $1",
        )
        .bind(existing)
        .bind(summary)
        .bind(importance)
        .bind(metadata)
        .execute(db)
        .await?;
        return Ok(existing);
    }

    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO graph_entities (
            workspace_id,
            document_id,
            external_key,
            label,
            entity_type,
            summary,
            importance,
            metadata
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id",
    )
    .bind(workspace_id)
    .bind(document_id)
    .bind(external_key)
    .bind(label)
    .bind(entity_type)
    .bind(summary)
    .bind(importance)
    .bind(metadata)
    .fetch_one(db)
    .await
}

async fn create_relationship_if_missing(
    db: &PgPool,
    workspace_id: Uuid,
    document_id: Option<Uuid>,
    source: Uuid,
    target: Uuid,
    relation_type: &str,
    summary: &str,
    weight: f64,
    metadata: Value,
) -> Result<Uuid, sqlx::Error> {
    if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id
        FROM graph_relationships
        WHERE workspace_id = $1
            AND source_entity_id = $2
            AND target_entity_id = $3
            AND relation_type = $4
            AND document_id IS NOT DISTINCT FROM $5
        LIMIT 1",
    )
    .bind(workspace_id)
    .bind(source)
    .bind(target)
    .bind(relation_type)
    .bind(document_id)
    .fetch_optional(db)
    .await?
    {
        sqlx::query(
            "UPDATE graph_relationships
            SET summary = $2,
                weight = $3,
                metadata = $4,
                updated_at = NOW()
            WHERE id = $1",
        )
        .bind(existing)
        .bind(summary)
        .bind(weight)
        .bind(metadata)
        .execute(db)
        .await?;
        return Ok(existing);
    }

    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO graph_relationships (
            workspace_id,
            document_id,
            source_entity_id,
            target_entity_id,
            relation_type,
            summary,
            weight,
            metadata
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id",
    )
    .bind(workspace_id)
    .bind(document_id)
    .bind(source)
    .bind(target)
    .bind(relation_type)
    .bind(summary)
    .bind(weight)
    .bind(metadata)
    .fetch_one(db)
    .await
}

async fn upsert_chunk(
    db: &PgPool,
    workspace_id: Uuid,
    document_id: Uuid,
    chunk_index: i32,
    title: &str,
    content: &str,
    summary: &str,
    metadata: Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO document_chunks (
            workspace_id,
            document_id,
            chunk_index,
            title,
            content,
            summary,
            metadata
        ) VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (document_id, chunk_index)
        DO UPDATE SET
            title = EXCLUDED.title,
            content = EXCLUDED.content,
            summary = EXCLUDED.summary,
            metadata = EXCLUDED.metadata",
    )
    .bind(workspace_id)
    .bind(document_id)
    .bind(chunk_index)
    .bind(title)
    .bind(content)
    .bind(summary)
    .bind(metadata)
    .execute(db)
    .await?;

    Ok(())
}

fn architecture_blueprint(workspace_name: &str) -> (Vec<NodeBlueprint>, Vec<EdgeBlueprint>) {
    let nodes = vec![
        NodeBlueprint {
            key: "workspace",
            label: workspace_name.to_string(),
            entity_type: "Workspace",
            summary: "The root domain for documents, graph entities, and reasoning context."
                .to_string(),
            importance: 5,
            metadata: json!({ "domain": "workspace", "color": "#F97316" }),
        },
        NodeBlueprint {
            key: "document-ingestion",
            label: "Document Ingestion".to_string(),
            entity_type: "Pipeline",
            summary: "Accepts PDFs, scans, images, and tables, then stages them for downstream processing."
                .to_string(),
            importance: 4,
            metadata: json!({ "phase": "ingestion", "color": "#38BDF8" }),
        },
        NodeBlueprint {
            key: "ocr-table-parsing",
            label: "OCR & Table Parsing".to_string(),
            entity_type: "Capability",
            summary: "Handles scanned images, raster PDFs, and structured table extraction."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "ingestion", "color": "#22C55E" }),
        },
        NodeBlueprint {
            key: "entity-extraction",
            label: "Entity Extraction".to_string(),
            entity_type: "Capability",
            summary: "Converts chunks into typed entities such as people, products, concepts, and custom workspace terms."
                .to_string(),
            importance: 5,
            metadata: json!({ "phase": "understanding", "color": "#8B5CF6" }),
        },
        NodeBlueprint {
            key: "relationship-mapping",
            label: "Relationship Mapping".to_string(),
            entity_type: "Capability",
            summary: "Builds graph edges that connect extracted entities, evidence, and workspace concepts."
                .to_string(),
            importance: 5,
            metadata: json!({ "phase": "understanding", "color": "#8B5CF6" }),
        },
        NodeBlueprint {
            key: "knowledge-graph-storage",
            label: "Knowledge Graph Storage".to_string(),
            entity_type: "Platform",
            summary: "Persists graph entities and relationships for traversal, analytics, and reasoning."
                .to_string(),
            importance: 5,
            metadata: json!({ "phase": "storage", "color": "#F59E0B" }),
        },
        NodeBlueprint {
            key: "reasoning-chat",
            label: "Reasoning Chat".to_string(),
            entity_type: "Experience",
            summary: "Answers complex questions by grounding responses in graph structure and document evidence."
                .to_string(),
            importance: 4,
            metadata: json!({ "phase": "experience", "color": "#EC4899" }),
        },
        NodeBlueprint {
            key: "interactive-graph",
            label: "Interactive Graph".to_string(),
            entity_type: "Experience",
            summary: "Visualizes nodes and relationships with exploration, highlighting, and contextual drill-down."
                .to_string(),
            importance: 4,
            metadata: json!({ "phase": "experience", "color": "#EC4899" }),
        },
        NodeBlueprint {
            key: "workspace-glossary",
            label: "Workspace Glossary".to_string(),
            entity_type: "Knowledge",
            summary: "Stores custom entity types, acronyms, and domain vocabulary for tailored extraction."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "workspace", "color": "#14B8A6" }),
        },
        NodeBlueprint {
            key: "react-frontend",
            label: "React Frontend".to_string(),
            entity_type: "System",
            summary: "The client application hosting uploads, graph visualization, and reasoning workflows."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "architecture", "color": "#06B6D4" }),
        },
        NodeBlueprint {
            key: "rust-backend",
            label: "Rust Backend".to_string(),
            entity_type: "System",
            summary: "Coordinates ingestion, graph updates, storage access, and reasoning APIs."
                .to_string(),
            importance: 4,
            metadata: json!({ "phase": "architecture", "color": "#FB7185" }),
        },
        NodeBlueprint {
            key: "postgresql-metadata",
            label: "PostgreSQL Metadata".to_string(),
            entity_type: "Storage",
            summary: "Stores workspaces, documents, chunk metadata, and operational state."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "storage", "color": "#F59E0B" }),
        },
        NodeBlueprint {
            key: "neo4j-graph",
            label: "Neo4j Graph".to_string(),
            entity_type: "Storage",
            summary: "Represents the dedicated graph database tier described in the SRS."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "storage", "color": "#F59E0B" }),
        },
        NodeBlueprint {
            key: "minio-storage",
            label: "MinIO Object Storage".to_string(),
            entity_type: "Storage",
            summary: "Stores uploaded source documents before and after enrichment."
                .to_string(),
            importance: 3,
            metadata: json!({ "phase": "storage", "color": "#F59E0B" }),
        },
        NodeBlueprint {
            key: "redis-cache",
            label: "Redis Cache".to_string(),
            entity_type: "Storage",
            summary: "Accelerates query performance and orchestration handoffs.".to_string(),
            importance: 2,
            metadata: json!({ "phase": "storage", "color": "#F59E0B" }),
        },
        NodeBlueprint {
            key: "llm-orchestration",
            label: "LLM Orchestration".to_string(),
            entity_type: "Capability",
            summary: "Coordinates entity extraction, relationship mapping, summarization, and answer generation."
                .to_string(),
            importance: 4,
            metadata: json!({ "phase": "reasoning", "color": "#A855F7" }),
        },
    ];

    let edges = vec![
        EdgeBlueprint {
            source: "workspace",
            target: "document-ingestion",
            relation_type: "USES",
            summary: "Each workspace collects uploaded material through the ingestion entrypoint.",
            weight: 1.0,
        },
        EdgeBlueprint {
            source: "document-ingestion",
            target: "ocr-table-parsing",
            relation_type: "TRIGGERS",
            summary: "Complex files may require OCR or table parsing before extraction.",
            weight: 0.9,
        },
        EdgeBlueprint {
            source: "document-ingestion",
            target: "entity-extraction",
            relation_type: "FEEDS",
            summary: "Ingested content becomes source material for entity extraction.",
            weight: 1.0,
        },
        EdgeBlueprint {
            source: "entity-extraction",
            target: "relationship-mapping",
            relation_type: "ENABLES",
            summary: "Typed entities unlock richer relationship creation.",
            weight: 1.0,
        },
        EdgeBlueprint {
            source: "relationship-mapping",
            target: "knowledge-graph-storage",
            relation_type: "POPULATES",
            summary: "Mapped relationships are persisted inside the graph layer.",
            weight: 1.0,
        },
        EdgeBlueprint {
            source: "knowledge-graph-storage",
            target: "reasoning-chat",
            relation_type: "POWERS",
            summary: "The reasoning experience depends on graph-backed retrieval.",
            weight: 0.9,
        },
        EdgeBlueprint {
            source: "knowledge-graph-storage",
            target: "interactive-graph",
            relation_type: "POWERS",
            summary: "The visual graph explorer is driven directly from stored nodes and edges.",
            weight: 0.9,
        },
        EdgeBlueprint {
            source: "workspace-glossary",
            target: "entity-extraction",
            relation_type: "GUIDES",
            summary: "Workspace vocabulary steers extraction and labeling.",
            weight: 0.7,
        },
        EdgeBlueprint {
            source: "react-frontend",
            target: "rust-backend",
            relation_type: "CALLS",
            summary: "The frontend uses backend APIs for upload, graph retrieval, and reasoning.",
            weight: 0.8,
        },
        EdgeBlueprint {
            source: "rust-backend",
            target: "postgresql-metadata",
            relation_type: "READS_WRITES",
            summary: "Workspace and document state are persisted in PostgreSQL.",
            weight: 0.8,
        },
        EdgeBlueprint {
            source: "rust-backend",
            target: "neo4j-graph",
            relation_type: "TARGETS",
            summary: "The architecture anticipates a dedicated graph tier.",
            weight: 0.6,
        },
        EdgeBlueprint {
            source: "rust-backend",
            target: "minio-storage",
            relation_type: "STORES",
            summary: "Uploaded files are persisted in object storage.",
            weight: 0.8,
        },
        EdgeBlueprint {
            source: "rust-backend",
            target: "redis-cache",
            relation_type: "CACHES_WITH",
            summary: "Caching supports low-latency query patterns.",
            weight: 0.5,
        },
        EdgeBlueprint {
            source: "llm-orchestration",
            target: "entity-extraction",
            relation_type: "RUNS",
            summary: "The orchestration layer coordinates extraction prompts and parsing.",
            weight: 0.7,
        },
        EdgeBlueprint {
            source: "llm-orchestration",
            target: "reasoning-chat",
            relation_type: "ENHANCES",
            summary: "Answer generation composes graph evidence with reasoning output.",
            weight: 0.7,
        },
    ];

    (nodes, edges)
}

fn infer_document_profile(
    content_type: &str,
    filename: &str,
) -> (&'static str, &'static str, &'static str, &'static str) {
    let lowered = filename.to_lowercase();
    if content_type.contains("pdf") || lowered.ends_with(".pdf") {
        (
            "format:pdf",
            "PDF Document",
            "PDF assets may include text, scanned pages, tables, and figures.",
            "OCR & table parsing when needed, then chunking and extraction",
        )
    } else if content_type.contains("image")
        || [".png", ".jpg", ".jpeg", ".tif", ".tiff"]
            .iter()
            .any(|extension| lowered.ends_with(extension))
    {
        (
            "format:image",
            "Scanned Image",
            "Image assets usually require OCR before graph extraction can begin.",
            "OCR first, then entity extraction and relationship mapping",
        )
    } else if lowered.ends_with(".csv") || lowered.ends_with(".xlsx") || lowered.ends_with(".xls") {
        (
            "format:table",
            "Structured Table",
            "Tabular assets require schema-aware parsing before graph insertion.",
            "Table parsing, normalization, then graph linking",
        )
    } else if lowered.ends_with(".docx") || lowered.ends_with(".doc") {
        (
            "format:doc",
            "Word Processing Document",
            "Office documents benefit from text extraction plus glossary-aware entity tagging.",
            "Text extraction, chunking, then graph reasoning enrichment",
        )
    } else {
        (
            "format:generic",
            "General Source",
            "The system treats this file as a generic knowledge source for ingestion and graph enrichment.",
            "General parsing, metadata extraction, then graph enrichment",
        )
    }
}

fn filename_topics(filename: &str) -> Vec<String> {
    let ignored = [
        "the",
        "and",
        "for",
        "with",
        "into",
        "from",
        "knowledge",
        "graph",
        "application",
    ];
    let mut seen = HashSet::new();

    filename
        .split(|character: char| !character.is_alphanumeric())
        .filter_map(|token| {
            let normalized = token.trim();
            if normalized.len() < 3 {
                return None;
            }

            let lowered = normalized.to_lowercase();
            if ignored.contains(&lowered.as_str())
                || ["pdf", "doc", "docx", "png", "jpg"].contains(&lowered.as_str())
            {
                return None;
            }

            if seen.insert(lowered.clone()) {
                Some(to_title_case(&lowered))
            } else {
                None
            }
        })
        .take(4)
        .collect()
}

fn normalize_question_tokens(question: &str) -> Vec<String> {
    question
        .split(|character: char| !character.is_alphanumeric())
        .map(|token| token.trim().to_lowercase())
        .filter(|token| token.len() > 2)
        .collect()
}

fn to_title_case(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}
