import React, { startTransition, useDeferredValue, useEffect, useState } from 'react';
import axios from 'axios';
import {
  DatabaseOutlined,
  DeploymentUnitOutlined,
  FileSearchOutlined,
  NodeIndexOutlined,
  SearchOutlined,
} from '@ant-design/icons';
import {
  Button,
  Card,
  Empty,
  Input,
  Layout,
  List,
  Space,
  Spin,
  Tag,
  Typography,
} from 'antd';
import { UploadArea } from './components/UploadArea';

const { Header, Content } = Layout;
const { Title, Paragraph, Text } = Typography;

interface WorkspaceSummary {
  id: string;
  name: string;
  description?: string | null;
  document_count: number;
  entity_count: number;
  relationship_count: number;
}

interface DocumentRecord {
  id: string;
  filename: string;
  content_type?: string | null;
  byte_size?: number | null;
  status: string;
  graph_status: string;
  summary?: string | null;
  created_at: string;
}

interface GraphNodeRecord {
  id: string;
  label: string;
  entity_type: string;
  summary?: string | null;
  importance: number;
  metadata: Record<string, unknown>;
  document_id?: string | null;
}

interface GraphLinkRecord {
  id: string;
  source: string;
  target: string;
  relation_type: string;
  summary?: string | null;
  weight: number;
  metadata: Record<string, unknown>;
}

interface GraphEvidence {
  source_label: string;
  target_label: string;
  relation_type: string;
  summary?: string | null;
}

interface WorkspaceOverview {
  workspace: {
    id: string;
    name: string;
    description?: string | null;
  };
  stats: {
    documents: number;
    entities: number;
    relationships: number;
    chunks: number;
  };
  documents: DocumentRecord[];
  featured_entities: GraphNodeRecord[];
  featured_relationships: GraphEvidence[];
  pipeline: Array<{
    title: string;
    detail: string;
    status: string;
  }>;
  suggested_questions: string[];
}

interface GraphPayload {
  nodes: GraphNodeRecord[];
  links: GraphLinkRecord[];
}

interface GraphAnswer {
  question: string;
  answer: string;
  matched_entities: GraphNodeRecord[];
  evidence: GraphEvidence[];
  suggested_follow_ups: string[];
}

interface PositionedNode extends GraphNodeRecord {
  x: number;
  y: number;
  radius: number;
  color: string;
}

const GRAPH_CANVAS = { width: 1140, height: 680 };

const ENTITY_COLORS: Record<string, string> = {
  Workspace: '#ff8a3d',
  Pipeline: '#35c4ff',
  Capability: '#a855f7',
  Platform: '#f4b63f',
  Experience: '#f65c96',
  Knowledge: '#2dd4bf',
  System: '#fb7185',
  Storage: '#f6c453',
  Document: '#38bdf8',
  Topic: '#14b8a6',
  Format: '#94a3b8',
};

const statCards = [
  {
    key: 'documents',
    label: 'Documents',
    icon: <FileSearchOutlined />,
    accent: 'orange',
  },
  {
    key: 'entities',
    label: 'Entities',
    icon: <NodeIndexOutlined />,
    accent: 'blue',
  },
  {
    key: 'relationships',
    label: 'Relationships',
    icon: <DeploymentUnitOutlined />,
    accent: 'pink',
  },
  {
    key: 'chunks',
    label: 'Chunks',
    icon: <DatabaseOutlined />,
    accent: 'green',
  },
];

