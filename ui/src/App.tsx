import { useCallback, useEffect, useMemo, useState } from "react";
import { Play, Plus, Save, History, Search, Trash2, Loader2, CheckCircle2, XCircle, Zap, X } from "lucide-react";
import { api } from "./api";
import { Canvas, newNode } from "./Canvas";
import { Inspector } from "./Inspector";
import { NodeIcon } from "./icons";
import { NODE_H, type Catalog, type Execution, type ExecutionSummary, type NodeRun, type NodeType, type Workflow } from "./types";

const ago = (iso?: string) => {
  if (!iso) return "";
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
};

export default function App() {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [list, setList] = useState<Workflow[]>([]);
  const [wf, setWf] = useState<Workflow | null>(null);
  const [saved, setSaved] = useState<string>("");
  const [selected, setSelected] = useState<string | null>(null);
  const [runs, setRuns] = useState<Record<string, NodeRun>>({});
  const [lastRun, setLastRun] = useState<Execution | null>(null);
  const [running, setRunning] = useState(false);
  const [palette, setPalette] = useState(false);
  const [query, setQuery] = useState("");
  const [showHistory, setShowHistory] = useState(false);
  const [history, setHistory] = useState<ExecutionSummary[]>([]);
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [stats, setStats] = useState<Record<string, number>>({});

  const types = useMemo<Record<string, NodeType>>(
    () => Object.fromEntries((catalog?.nodes ?? []).map((t) => [t.kind, t])),
    [catalog],
  );
  const dirty = wf ? JSON.stringify(wf) !== saved : false;

  const notify = (kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => setToast(null), 3200);
  };

  const refresh = useCallback(async () => {
    const [l, s] = await Promise.all([api.list(), api.stats()]);
    setList(l);
    setStats(s);
    return l;
  }, []);

  const open = (w: Workflow) => {
    setWf(w);
    setSaved(JSON.stringify(w));
    setSelected(null);
    setRuns({});
    setLastRun(null);
    setShowHistory(false);
  };

  useEffect(() => {
    (async () => {
      try {
        setCatalog(await api.catalog());
        const l = await refresh();
        if (l[0]) open(l[0]);
      } catch (e: any) {
        notify("err", `Cannot reach the server: ${e.message}`);
      }
    })();
  }, [refresh]);

  const save = useCallback(async () => {
    if (!wf) return;
    try {
      const out = wf.id ? await api.update(wf) : await api.create(wf);
      setWf(out);
      setSaved(JSON.stringify(out));
      await refresh();
      notify("ok", "Saved");
    } catch (e: any) {
      notify("err", e.message);
    }
  }, [wf, refresh]);

  const run = useCallback(async () => {
    if (!wf || running) return;
    setRunning(true);
    setRuns({});
    try {
      const ex = await api.run(wf);
      const m: Record<string, NodeRun> = {};
      ex.nodeRuns.forEach((r) => (m[r.nodeId] = r));
      setRuns(m);
      setLastRun(ex);
      if (wf.id) { refresh(); if (showHistory) setHistory(await api.executions(wf.id)); }
    } catch (e: any) {
      notify("err", e.message);
    } finally {
      setRunning(false);
    }
  }, [wf, running, refresh, showHistory]);

  const createNew = () => {
    const t = types["trigger.manual"];
    const w: Workflow = { id: "", name: "Untitled workflow", active: false, nodes: t ? [newNode(t, { x: 260, y: 60 })] : [], edges: [] };
    setWf(w);
    setSaved("");
    setSelected(w.nodes[0]?.id ?? null);
    setRuns({});
    setLastRun(null);
  };

  const addNode = (t: NodeType) => {
    if (!wf) return;
    const from = wf.nodes.find((n) => n.id === selected);
    const lowest = wf.nodes.reduce((m, n) => (n.position.y > m.position.y ? n : m), wf.nodes[0]);
    const anchor = from ?? lowest;
    const pos = anchor ? { x: anchor.position.x, y: anchor.position.y + NODE_H + 70 } : { x: 260, y: 60 };
    const n = newNode(t, pos);
    const edges = [...wf.edges];
    const fromType = anchor ? types[anchor.kind] : undefined;
    if (anchor && t.inputs > 0 && fromType && fromType.outputs.length === 1) {
      edges.push({ id: Math.random().toString(36).slice(2, 10), source: anchor.id, sourceHandle: fromType.outputs[0], target: n.id });
    }
    setWf({ ...wf, nodes: [...wf.nodes, n], edges });
    setSelected(n.id);
    setPalette(false);
    setQuery("");
  };

  const deleteNode = (id: string) => {
    if (!wf) return;
    setWf({ ...wf, nodes: wf.nodes.filter((n) => n.id !== id), edges: wf.edges.filter((e) => e.source !== id && e.target !== id) });
    setSelected(null);
  };

  const toggleActive = async () => {
    if (!wf) return;
    const next = { ...wf, active: !wf.active };
    if (!wf.id) { setWf(next); return; }
    try {
      const out = await api.update(next);
      setWf(out);
      setSaved(JSON.stringify(out));
      refresh();
      notify("ok", out.active ? "Workflow is live" : "Workflow paused");
    } catch (e: any) { notify("err", e.message); }
  };

  const removeWorkflow = async (w: Workflow) => {
    if (!confirm(`Delete “${w.name}” and its run history? This cannot be undone.`)) return;
    await api.remove(w.id);
    const l = await refresh();
    if (wf?.id === w.id) { if (l[0]) open(l[0]); else setWf(null); }
  };

  const openHistory = async () => {
    if (!wf?.id) { notify("err", "Save the workflow first"); return; }
    setSelected(null);
    setShowHistory(true);
    setHistory(await api.executions(wf.id));
  };

  const loadExecution = async (id: string) => {
    const ex = await api.execution(id);
    const m: Record<string, NodeRun> = {};
    ex.nodeRuns.forEach((r) => (m[r.nodeId] = r));
    setRuns(m);
    setLastRun(ex);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = ["INPUT", "TEXTAREA", "SELECT"].includes((e.target as HTMLElement).tagName);
      if ((e.metaKey || e.ctrlKey) && e.key === "s") { e.preventDefault(); save(); }
      else if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); run(); }
      else if (!typing && (e.key === "Delete" || e.key === "Backspace") && selected) { e.preventDefault(); deleteNode(selected); }
      else if (e.key === "Escape") { setPalette(false); setSelected(null); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const node = wf?.nodes.find((n) => n.id === selected);
  const groups = useMemo(() => {
    const q = query.toLowerCase();
    const out: Record<string, NodeType[]> = {};
    (catalog?.nodes ?? [])
      .filter((t) => !q || `${t.label} ${t.description} ${t.category}`.toLowerCase().includes(q))
      .forEach((t) => (out[t.category] ||= []).push(t));
    return out;
  }, [catalog, query]);

  return (
    <div className="app">
      <nav className="sidebar" aria-label="Workflows">
        <div className="brand">
          <span className="logo"><Zap size={15} color="#fff" fill="#fff" /></span>
          <div>
            <div className="brand-name">Ferroflow</div>
            <div className="brand-sub">Automation engine · Rust</div>
          </div>
        </div>
        <div className="stats">
          <div><b className="tabular">{stats.active ?? 0}</b><span>live</span></div>
          <div><b className="tabular">{stats.executions ?? 0}</b><span>runs</span></div>
          <div><b className="tabular">{stats.failed ?? 0}</b><span>failed</span></div>
        </div>
        <button className="new-btn" onClick={createNew}><Plus size={14} /> New workflow</button>
        <div className="wf-list">
          {list.map((w) => (
            <div key={w.id} className={`wf-item ${wf?.id === w.id ? "on" : ""}`} onClick={() => open(w)} role="button" tabIndex={0} onKeyDown={(e) => e.key === "Enter" && open(w)}>
              <span className={`live-dot ${w.active ? "on" : ""}`} aria-label={w.active ? "Active" : "Inactive"} />
              <div className="grow">
                <div className="wf-name">{w.name}</div>
                <div className="wf-meta">{w.nodes.length} steps · {ago(w.updatedAt)}</div>
              </div>
              <button className="icon-btn hover-only" onClick={(e) => { e.stopPropagation(); removeWorkflow(w); }} aria-label={`Delete ${w.name}`}><Trash2 size={13} /></button>
            </div>
          ))}
        </div>
      </nav>

      <main className="main">
        {wf ? (
          <>
            <header className="topbar">
              <input className="wf-title" value={wf.name} onChange={(e) => setWf({ ...wf, name: e.target.value })} aria-label="Workflow name" />
              {dirty && <span className="unsaved">Unsaved</span>}
              <div className="grow" />
              <label className="active-toggle">
                <span>{wf.active ? "Live" : "Inactive"}</span>
                <button type="button" role="switch" aria-checked={wf.active} aria-label="Activate workflow" className={`toggle ${wf.active ? "on" : ""}`} onClick={toggleActive}><span /></button>
              </label>
              <button className="ghost" onClick={openHistory}><History size={14} /> Runs</button>
              <button className="ghost" onClick={save} disabled={!dirty && !!wf.id}><Save size={14} /> Save</button>
              <button className="primary" onClick={run} disabled={running}>
                {running ? <Loader2 className="spin" size={14} /> : <Play size={14} fill="currentColor" />} Run
              </button>
            </header>

            <div className="workspace">
              <div className="canvas-wrap">
                <Canvas
                  workflow={wf}
                  types={types}
                  selected={selected}
                  onSelect={(id) => { setSelected(id); if (id) setShowHistory(false); }}
                  onChange={setWf}
                  runs={runs}
                  running={running}
                  fitKey={wf.id || "draft"}
                />
                <button className="add-step" onClick={() => setPalette(!palette)}><Plus size={14} /> Add step</button>
                {palette && (
                  <div className="palette" role="dialog" aria-label="Add a step">
                    <div className="search"><Search size={14} /><input autoFocus placeholder="Search steps…" value={query} onChange={(e) => setQuery(e.target.value)} /></div>
                    <div className="palette-list">
                      {Object.entries(groups).map(([cat, items]) => (
                        <div key={cat}>
                          <div className="cat">{cat}</div>
                          {items.map((t) => (
                            <button key={t.kind} className="pal-item" onClick={() => addNode(t)}>
                              <NodeIcon name={t.icon} color={t.color} size={28} />
                              <div><div className="pal-title">{t.label}</div><div className="pal-desc">{t.description}</div></div>
                            </button>
                          ))}
                        </div>
                      ))}
                    </div>
                  </div>
                )}
                {lastRun && !running && (
                  <div className={`run-banner ${lastRun.status}`}>
                    {lastRun.status === "success" ? <CheckCircle2 size={15} /> : <XCircle size={15} />}
                    <span>
                      {lastRun.status === "success"
                        ? `Succeeded · ${lastRun.nodeRuns.length} steps in ${lastRun.durationMs} ms`
                        : lastRun.error}
                    </span>
                    {lastRun.response && <span className="muted">· responded {lastRun.response.status}</span>}
                    <button className="icon-btn" onClick={() => { setLastRun(null); setRuns({}); }} aria-label="Clear run results"><X size={13} /></button>
                  </div>
                )}
              </div>

              {node && (
                <Inspector
                  key={node.id}
                  node={node}
                  type={types[node.kind]}
                  common={catalog?.common ?? []}
                  run={runs[node.id]}
                  onChange={(n) => setWf({ ...wf, nodes: wf.nodes.map((x) => (x.id === n.id ? n : x)) })}
                  onDelete={() => deleteNode(node.id)}
                  onClose={() => setSelected(null)}
                />
              )}
              {!node && showHistory && (
                <aside className="inspector" aria-label="Run history">
                  <header><div className="grow"><div className="title-input static">Run history</div><div className="muted small">Latest 40 runs</div></div>
                    <button className="icon-btn" onClick={() => setShowHistory(false)} aria-label="Close"><X size={15} /></button></header>
                  <div className="history">
                    {history.length === 0 && <div className="muted small pad">No runs yet.</div>}
                    {history.map((h) => (
                      <button key={h.id} className={`hist-item ${lastRun?.id === h.id ? "on" : ""}`} onClick={() => loadExecution(h.id)}>
                        {h.status === "success" ? <CheckCircle2 size={15} className="ok" /> : <XCircle size={15} className="bad" />}
                        <div className="grow"><div>{h.mode}</div><div className="muted small">{new Date(h.startedAt).toLocaleString()}</div></div>
                        <span className="muted small tabular">{h.durationMs} ms</span>
                      </button>
                    ))}
                  </div>
                </aside>
              )}
            </div>
          </>
        ) : (
          <div className="empty-main"><button className="primary" onClick={createNew}><Plus size={14} /> Create your first workflow</button></div>
        )}
      </main>

      {toast && <div className={`toast ${toast.kind}`} role="status">{toast.text}</div>}
    </div>
  );
}
