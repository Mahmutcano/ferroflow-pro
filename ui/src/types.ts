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
  type: "text" | "textarea" | "code" | "select" | "number" | "bool" | "kv" | "fields";
  options?: string[];
  default?: any;
  placeholder?: string;
  help?: string;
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
}

export interface Catalog { common: Field[]; nodes: NodeType[] }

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

export const NODE_W = 248;
export const NODE_H = 78;
