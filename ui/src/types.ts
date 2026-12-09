export interface Pos { x: number; y: number }

export interface FlowNode {
  id: string;
  kind: string;
  name: string;
  params: Record<string, any>;
  position: Pos;
  disabled?: boolean;
}

export interface FlowEdge { id: string; source: string; sourceHandle: string; target: string }

export interface Workflow {
  id: string;
  name: string;
  active: boolean;
  nodes: FlowNode[];
  edges: FlowEdge[];
  createdAt?: string;
  updatedAt?: string;
}

export interface Field {
  key: string;
  label: string;
  type: "text" | "textarea" | "code" | "select" | "number" | "bool" | "kv" | "fields" | "credential" | "password";
  options?: string[];
  default?: any;
  placeholder?: string;
  help?: string;
  credentialType?: string;
  showIf?: Record<string, any[]>;
}

export interface NodeType {
  kind: string;
  label: string;
  category: string;
  color: string;
  icon: string;
  description: string;
  inputs: number;
  outputs: string[];
  fields: Field[];
  shape?: "wide";
  toolPort?: boolean;
  usableAsTool?: boolean;
}

export interface CredentialType { type: string; label: string; fields: Field[]; help?: string }

export interface Catalog { common: Field[]; toolFields: Field[]; credentialTypes: CredentialType[]; nodes: NodeType[] }

export interface Credential { id: string; name: string; type: string; createdAt?: string; updatedAt?: string }

export interface NodeRun {
  nodeId: string;
  name: string;
  kind: string;
  status: "success" | "error";
  startedAt: string;
  durationMs: number;
  inputCount: number;
  outputCount: number;
  attempts: number;
  output: any;
  error?: string | null;
}

export interface Execution {
  id: string;
  workflowId: string;
  workflowName: string;
  status: "success" | "error";
  mode: string;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  nodeRuns: NodeRun[];
  error?: string | null;
  response?: any;
}

export interface ExecutionSummary { id: string; workflowId: string; status: string; mode: string; startedAt: string; durationMs: number }

/** n8n-style geometry: square nodes, wide agent nodes, round tool nodes. */
export const NODE = 100;
export const WIDE_W = 220;
export const GRID = 20;

/** Items a run produced, optionally for one output handle (If → { true: [...], false: [...] }). */
export function itemsOf(run: NodeRun | undefined, handle?: string): any[] {
  const o = run?.output;
  if (Array.isArray(o)) return o;
  if (o && typeof o === "object") {
    if (handle) return Array.isArray(o[handle]) ? o[handle] : [];
    return Object.values(o).flatMap((v) => (Array.isArray(v) ? v : []));
  }
  return [];
}
export const isBranched = (run?: NodeRun) => !!run && !!run.output && typeof run.output === "object" && !Array.isArray(run.output);

export interface AiStatus {
  configured: boolean;
  source: "settings" | "env" | "none";
  provider?: string;
  baseUrl?: string;
  model?: string;
  hasKey?: boolean;
  keyHint?: string;
}

export type Role = "owner" | "admin" | "editor" | "viewer";
export interface User { id: string; email: string; name: string; role: Role; disabled: boolean; createdAt: string; lastLoginAt?: string | null }
export interface AuthStatus { setupRequired: boolean; user: User | null; edition: "pro" | "community" }
export interface AuditEntry { id: number; at: string; user: string | null; action: string; target: string | null; detail: string | null; ip: string | null }
export interface MarketItem {
  id: string; name: string; category: string; price: "free" | "pro"; summary: string; description: string;
  setup: string[]; tags: string[]; author: string; kinds: string[]; steps: { kind: string; name: string }[]; locked: boolean;
}
export const canEdit = (u?: User | null) => !!u && u.role !== "viewer";
export const isAdmin = (u?: User | null) => !!u && (u.role === "owner" || u.role === "admin");
