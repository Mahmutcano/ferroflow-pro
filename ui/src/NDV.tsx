import { useEffect, useMemo, useState } from "react";
import { ArrowLeft, Play, Plus, Trash2, AlertTriangle, Loader2, Info, KeyRound, MousePointerClick } from "lucide-react";
import { NodeIcon } from "./icons";
import { DataBlock, ModeSwitch, type ViewMode } from "./DataView";
import { itemsOf, isBranched, type Catalog, type Credential, type Field, type FlowNode, type NodeRun, type NodeType, type Workflow } from "./types";

interface Props {
  node: FlowNode;
  type: NodeType;
  catalog: Catalog;
  workflow: Workflow;
  runs: Record<string, NodeRun>;
  credentials: Credential[];
  running: boolean;
  onChange: (n: FlowNode) => void;
  onRun: (nodeId: string) => void;
  onNewCredential: (type: string, assign: (id: string) => void) => void;
  onOpenChat?: () => void;
  aiReady?: boolean;
  onSetupAi?: () => void;
  onClose: () => void;
}

/* ---------- expressions: cheap client-side preview for simple paths */
function getPath(obj: any, path: string) {
  const parts = path.match(/[^.[\]"]+/g) ?? [];
  return parts.reduce((o, k) => (o == null ? undefined : o[k]), obj);
}
function previewExpr(text: string, item: any, byName: Record<string, any>): string | null {
  if (typeof text !== "string" || !text.includes("{{")) return null;
  return text.replace(/^=/, "").replace(/\{\{\s*([\s\S]+?)\s*\}\}/g, (_, expr: string) => {
    let m = expr.match(/^\$json((?:\.[\w$]+|\[\d+\]|\["[^"]+"\])*)$/);
    if (m) return fmt(getPath(item, m[1]));
    m = expr.match(/^\$\(['"](.+?)['"]\)\.(?:item|first\(\))\.json((?:\.[\w$]+|\[\d+\]|\["[^"]+"\])*)$/);
    if (m) return fmt(getPath(byName[m[1]]?.[0], m[2]));
    return "[runs on execution]";
  });
}
function fmt(v: any) {
  if (v === undefined) return "[undefined]";
  return typeof v === "object" ? JSON.stringify(v) : String(v);
}

function visible(f: Field, params: Record<string, any>) {
  if (!f.showIf) return true;
  return Object.entries(f.showIf).every(([k, vals]) => {
    const def = undefined;
    const v = params[k] ?? def;
    return vals.includes(v);
  });
}

export function NDV(props: Props) {
  const { node, type, catalog, workflow, runs, credentials, running, onChange, onRun, onNewCredential, onOpenChat, aiReady, onSetupAi, onClose } = props;
  const chatWf = workflow.nodes.some((n) => n.kind === "trigger.chat");
  const exec = (id: string) => (chatWf && onOpenChat ? onOpenChat() : onRun(id));
  const [tab, setTab] = useState<"params" | "settings">("params");
  const [inMode, setInMode] = useState<ViewMode>("schema");
  const [outMode, setOutMode] = useState<ViewMode>("table");
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const isTool = workflow.edges.some((e) => e.target === node.id && e.sourceHandle === "tool");

  // Fill defaults so selects and showIf behave predictably.
  const params = useMemo(() => {
    const p: Record<string, any> = { ...node.params };
    for (const f of [...type.fields, ...catalog.common]) if (p[f.key] === undefined && f.default !== undefined) p[f.key] = f.default;
    return p;
  }, [node.params, type, catalog.common]);

  const set = (k: string, v: any) => onChange({ ...node, params: { ...node.params, [k]: v } });

  // Upstream nodes (direct parents first, then their ancestors) that have run data.
  const ancestors = useMemo(() => {
    const out: FlowNode[] = [];
    const seen = new Set<string>();
    let frontier = [node.id];
    while (frontier.length) {
      const next: string[] = [];
      for (const id of frontier) {
        for (const e of workflow.edges.filter((x) => x.target === id && x.sourceHandle !== "tool")) {
          if (seen.has(e.source)) continue;
          seen.add(e.source);
          const n = workflow.nodes.find((x) => x.id === e.source);
          if (n) { out.push(n); next.push(n.id); }
        }
      }
      frontier = next;
    }
    return out;
  }, [workflow, node.id]);
  const [inputFrom, setInputFrom] = useState<string | null>(null);
  useEffect(() => { setInputFrom(ancestors[0]?.id ?? null); }, [node.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const parent = ancestors.find((a) => a.id === inputFrom) ?? ancestors[0];
  const parentRun = parent ? runs[parent.id] : undefined;
  const inEdge = parent ? workflow.edges.find((e) => e.source === parent.id && e.target === node.id) : undefined;
  const direct = !!inEdge;
  const inputItems: any[] = itemsOf(parentRun, inEdge?.sourceHandle);
  const base = direct ? "$json" : parent ? `$('${parent.name}').item.json` : "$json";

  const byName = useMemo(() => {
    const m: Record<string, any> = {};
    for (const n of workflow.nodes) if (runs[n.id]) m[n.name] = itemsOf(runs[n.id]);
    return m;
  }, [workflow.nodes, runs]);
  const sampleItem = direct ? inputItems[0] : ancestors[0] ? itemsOf(runs[ancestors[0].id])[0] : undefined;

  const run = runs[node.id];
  const branches = isBranched(run) ? Object.keys(run!.output) : [];
  const [branch, setBranch] = useState<string | null>(null);
  const activeBranch = branch && branches.includes(branch) ? branch : branches[0];
  const outItems: any[] = itemsOf(run, activeBranch);

  const fields = tab === "params" ? [...type.fields, ...(isTool ? catalog.toolFields : [])] : catalog.common;

  return (
    <div className="ndv-backdrop" onMouseDown={onClose} role="presentation">
      <div className="ndv" role="dialog" aria-label={`${node.name} settings`} onMouseDown={(e) => e.stopPropagation()}
>
        <header className="ndv-head">
          <button className="btn ghost" onClick={onClose}><ArrowLeft size={15} /> Back to canvas</button>
        </header>
        <div className="ndv-cols">
          {/* INPUT */}
          <section className="ndv-panel ndv-in" aria-label="Input">
            <div className="panel-head">
              <span className="panel-title">Input</span>
              {ancestors.length > 1 && (
                <select className="mini-select" value={parent?.id} onChange={(e) => setInputFrom(e.target.value)} aria-label="Input from">
                  {ancestors.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                </select>
              )}
              <span className="grow" />
              {inputItems.length > 0 && <ModeSwitch mode={inMode} onMode={setInMode} />}
            </div>
            <div className="panel-body">
              {isTool ? (
                <div className="empty-panel">
                  <Info size={22} />
                  <p><b>Filled in by the AI Agent.</b></p>
                  <p className="muted small">The agent passes the values named in <i>Tool inputs</i> ({String(params.toolInputs || "query")}). Use them as <code>{"{{ $json.query }}"}</code>.</p>
                </div>
              ) : !parent ? (
                <div className="empty-panel">
                  <MousePointerClick size={22} />
                  <p><b>{type.inputs === 0 ? "This is a trigger" : "No input connected"}</b></p>
                  <p className="muted small">{type.inputs === 0 ? "Triggers start the workflow, so they have no input." : "Connect a step before this one to see its data here."}</p>
                </div>
              ) : !parentRun ? (
                <div className="empty-panel">
                  <Play size={22} />
                  <p><b>No input data yet</b></p>
                  <p className="muted small">{chatWf ? "Send a chat message to run the workflow, then come back here to drag fields into the parameters." : "Execute the previous steps to see their output, then drag fields into the parameters."}</p>
                  {chatWf && onOpenChat ? (
                    <button className="btn primary sm" onClick={onOpenChat}>Open chat</button>
                  ) : (
                    <button className="btn primary sm" disabled={running} onClick={() => onRun(parent.id)}>
                      {running ? <Loader2 size={14} className="spin" /> : <Play size={14} />} Execute previous steps
                    </button>
                  )}
                </div>
              ) : parentRun.status === "error" ? (
                <div className="err-box"><AlertTriangle size={14} /> {parent.name} failed: {parentRun.error}</div>
              ) : (
                <>
                  <p className="panel-meta">{parent.name} · {inputItems.length} item{inputItems.length === 1 ? "" : "s"}</p>
                  <DataBlock items={inputItems} base={base} mode={inMode} />
                  {inMode !== "json" && <p className="drag-hint">Drag a field onto a parameter to use it.</p>}
                </>
              )}
            </div>
          </section>

          {/* PARAMETERS */}
          <section className="ndv-panel ndv-params" aria-label="Parameters">
            <div className="params-head">
              <NodeIcon name={type.icon} color={type.color} size={30} />
              <input className="name-input" value={node.name} onChange={(e) => onChange({ ...node, name: e.target.value })} aria-label="Step name" />
              <button className="btn primary sm" disabled={running} onClick={() => exec(node.id)}>
                {running ? <Loader2 size={14} className="spin" /> : <Play size={14} />} Execute step
              </button>
            </div>
            <div className="tabs" role="tablist">
              <button role="tab" aria-selected={tab === "params"} className={tab === "params" ? "on" : ""} onClick={() => setTab("params")}>Parameters</button>
              <button role="tab" aria-selected={tab === "settings"} className={tab === "settings" ? "on" : ""} onClick={() => setTab("settings")}>Settings</button>
            </div>
            <div className="panel-body form">
              {tab === "params" && <p className="node-desc">{type.description}</p>}
              {tab === "params" && node.kind.startsWith("ai.") && !aiReady && !node.params.credential && (params.provider ?? "default") === "default" && (
                <div className="ai-banner">
                  <AlertTriangle size={15} />
                  <span className="grow">No AI model connected yet. This step can't run until you connect one.</span>
                  <button className="btn primary sm" onClick={onSetupAi}>Connect AI</button>
                </div>
              )}
              {tab === "params" && fields.length === 0 && <p className="muted small">Nothing to configure.</p>}
              {fields.filter((f) => visible(f, params)).map((f) => (
                <FieldInput
                  key={f.key}
                  f={f}
                  value={params[f.key]}
                  onChange={(v) => set(f.key, v)}
                  preview={sampleItem !== undefined || Object.keys(byName).length ? previewExpr(params[f.key], sampleItem, byName) : null}
                  credentials={credentials}
                  credentialTypes={catalog.credentialTypes}
                  onNewCredential={(t) => onNewCredential(t, (id) => set(f.key, id))}
                />
              ))}
              {tab === "settings" && (
                <label className="toggle-row">
                  <input type="checkbox" checked={!!node.disabled} onChange={(e) => onChange({ ...node, disabled: e.target.checked })} />
                  <span>Deactivate this step <span className="muted small">(items pass through unchanged)</span></span>
                </label>
              )}
            </div>
          </section>

          {/* OUTPUT */}
          <section className="ndv-panel ndv-out" aria-label="Output">
            <div className="panel-head">
              <span className="panel-title">Output</span>
              <span className="grow" />
              {outItems.length > 0 && <ModeSwitch mode={outMode} onMode={setOutMode} />}
            </div>
            <div className="panel-body">
              {!run ? (
                <div className="empty-panel">
                  <Play size={22} />
                  <p><b>Execute this step to view data</b></p>
                  <button className="btn sm" disabled={running} onClick={() => exec(node.id)}>Execute step</button>
                </div>
              ) : run.status === "error" ? (
                <div className="err-box"><AlertTriangle size={14} /><div><b>Step failed</b><br />{run.error}</div></div>
              ) : (
                <>
                  {branches.length > 0 && (
                    <div className="seg branch-seg" role="tablist" aria-label="Output branch">
                      {branches.map((b) => (
                        <button key={b} role="tab" aria-selected={b === activeBranch} className={b === activeBranch ? "on" : ""} onClick={() => setBranch(b)}>
                          {b} ({itemsOf(run, b).length})
                        </button>
                      ))}
                    </div>
                  )}
                  <p className="panel-meta ok">● {outItems.length} item{outItems.length === 1 ? "" : "s"} · {run.durationMs} ms{run.attempts > 1 ? ` · ${run.attempts} attempts` : ""}</p>
                  {node.kind === "ai.agent" && outItems[0]?.steps?.length > 0 && outMode !== "json" && (
                    <div className="agent-steps">
                      {outItems[0].steps.map((s: any, i: number) => (
                        <div key={i} className="agent-step"><span className="pill">🔧 {s.tool}</span> <code>{JSON.stringify(s.input)}</code></div>
                      ))}
                    </div>
                  )}
                  <DataBlock items={outItems} base="$json" mode={outMode} />
                </>
              )}
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}

/* ---------- field inputs */
function FieldInput({ f, value, onChange, preview, credentials, credentialTypes, onNewCredential }: {
  f: Field; value: any; onChange: (v: any) => void; preview: string | null;
  credentials: Credential[]; credentialTypes: Catalog["credentialTypes"]; onNewCredential: (type: string) => void;
}) {
  const id = `f-${f.key}`;
  const isExpr = typeof value === "string" && value.includes("{{");
  let control: JSX.Element;
  switch (f.type) {
    case "textarea":
    case "code":
      control = <textarea id={id} className={`input ${f.type === "code" ? "mono" : ""} ${isExpr ? "expr" : ""}`} rows={f.type === "code" ? 6 : 3}
        value={typeof value === "string" ? value : value == null ? "" : JSON.stringify(value, null, 2)} placeholder={f.placeholder}
        onChange={(e) => onChange(e.target.value)} spellCheck={false} />;
      break;
    case "select":
      control = <select id={id} className="input" value={value ?? ""} onChange={(e) => onChange(e.target.value)}>
        {(f.options ?? []).map((o) => <option key={o} value={o}>{o}</option>)}
      </select>;
      break;
    case "number":
      control = <input id={id} className="input" type="number" value={value ?? ""} onChange={(e) => onChange(e.target.value === "" ? undefined : Number(e.target.value))} />;
      break;
    case "bool":
      return (
        <label className="toggle-row">
          <input type="checkbox" checked={!!value} onChange={(e) => onChange(e.target.checked)} />
          <span>{f.label}{f.help && <span className="help block">{f.help}</span>}</span>
        </label>
      );
    case "credential": {
      const list = credentials.filter((c) => c.type === f.credentialType || (f.credentialType === "llmApi" && c.type === "llmApi"));
      const label = credentialTypes.find((t) => t.type === f.credentialType)?.label ?? f.credentialType;
      control = (
        <div className="row gap6">
          <KeyRound size={15} className="muted" aria-hidden="true" />
          <select id={id} className="input grow" value={value ?? ""} onChange={(e) => (e.target.value === "__new" ? onNewCredential(f.credentialType!) : onChange(e.target.value || undefined))}>
            <option value="">{list.length ? `Select ${label} credential…` : "No credential yet"}</option>
            {list.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            <option value="__new">+ Create new credential</option>
          </select>
        </div>
      );
      break;
    }
    case "kv": {
      const obj: Record<string, string> = value && typeof value === "object" ? value : {};
      const rows = Object.entries(obj);
      const write = (r: [string, string][]) => onChange(Object.fromEntries(r.filter(([k]) => k !== "" || true)));
      control = (
        <div className="kv">
          {rows.map(([k, v], i) => (
            <div key={i} className="kv-row">
              <input className="input" value={k} placeholder="name" aria-label="Name" onChange={(e) => { const r = [...rows] as [string, string][]; r[i] = [e.target.value, v]; write(r); }} />
              <input className="input" value={v} placeholder="value" aria-label="Value" onChange={(e) => { const r = [...rows] as [string, string][]; r[i] = [k, e.target.value]; write(r); }} />
              <button className="icon-btn" aria-label="Remove" onClick={() => write(rows.filter((_, j) => j !== i) as [string, string][])}><Trash2 size={14} /></button>
            </div>
          ))}
          <button className="btn ghost sm" onClick={() => write([...rows, [`key${rows.length + 1}`, ""]] as [string, string][])}><Plus size={13} /> Add</button>
        </div>
      );
      break;
    }
    case "fields": {
      const arr: { name: string; value: string }[] = Array.isArray(value) ? value : [];
      control = (
        <div className="kv">
          {arr.map((r, i) => (
            <div key={i} className="kv-row">
              <input className="input" value={r.name} placeholder="field name" aria-label="Field name" onChange={(e) => onChange(arr.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)))} />
              <input className={`input ${String(r.value).includes("{{") ? "expr" : ""}`} value={r.value} placeholder="value or {{ $json.x }}" aria-label="Field value" onChange={(e) => onChange(arr.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))} />
              <button className="icon-btn" aria-label="Remove field" onClick={() => onChange(arr.filter((_, j) => j !== i))}><Trash2 size={14} /></button>
            </div>
          ))}
          <button className="btn ghost sm" onClick={() => onChange([...arr, { name: "", value: "" }])}><Plus size={13} /> Add field</button>
        </div>
      );
      break;
    }
    default:
      control = <input id={id} className={`input ${isExpr ? "expr" : ""}`} type={f.type === "password" ? "password" : "text"} value={value ?? ""} placeholder={f.placeholder}
        onChange={(e) => onChange(e.target.value)} spellCheck={false} />;
  }
  return (
    <div className="field">
      <label htmlFor={id} className="field-label">
        {f.label}
        {isExpr && <span className="expr-badge">Expression</span>}
      </label>
      {control}
      {preview && <div className="expr-preview" title="Preview with the first input item">{preview}</div>}
      {f.help && <div className="help">{f.help}</div>}
    </div>
  );
}
