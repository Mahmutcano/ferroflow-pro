import { useState } from "react";
import { Copy, Plus, Trash2, X, ChevronDown, Power } from "lucide-react";
import { NodeIcon } from "./icons";
import type { Field, FlowNode, NodeRun, NodeType } from "./types";

interface Props {
  node: FlowNode;
  type?: NodeType;
  common: Field[];
  run?: NodeRun;
  onChange: (n: FlowNode) => void;
  onDelete: () => void;
  onClose: () => void;
}

function Toggle({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} className={`toggle ${checked ? "on" : ""}`} onClick={() => onChange(!checked)}>
      <span />
    </button>
  );
}

function KV({ value, onChange }: { value: Record<string, any>; onChange: (v: Record<string, any>) => void }) {
  const rows = Object.entries(value || {});
  const set = (i: number, k: string, v: string) => {
    const next = rows.map(([a, b], j) => (j === i ? [k, v] : [a, b]));
    onChange(Object.fromEntries(next));
  };
  return (
    <div className="rows">
      {rows.map(([k, v], i) => (
        <div className="row" key={i}>
          <input value={k} placeholder="Name" onChange={(e) => set(i, e.target.value, String(v))} />
          <input value={String(v)} placeholder="Value" onChange={(e) => set(i, k, e.target.value)} />
          <button className="icon-btn" onClick={() => onChange(Object.fromEntries(rows.filter((_, j) => j !== i)))} aria-label="Remove"><X size={13} /></button>
        </div>
      ))}
      <button className="add-row" onClick={() => onChange({ ...(value || {}), [`key${rows.length + 1}`]: "" })}><Plus size={12} /> Add</button>
    </div>
  );
}

function Fields({ value, onChange }: { value: { name: string; value: any }[]; onChange: (v: any[]) => void }) {
  const rows = value || [];
  return (
    <div className="rows">
      {rows.map((r, i) => (
        <div className="row" key={i}>
          <input value={r.name} placeholder="field.name" onChange={(e) => onChange(rows.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)))} />
          <input value={typeof r.value === "string" ? r.value : JSON.stringify(r.value)} placeholder="Value or {{ json.x }}" onChange={(e) => onChange(rows.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))} />
          <button className="icon-btn" onClick={() => onChange(rows.filter((_, j) => j !== i))} aria-label="Remove"><X size={13} /></button>
        </div>
      ))}
      <button className="add-row" onClick={() => onChange([...rows, { name: "", value: "" }])}><Plus size={12} /> Add field</button>
    </div>
  );
}

function FieldInput({ f, value, set }: { f: Field; value: any; set: (v: any) => void }) {
  switch (f.type) {
    case "textarea": return <textarea rows={4} value={value ?? ""} placeholder={f.placeholder} onChange={(e) => set(e.target.value)} />;
    case "code": return <textarea className="mono" rows={7} spellCheck={false} value={value ?? ""} placeholder={f.placeholder} onChange={(e) => set(e.target.value)} />;
    case "select": return (
      <select value={value ?? f.default ?? ""} onChange={(e) => set(e.target.value)}>
        {f.options?.map((o) => <option key={o} value={o}>{o}</option>)}
      </select>
    );
    case "number": return <input type="number" value={value ?? ""} placeholder={f.placeholder} onChange={(e) => set(e.target.value === "" ? undefined : Number(e.target.value))} />;
    case "bool": return <Toggle checked={!!value} onChange={set} label={f.label} />;
    case "kv": return <KV value={value} onChange={set} />;
    case "fields": return <Fields value={value} onChange={set} />;
    default: return <input value={value ?? ""} placeholder={f.placeholder} onChange={(e) => set(e.target.value)} />;
  }
}