function layoutNodes(nodes: GraphNodeRecord[]): PositionedNode[] {
  const grouped = new Map<string, GraphNodeRecord[]>();
  const anchors: Record<
    string,
    { x: number; y: number; radiusX: number; radiusY: number; startAngle: number }
  > = {
    Workspace: { x: 560, y: 340, radiusX: 0, radiusY: 0, startAngle: 0 },
    Pipeline: { x: 300, y: 160, radiusX: 130, radiusY: 75, startAngle: 3.3 },
    Capability: { x: 520, y: 120, radiusX: 180, radiusY: 75, startAngle: 3.7 },
    Experience: { x: 865, y: 145, radiusX: 145, radiusY: 75, startAngle: 5.2 },
    Storage: { x: 280, y: 540, radiusX: 150, radiusY: 82, startAngle: 1.7 },
    Platform: { x: 440, y: 550, radiusX: 110, radiusY: 72, startAngle: 1.15 },
    System: { x: 840, y: 525, radiusX: 120, radiusY: 82, startAngle: 0.2 },
    Knowledge: { x: 160, y: 320, radiusX: 90, radiusY: 90, startAngle: 2.9 },
    Document: { x: 900, y: 350, radiusX: 155, radiusY: 125, startAngle: -0.25 },
    Topic: { x: 985, y: 560, radiusX: 110, radiusY: 80, startAngle: 0.8 },
    Format: { x: 990, y: 225, radiusX: 90, radiusY: 60, startAngle: -0.7 },
    default: { x: 580, y: 620, radiusX: 180, radiusY: 40, startAngle: 0 },
  };

  nodes.forEach((node) => {
    const group = grouped.get(node.entity_type) ?? [];
    group.push(node);
    grouped.set(node.entity_type, group);
  });

  const positioned: PositionedNode[] = [];

  grouped.forEach((groupNodes, entityType) => {
    const anchor = anchors[entityType] ?? anchors.default;
    const count = groupNodes.length;

    groupNodes.forEach((node, index) => {
      const angle = count === 1 ? anchor.startAngle : anchor.startAngle + (Math.PI * 2 * index) / count;
      const x = anchor.x + Math.cos(angle) * anchor.radiusX;
      const y = anchor.y + Math.sin(angle) * anchor.radiusY;

      positioned.push({
        ...node,
        x: entityType === 'Workspace' ? anchor.x : x,
        y: entityType === 'Workspace' ? anchor.y : y,
        radius: 18 + node.importance * 3,
        color: ENTITY_COLORS[node.entity_type] ?? '#94a3b8',
      });
    });
  });

  return positioned;
}

function formatBytes(size?: number | null) {
  if (!size) {
    return 'Unknown size';
  }

  if (size < 1024 * 1024) {
    return `${Math.round(size / 1024)} KB`;
  }

  return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}

