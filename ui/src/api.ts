import type { AiStatus, Catalog, Credential, Execution, ExecutionSummary, Workflow } from "./types";

async function req<T>(method: string, url: string, body?: unknown): Promise<T> {
  const res = await fetch(url, {
    method,
    headers: body !== undefined ? { "content-type": "application/json" } : undefined,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error((data as any).error || `${res.status} ${res.statusText}`);
  return data as T;
}

export const api = {
  catalog: () => req<Catalog>("GET", "/api/node-types"),
  stats: () => req<Record<string, number>>("GET", "/api/stats"),
  list: () => req<Workflow[]>("GET", "/api/workflows"),
  get: (id: string) => req<Workflow>("GET", `/api/workflows/${id}`),
  create: (wf: Partial<Workflow>) => req<Workflow>("POST", "/api/workflows", wf),
  update: (wf: Workflow) => req<Workflow>("PUT", `/api/workflows/${wf.id}`, wf),
  remove: (id: string) => req<unknown>("DELETE", `/api/workflows/${id}`),
  run: (workflow: Workflow, startNodeId?: string) => req<Execution>("POST", "/api/run", { workflow, startNodeId }),
  chat: (workflow: Workflow, message: string, sessionId: string) =>
    req<{ execution: Execution; reply: any }>("POST", "/api/chat", { workflow, message, sessionId }),
  executions: (workflowId: string) => req<ExecutionSummary[]>("GET", `/api/executions?workflowId=${workflowId}&limit=60`),
  execution: (id: string) => req<Execution>("GET", `/api/executions/${id}`),
  aiStatus: () => req<AiStatus>("GET", "/api/ai"),
  aiSave: (b: { provider: string; apiKey: string; baseUrl: string; model: string }) => req<AiStatus>("PUT", "/api/ai", b),
  aiClear: () => req<AiStatus>("DELETE", "/api/ai"),
  aiTest: (b: { provider: string; apiKey: string; baseUrl: string; model: string }) =>
    req<{ ok: boolean; message: string; models?: string[] }>("POST", "/api/ai/test", b),
  aiBuild: (b: { prompt: string; workflow?: Workflow | null; error?: string }) =>
    req<{ workflow: Workflow; summary: string; warnings: string[] }>("POST", "/api/ai/build", b),
  importN8n: (json: unknown) => req<{ workflow: Workflow; warnings: string[] }>("POST", "/api/import/n8n", json),
  credentials: () => req<Credential[]>("GET", "/api/credentials"),
  createCredential: (c: { name: string; type: string; data: Record<string, any> }) => req<Credential>("POST", "/api/credentials", c),
  updateCredential: (id: string, c: { name: string; type: string; data: Record<string, any> }) => req<Credential>("PUT", `/api/credentials/${id}`, c),
  removeCredential: (id: string) => req<unknown>("DELETE", `/api/credentials/${id}`),
};