export function Inspector({ node, type, common, run, onChange, onDelete, onClose }: Props) {
  const [tab, setTab] = useState<"params" | "output">(run ? "output" : "params");
  const [showAdv, setShowAdv] = useState(false);
  const set = (key: string, v: any) => onChange({ ...node, params: { ...node.params, [key]: v } });
  const isTrigger = node.kind.startsWith("trigger.");
  const hookPath = String(node.params.path || "").replace(/^\//, "");
  const origin = typeof window !== "undefined" ? window.location.origin : "";

  return (
    <aside className="inspector" aria-label="Step settings">
      <header>
        <NodeIcon name={type?.icon ?? "box"} color={type?.color ?? "#64748B"} size={30} />
        <div className="grow">
          <input className="title-input" value={node.name} onChange={(e) => onChange({ ...node, name: e.target.value })} aria-label="Step name" />
          <div className="muted small">{type?.label ?? node.kind}</div>
        </div>
        <button className="icon-btn" onClick={onClose} aria-label="Close"><X size={15} /></button>
      </header>
      {type?.description && <p className="desc">{type.description}</p>}

      <div className="tabs">
        <button className={tab === "params" ? "on" : ""} onClick={() => setTab("params")}>Settings</button>
        <button className={tab === "output" ? "on" : ""} onClick={() => setTab("output")}>
          Output {run && <span className={`pill ${run.status}`}>{run.status === "success" ? run.outputCount : "!"}</span>}
        </button>
      </div>

      {tab === "params" && (
        <div className="form">
          {node.kind === "trigger.webhook" && (
            <div className="callout">
              <div className="small muted">Production URL (workflow must be active)</div>
              <code>{`${origin}/webhook/${hookPath}`}</code>
              <div className="small muted" style={{ marginTop: 6 }}>Test URL (works while editing)</div>
              <code>{`${origin}/webhook-test/${hookPath}`}</code>
              <button className="ghost small-btn" onClick={() => navigator.clipboard?.writeText(`${origin}/webhook/${hookPath}`)}><Copy size={12} /> Copy</button>
            </div>
          )}
          {type?.fields.map((f) => (
            <label key={f.key} className={`field ${f.type === "bool" ? "inline" : ""}`}>
              <span className="label">{f.label}</span>
              <FieldInput f={f} value={node.params[f.key]} set={(v) => set(f.key, v)} />
              {f.help && <span className="help">{f.help}</span>}
            </label>
          ))}
          {!isTrigger && (
            <>
              <button className="adv" onClick={() => setShowAdv(!showAdv)}>
                <ChevronDown size={13} style={{ transform: showAdv ? "rotate(180deg)" : undefined }} /> Error handling
              </button>
              {showAdv && common.map((f) => (
                <label key={f.key} className={`field ${f.type === "bool" ? "inline" : ""}`}>
                  <span className="label">{f.label}</span>
                  <FieldInput f={f} value={node.params[f.key]} set={(v) => set(f.key, v)} />
                  {f.help && <span className="help">{f.help}</span>}
                </label>
              ))}
            </>
          )}
          <div className="tip">Tip: use <code>{"{{ json.field }}"}</code> to insert data, or <code>{"{{ nodes[\"Step name\"].json.x }}"}</code> to read an earlier step.</div>
          <div className="danger-row">
            <button className="ghost" onClick={() => onChange({ ...node, disabled: !node.disabled })}><Power size={13} /> {node.disabled ? "Enable" : "Disable"}</button>
            <button className="ghost danger" onClick={onDelete}><Trash2 size={13} /> Delete step</button>
          </div>
        </div>
      )}

      {tab === "output" && (
        <div className="output">
          {!run && <div className="muted small pad">Run the workflow to see what this step produces.</div>}
          {run && (
            <>
              <div className="run-meta">
                <span className={`pill ${run.status}`}>{run.status}</span>
                <span>{run.inputCount} in → {run.outputCount} out</span>
                <span>{run.durationMs} ms</span>
                {run.attempts > 1 && <span>{run.attempts} attempts</span>}
              </div>
              {run.error && <div className="error-box">{run.error}</div>}
              {run.output != null && <pre className="json">{JSON.stringify(run.output, null, 2)}</pre>}
            </>
          )}
        </div>
      )}
    </aside>
  );
}