function formatTimestamp(value: string) {
  return new Date(value).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

const App: React.FC = () => {
  const [workspace, setWorkspace] = useState<WorkspaceSummary | null>(null);
  const [overview, setOverview] = useState<WorkspaceOverview | null>(null);
  const [graph, setGraph] = useState<GraphPayload>({ nodes: [], links: [] });
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [graphSearch, setGraphSearch] = useState('');
  const [reasoningQuestion, setReasoningQuestion] = useState(
    'How do uploaded documents flow into the knowledge graph?',
  );
  const [graphAnswer, setGraphAnswer] = useState<GraphAnswer | null>(null);
  const [loadingWorkspace, setLoadingWorkspace] = useState(true);
  const [askingGraph, setAskingGraph] = useState(false);
  const [zoom, setZoom] = useState(1);
  const deferredSearch = useDeferredValue(graphSearch.trim().toLowerCase());

  useEffect(() => {
    void bootstrapWorkspace();
  }, []);

  async function bootstrapWorkspace() {
    setLoadingWorkspace(true);

    try {
      const workspaceResponse = await axios.get<WorkspaceSummary[]>('/api/workspaces');
      const nextWorkspace = workspaceResponse.data[0] ?? null;

      startTransition(() => {
        setWorkspace(nextWorkspace);
      });

      if (nextWorkspace) {
        await loadWorkspace(nextWorkspace.id);
      }
    } catch (error) {
      console.error('Failed to load workspace', error);
    } finally {
      setLoadingWorkspace(false);
    }
  }

  async function loadWorkspace(workspaceId: string) {
    const [overviewResponse, graphResponse] = await Promise.all([
      axios.get<WorkspaceOverview>(`/api/workspaces/${workspaceId}/overview`),
      axios.get<GraphPayload>(`/api/workspaces/${workspaceId}/graph`),
    ]);

    const nextOverview = overviewResponse.data;
    const nextGraph = graphResponse.data;
    const defaultNode = nextGraph.nodes.find((node) => node.entity_type === 'Workspace') ?? nextGraph.nodes[0];

    startTransition(() => {
      setOverview(nextOverview);
      setGraph(nextGraph);
      setWorkspace((current) =>
        current && current.id === workspaceId
          ? {
              ...current,
              document_count: nextOverview.stats.documents,
              entity_count: nextOverview.stats.entities,
              relationship_count: nextOverview.stats.relationships,
            }
          : current,
      );
      setSelectedNodeId((current) => {
        if (current && nextGraph.nodes.some((node) => node.id === current)) {
          return current;
        }

        return defaultNode?.id ?? null;
      });
      setGraphAnswer(null);
    });
  }

  async function askGraph(questionOverride?: string) {
    if (!workspace) {
      return;
    }

    const nextQuestion = (questionOverride ?? reasoningQuestion).trim();
    if (!nextQuestion) {
      return;
    }

    setAskingGraph(true);

    try {
      const response = await axios.post<GraphAnswer>(`/api/workspaces/${workspace.id}/query`, {
        question: nextQuestion,
      });

      startTransition(() => {
        setReasoningQuestion(nextQuestion);
        setGraphAnswer(response.data);
        if (response.data.matched_entities[0]) {
          setSelectedNodeId(response.data.matched_entities[0].id);
        }
      });
    } catch (error) {
      console.error('Graph query failed', error);
    } finally {
      setAskingGraph(false);
    }
  }

  const visibleNodes = deferredSearch
    ? graph.nodes.filter((node) => {
        const haystack = `${node.label} ${node.entity_type} ${node.summary ?? ''}`.toLowerCase();
        return haystack.includes(deferredSearch);
      })
    : graph.nodes;

  const visibleNodeIds = new Set(visibleNodes.map((node) => node.id));
  const visibleLinks = graph.links.filter(
    (link) => visibleNodeIds.has(link.source) && visibleNodeIds.has(link.target),
  );
  const positionedNodes = layoutNodes(visibleNodes);
  const nodeMap = new Map(positionedNodes.map((node) => [node.id, node]));
  const selectedNode =
    graph.nodes.find((node) => node.id === selectedNodeId) ??
    graphAnswer?.matched_entities[0] ??
    overview?.featured_entities[0] ??
    null;

  const selectedEvidence = graph.links
    .filter((link) => link.source === selectedNode?.id || link.target === selectedNode?.id)
    .map((link) => {
      const sourceLabel = graph.nodes.find((node) => node.id === link.source)?.label ?? 'Unknown';
      const targetLabel = graph.nodes.find((node) => node.id === link.target)?.label ?? 'Unknown';
      return {
        id: link.id,
        sourceLabel,
        targetLabel,
        relationType: link.relation_type,
        summary: link.summary,
      };
    })
    .slice(0, 8);

  const viewWidth = GRAPH_CANVAS.width / zoom;
  const viewHeight = GRAPH_CANVAS.height / zoom;
  const viewBox = `${(GRAPH_CANVAS.width - viewWidth) / 2} ${(GRAPH_CANVAS.height - viewHeight) / 2} ${viewWidth} ${viewHeight}`;

  return (
    <Layout className="app-shell">
      <Header className="app-header">
        <div className="brand-mark">
          <span className="brand-dot" />
          <div>
            <Text className="eyebrow">Hyperlink Clone</Text>
            <Title level={4} className="brand-title">
              Advanced RAG Knowledge Graph Workspace
            </Title>
          </div>
        </div>
        <div className="header-badges">
          <Tag className="header-tag">Rust + Postgres</Tag>
          <Tag className="header-tag">Graph-backed reasoning</Tag>
          <Tag className="header-tag">SRS-driven clone</Tag>
        </div>
      </Header>

      <Content className="app-content">
        <div className="hero-panel">
          <div>
            <Text className="hero-kicker">Imported from the SRS blueprint</Text>
            <Title className="hero-title">
              The clone now models documents, entities, relationships, and reasoning flows as one
              connected workspace.
            </Title>
            <Paragraph className="hero-copy">
              The PDF specification called for upload, OCR-aware ingestion, graph storage, reasoning
              chat, and interactive exploration. This dashboard stitches those pieces together so the
              clone feels like a graph system instead of a plain file uploader.
            </Paragraph>
          </div>

          {workspace && (
            <div className="hero-chip-cloud">
              <Tag className="hero-chip">{workspace.name}</Tag>
              <Tag className="hero-chip">
                {workspace.document_count} source file{workspace.document_count === 1 ? '' : 's'}
              </Tag>
              <Tag className="hero-chip">
                {workspace.entity_count} graph node{workspace.entity_count === 1 ? '' : 's'}
              </Tag>
              <Tag className="hero-chip">
                {workspace.relationship_count} relationship{workspace.relationship_count === 1 ? '' : 's'}
              </Tag>
            </div>
          )}
        </div>

        {loadingWorkspace ? (
          <div className="loading-shell">
            <Spin size="large" />
          </div>
        ) : (
          <div className="dashboard-grid">
            <div className="stats-grid">
              {statCards.map((card) => (
                <Card key={card.key} className={`metric-card metric-${card.accent}`}>
                  <div className="metric-icon">{card.icon}</div>
                  <div>
                    <Text className="metric-label">{card.label}</Text>
                    <Title level={3} className="metric-value">
                      {overview?.stats[card.key as keyof WorkspaceOverview['stats']] ?? 0}
                    </Title>
                  </div>
                </Card>
              ))}
            </div>

            <Card className="panel-card upload-card" bordered={false}>
              <div className="panel-heading">
                <div>
                  <Text className="panel-kicker">Ingestion</Text>
                  <Title level={4} className="panel-title">
                    Upload fresh graph evidence
                  </Title>
                </div>
              </div>
              <UploadArea workspaceId={workspace?.id} onUploaded={() => workspace && void loadWorkspace(workspace.id)} />
            </Card>

            <Card className="panel-card reasoning-card" bordered={false}>
              <div className="panel-heading">
                <div>
                  <Text className="panel-kicker">Reasoning</Text>
                  <Title level={4} className="panel-title">
                    Ask the graph
                  </Title>
                </div>
                <Button type="primary" loading={askingGraph} onClick={() => void askGraph()}>
                  Run query
                </Button>
              </div>

              <Input.TextArea
                className="reasoning-input"
                autoSize={{ minRows: 3, maxRows: 5 }}
                value={reasoningQuestion}
                onChange={(event) => setReasoningQuestion(event.target.value)}
                placeholder="Ask how ingestion, storage, chat, or a specific document fits into the graph."
              />

              <div className="suggested-grid">
                {(graphAnswer?.suggested_follow_ups ?? overview?.suggested_questions ?? []).map((question) => (
                  <button
                    key={question}
                    type="button"
                    className="suggested-question"
                    onClick={() => void askGraph(question)}
                  >
                    {question}
                  </button>
                ))}
              </div>

              {graphAnswer ? (
                <div className="reasoning-answer">
                  <Text className="answer-label">Answer</Text>
                  <Paragraph className="answer-copy">{graphAnswer.answer}</Paragraph>

                  <List
                    className="evidence-list"
                    size="small"
                    dataSource={graphAnswer.evidence}
                    renderItem={(item) => (
                      <List.Item>
                        <div>
                          <Text className="evidence-heading">
                            {item.source_label} {item.relation_type} {item.target_label}
                          </Text>
                          {item.summary && <Paragraph className="evidence-copy">{item.summary}</Paragraph>}
                        </div>
                      </List.Item>
                    )}
                  />
                </div>
              ) : (
                <div className="reasoning-placeholder">
                  <Text>Ask about architecture, uploads, or the path from documents to reasoning chat.</Text>
                </div>
              )}
            </Card>

            <Card className="panel-card graph-card" bordered={false}>
              <div className="panel-heading graph-toolbar">
                <div>
                  <Text className="panel-kicker">Visualization</Text>
                  <Title level={4} className="panel-title">
                    Interactive graph surface
                  </Title>
                </div>

                <Space>
                  <Input
                    className="graph-search"
                    prefix={<SearchOutlined />}
                    value={graphSearch}
                    onChange={(event) => setGraphSearch(event.target.value)}
                    placeholder="Search nodes, systems, topics, or documents"
                  />
                  <Button onClick={() => setZoom((current) => Math.max(1, Number((current - 0.15).toFixed(2))))}>
                    -
                  </Button>
                  <Button onClick={() => setZoom((current) => Math.min(1.8, Number((current + 0.15).toFixed(2))))}>
                    +
                  </Button>
                </Space>
              </div>

              {positionedNodes.length === 0 ? (
                <Empty description="No graph nodes yet" />
              ) : (
                <div className="graph-surface">
                  <svg
                    className="graph-svg"
                    viewBox={viewBox}
                    role="img"
                    aria-label="Knowledge graph visualization"
                  >
                    <defs>
                      <linearGradient id="graphLink" x1="0%" y1="0%" x2="100%" y2="100%">
                        <stop offset="0%" stopColor="#38bdf8" stopOpacity="0.8" />
                        <stop offset="100%" stopColor="#ff8a3d" stopOpacity="0.9" />
                      </linearGradient>
                    </defs>

                    {visibleLinks.map((link) => {
                      const source = nodeMap.get(link.source);
                      const target = nodeMap.get(link.target);
                      if (!source || !target) {
                        return null;
                      }

                      const active = selectedNodeId === link.source || selectedNodeId === link.target;
                      const labelX = (source.x + target.x) / 2;
                      const labelY = (source.y + target.y) / 2;

                      return (
                        <g key={link.id}>
                          <line
                            x1={source.x}
                            y1={source.y}
                            x2={target.x}
                            y2={target.y}
                            stroke="url(#graphLink)"
                            strokeOpacity={active ? 0.95 : 0.24}
                            strokeWidth={active ? 3 : 1.5}
                          />
                          {active && (
                            <text x={labelX} y={labelY - 8} className="edge-label">
                              {link.relation_type}
                            </text>
                          )}
                        </g>
                      );
                    })}

                    {positionedNodes.map((node) => {
                      const active = node.id === selectedNodeId;

                      return (
                        <g
                          key={node.id}
                          className="graph-node"
                          onClick={() => setSelectedNodeId(node.id)}
                          tabIndex={0}
                          role="button"
                          onKeyDown={(event) => {
                            if (event.key === 'Enter' || event.key === ' ') {
                              setSelectedNodeId(node.id);
                            }
                          }}
                        >
                          <circle
                            cx={node.x}
                            cy={node.y}
                            r={node.radius + (active ? 8 : 0)}
                            fill={active ? 'rgba(255, 255, 255, 0.08)' : 'transparent'}
                            stroke={active ? '#f8fafc' : 'transparent'}
                            strokeWidth={active ? 1.25 : 0}
                          />
                          <circle
                            cx={node.x}
                            cy={node.y}
                            r={node.radius}
                            fill={node.color}
                            stroke={active ? '#ffffff' : 'rgba(255,255,255,0.18)'}
                            strokeWidth={active ? 3 : 1}
                          />
                          <text x={node.x} y={node.y + node.radius + 18} className="node-label">
                            {node.label}
                          </text>
                        </g>
                      );
                    })}
                  </svg>
                </div>
              )}
            </Card>

            <Card className="panel-card detail-card" bordered={false}>
              <Text className="panel-kicker">Selected node</Text>
              {selectedNode ? (
                <>
                  <div className="node-header">
                    <Title level={4} className="panel-title">
                      {selectedNode.label}
                    </Title>
                    <Tag className="type-pill">{selectedNode.entity_type}</Tag>
                  </div>
                  <Paragraph className="node-summary">
                    {selectedNode.summary ?? 'This node is available in the graph but does not have a long summary yet.'}
                  </Paragraph>

                  <List
                    className="evidence-list"
                    size="small"
                    locale={{ emptyText: 'No connected edges yet.' }}
                    dataSource={selectedEvidence}
                    renderItem={(item) => (
                      <List.Item>
                        <div>
                          <Text className="evidence-heading">
                            {item.sourceLabel} {item.relationType} {item.targetLabel}
                          </Text>
                          {item.summary && <Paragraph className="evidence-copy">{item.summary}</Paragraph>}
                        </div>
                      </List.Item>
                    )}
                  />
                </>
              ) : (
                <Empty description="Select a graph node to inspect it" />
              )}
            </Card>

            <Card className="panel-card document-card" bordered={false}>
              <div className="panel-heading">
                <div>
                  <Text className="panel-kicker">Sources</Text>
                  <Title level={4} className="panel-title">
                    Recent documents
                  </Title>
                </div>
              </div>

              <List
                className="document-list"
                locale={{ emptyText: 'Upload a file to create document nodes and chunk records.' }}
                dataSource={overview?.documents ?? []}
                renderItem={(item) => (
                  <List.Item>
                    <div className="document-row">
                      <div>
                        <Text className="document-name">{item.filename}</Text>
                        <Paragraph className="document-summary">
                          {item.summary ?? 'Queued for graph enrichment.'}
                        </Paragraph>
                      </div>
                      <div className="document-meta">
                        <Tag className="status-pill">{item.graph_status}</Tag>
                        <Text className="document-subtle">{formatBytes(item.byte_size)}</Text>
                        <Text className="document-subtle">{formatTimestamp(item.created_at)}</Text>
                      </div>
                    </div>
                  </List.Item>
                )}
              />
            </Card>

            <Card className="panel-card pipeline-card" bordered={false}>
              <div className="panel-heading">
                <div>
                  <Text className="panel-kicker">Pipeline</Text>
                  <Title level={4} className="panel-title">
                    How the clone builds the graph
                  </Title>
                </div>
              </div>

              <div className="pipeline-list">
                {(overview?.pipeline ?? []).map((stage) => (
                  <div key={stage.title} className="pipeline-stage">
                    <div className="pipeline-bullet" />
                    <div>
                      <Text className="pipeline-title">{stage.title}</Text>
                      <Paragraph className="pipeline-copy">{stage.detail}</Paragraph>
                    </div>
                    <Tag className="status-pill">{stage.status}</Tag>
                  </div>
                ))}
              </div>
            </Card>
          </div>
        )}
      </Content>
    </Layout>
  );
};

export default App;
