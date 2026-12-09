import type { AiStatus, AuditEntry, AuthStatus, Catalog, MarketItem, User, Credential, Execution, ExecutionSummary, Workflow } from "./types";

async function req<T>(method: string, url: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (body !== undefined) headers["content-type"] = "application/json";
  // Every state-changing call carries this header; cross-site forms cannot set it (CSRF protection).
  if (method !== "GET") headers["x-ferro-csrf"] = "1";
  const res = await fetch(url, {
    method,
    headers,
    credentials: "same-origin",
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const data = await res.json().catch(() => ({}));
  if (res.status === 401 && !url.startsWith("/api/auth/")) window.dispatchEvent(new Event("ferro:signed-out"));
  if (!res.ok) throw new Error((data as any).error || `${res.status} ${res.statusText}`);
  return data as T;
}

export const api = {
  authStatus: () => req<AuthStatus>("GET", "/api/auth/status"),
  setup: (b: { name: string; email: string; password: string }) => req<{ user: User }>("POST", "/api/auth/setup", b),
  login: (b: { email: string; password: string }) => req<{ user: User }>("POST", "/api/auth/login", b),
  logout: () => req<unknown>("POST", "/api/auth/logout"),
  changePassword: (b: { currentPassword: string; newPassword: string }) => req<unknown>("POST", "/api/auth/password", b),
  users: () => req<User[]>("GET", "/api/users"),
  createUser: (b: { name: string; email: string; role: string; password: string }) => req<User>("POST", "/api/users", b),
  updateUser: (id: string, b: { name: string; role: string; disabled: boolean }) => req<User>("PUT", `/api/users/${id}`, b),
  deleteUser: (id: string) => req<unknown>("DELETE", `/api/users/${id}`),
  resetPassword: (id: string, password: string) => req<unknown>("POST", `/api/users/${id}/password`, { password }),
  audit: (before?: number) => req<AuditEntry[]>("GET", `/api/audit?limit=100${before ? `&before=${before}` : ""}`),
  marketplace: () => req<{ edition: string; items: MarketItem[] }>("GET", "/api/marketplace"),
  installItem: (id: string) => req<Workflow>("POST", `/api/marketplace/${id}/install`),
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
