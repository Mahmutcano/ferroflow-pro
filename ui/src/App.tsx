import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Plus, Search, Trash2, KeyRound, FlaskConical, MessageSquare, Loader2, CheckCircle2, XCircle, Workflow as WfIcon, PanelLeftClose, PanelLeft, Undo2, Redo2, Sparkles, FileInput, Wand2, Store, Workflow as WorkflowsIcon, Eye,
} from "lucide-react";
import { api } from "./api";
import { Canvas, nodeW, isTrigger, type AddContext } from "./Canvas";
import { NodeCreator } from "./NodeCreator";
import { NDV } from "./NDV";
import { CredentialsModal } from "./Credentials";
import { ChatPanel } from "./ChatPanel";
import { AISetup, AiChip } from "./AISetup";
import { PRO, Composer, ImportModal } from "./pro";
import { AccountMenu, AuditModal, PasswordModal, UsersModal } from "./Account";
import { Marketplace } from "./Marketplace";
import { NODE, canEdit, isAdmin, type AiStatus, type User, type Catalog, type Credential, type Execution, type ExecutionSummary, type FlowNode, type NodeRun, type NodeType, type Workflow } from "./types";

/** Ferroflow mark: an "F" drawn as a small workflow graph; the clay dot is the trigger. */
function FerroMark({ size = 26 }: { size?: number }) {
  return (
    <svg className="logo-mark" width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7.5" className="logo-tile" />
      <g fill="none" strokeWidth="2.2" strokeLinecap="round" className="logo-ink">
        <path d="M10.5 22.5V9.5" /><path d="M10.5 9.5H20" /><path d="M10.5 16C13.5 16 14 16 17 16" />
      </g>
      <circle cx="10.5" cy="23" r="2.6" fill="#D97757" />
      <circle cx="21.4" cy="9.5" r="2.4" className="logo-dot" />
      <circle cx="18.4" cy="16" r="2.4" className="logo-dot" />
    </svg>
  );
}

const uid = () => Math.random().toString(36).slice(2, 10);

function uniqueName(wf: Workflow, base: string) {
  const names = new Set(wf.nodes.map((n) => n.name));
  if (!names.has(base)) return base;
  let i = 1;
  while (names.has(`${base}${i}`)) i++;
  return `${base}${i}`;
}

function makeNode(wf: Workflow, t: NodeType, pos: { x: number; y: number }): FlowNode {
  const params: Record<string, any> = {};
  for (const f of t.fields) if (f.default !== undefined && f.type !== "credential") params[f.key] = f.default;
  return { id: uid(), kind: t.kind, name: uniqueName(wf, t.label), params, position: pos };
}

const runsOf = (ex: Execution | null) => {
  const m: Record<string, NodeRun> = {};
  ex?.nodeRuns.forEach((r) => (m[r.nodeId] = r));
  return m;
};

const ago = (iso: string) => {
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(iso).toLocaleDateString();
};

export default function App({ user, edition, onSignedOut }: { user: User; edition: string; onSignedOut: () => void }) {
  const editable = canEdit(user);
  const admin = isAdmin(user);
  const [view, setView] = useState<"editor" | "marketplace">("editor");
  const [pwModal, setPwModal] = useState(false);
  const [usersModal, setUsersModal] = useState(false);
  const [auditModal, setAuditModal] = useState(false);
  const openAiSettings = () => (admin ? setAiModal(true) : notify("err", "Only an owner or admin can change AI settings."));
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [list, setList] = useState<Workflow[]>([]);
  const [wf, setWf] = useState<Workflow | null>(null);
  const [saved, setSaved] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [lastRun, setLastRun] = useState<Execution | null>(null);
  const [running, setRunning] = useState(false);
  const [creator, setCreator] = useState<AddContext | null>(null);
  const [ndv, setNdv] = useState<string | null>(null);
  const [tab, setTab] = useState<"editor" | "executions">("editor");
  const [history, setHistory] = useState<ExecutionSummary[]>([]);
  const [viewEx, setViewEx] = useState<Execution | null>(null);
  const [creds, setCreds] = useState<Credential[]>([]);
  const [credModal, setCredModal] = useState<{ type?: string | null; assign?: (id: string) => void } | null>(null);
  const [chat, setChat] = useState(false);
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [q, setQ] = useState("");
  const [side, setSide] = useState(true);
  const [fitKey, setFitKey] = useState("0");
  const [ai, setAi] = useState<AiStatus | null>(null);
  const [aiModal, setAiModal] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [building, setBuilding] = useState(false);
  const [proposal, setProposal] = useState<{ before: Workflow; title: string; summary: string; warnings: string[] } | null>(null);
  // Undo/redo: snapshots of the workflow; rapid changes (dragging, typing) are merged into one step.
  const [undoStack, setUndo] = useState<Workflow[]>([]);
  const [redoStack, setRedo] = useState<Workflow[]>([]);
  const lastPush = useRef(0);

  const types = useMemo<Record<string, NodeType>>(() => Object.fromEntries((catalog?.nodes ?? []).map((t) => [t.kind, t])), [catalog]);
  const dirty = wf ? JSON.stringify(wf) !== saved : false;
  const runs = useMemo(() => runsOf(lastRun), [lastRun]);
  const hasChat = !!wf?.nodes.some((n) => n.kind === "trigger.chat");

  const notify = (kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => setToast(null), 3400);
  };

  const signOut = async () => {
    if (dirty && !confirm("You have unsaved changes. Sign out anyway?")) return;
    try { await api.logout(); } catch { /* session may already be gone */ }
    onSignedOut();
  };

  /** Apply an edit made by the user and record it for undo. */
  const change = useCallback((next: Workflow, opts?: { force?: boolean }) => {
    setWf((cur) => {
      if (cur && cur !== next) {
        const now = Date.now();
        if (opts?.force || now - lastPush.current > 600) setUndo((u) => [...u.slice(-79), cur]);
        lastPush.current = now;
        setRedo([]);
      }
      return next;
    });
  }, []);

  const undo = useCallback(() => {
    if (!wf || !undoStack.length) return;
    const prev = undoStack[undoStack.length - 1];
    setUndo(undoStack.slice(0, -1));
    setRedo((r) => [...r, wf]);
    setWf(prev);
    lastPush.current = 0;
  }, [wf, undoStack]);
  const redo = useCallback(() => {
    if (!wf || !redoStack.length) return;
    const next = redoStack[redoStack.length - 1];
    setRedo(redoStack.slice(0, -1));
    setUndo((u) => [...u, wf]);
    setWf(next);
    lastPush.current = 0;
  }, [wf, redoStack]);

  const refresh = useCallback(async () => {
    const l = await api.list();
    setList(l);
    return l;
  }, []);
  const refreshCreds = useCallback(async () => setCreds(await api.credentials()), []);

  const open = (w: Workflow) => {
    setWf(w);
    setUndo([]);
    setRedo([]);
    setProposal(null);
    setSaved(JSON.stringify(w));
    setSelected(null);
    setLastRun(null);
    setNdv(null);
    setCreator(null);
    setChat(false);
    setTab("editor");
    setViewEx(null);
    setFitKey(w.id + Date.now());
  };

  useEffect(() => {
    (async () => {
      try {
        setCatalog(await api.catalog());
        refreshCreds();
        api.aiStatus().then((st) => {
          setAi(st);
          // First visit without any model: ask once.
          let asked = false;
          try { asked = localStorage.getItem("ferro.aiAsked") === "1"; localStorage.setItem("ferro.aiAsked", "1"); } catch { /* storage unavailable */ }
          if (!st.configured && !asked && admin) setAiModal(true);
        }).catch(() => {});
        const l = await refresh();
        if (l[0]) open(l[0]);
      } catch (e: any) {
        notify("err", `Cannot reach the server: ${e.message}`);
      }
    })();
  }, [refresh, refreshCreds]);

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
    if (!wf.nodes.some((n) => isTrigger(n.kind))) { notify("err", "Add a trigger first"); return; }
    setRunning(true);
    setLastRun(null);
    try {
      const ex = await api.run(wf);
      setLastRun(ex);
      if (ex.status === "error") {
        const msg = ex.nodeRuns.find((r) => r.error)?.error ?? ex.error ?? "";
        if ((msg.includes("AI is not set up") || msg.includes("missing API key")) && admin) setAiModal(true);
      }
      if (wf.id) refresh();
    } catch (e: any) {
      notify("err", e.message);
    } finally {
      setRunning(false);
    }
  }, [wf, running, refresh]);

  const newWorkflow = () => {
    const w: Workflow = { id: "", name: "My workflow", active: false, nodes: [], edges: [] };
    open(w);
    setSaved("");
  };

  const creatorMode = (ctx: AddContext): "trigger" | "step" | "tool" => {
    if (ctx.handle === "tool") return "tool";
    if (!wf?.nodes.some((n) => isTrigger(n.kind))) return "trigger";
    return "step";
  };

  const addNode = (t: NodeType) => {
    if (!wf || !creator) return;
    const ctx = creator;
    let nodes = [...wf.nodes];
    let edges = [...wf.edges];
    let pos = { x: 0, y: 0 };
    let n: FlowNode;
    const src = ctx.source ? nodes.find((x) => x.id === ctx.source) : undefined;

    if (ctx.edgeId) {
      const e = edges.find((x) => x.id === ctx.edgeId)!;
      const s = nodes.find((x) => x.id === e.source)!, tg = nodes.find((x) => x.id === e.target)!;
      pos = { x: tg.position.x, y: tg.position.y };
      const shift = nodeW(t) + 100;
      // Make room: push the target and everything to its right.
      nodes = nodes.map((x) => (x.position.x >= tg.position.x ? { ...x, position: { ...x.position, x: x.position.x + shift } } : x));
      n = makeNode(wf, t, pos);
      edges = edges.filter((x) => x.id !== e.id);
      edges.push({ id: uid(), source: s.id, sourceHandle: e.sourceHandle, target: n.id });
      edges.push({ id: uid(), source: n.id, sourceHandle: t.outputs[0] ?? "main", target: tg.id });
    } else if (src && ctx.handle === "tool") {
      const count = edges.filter((x) => x.source === src.id && x.sourceHandle === "tool").length;
      pos = { x: src.position.x + count * 140 - 20, y: src.position.y + NODE + 140 };
      n = makeNode(wf, t, pos);
      n.params.toolDescription = t.description;
      edges.push({ id: uid(), source: src.id, sourceHandle: "tool", target: n.id });
    } else if (src) {
      const st = types[src.kind];
      const outs = st?.outputs ?? ["main"];
      const idx = Math.max(0, outs.indexOf(ctx.handle ?? "main"));
      pos = ctx.at
        ? { x: Math.round(ctx.at.x / 20) * 20, y: Math.round((ctx.at.y - NODE / 2) / 20) * 20 }
        : { x: src.position.x + nodeW(st) + 120, y: src.position.y + (outs.length > 1 ? (idx === 0 ? -80 : 80) : ctx.handle === "error" ? 160 : 0) };
      n = makeNode(wf, t, pos);
      if (t.inputs > 0) edges.push({ id: uid(), source: src.id, sourceHandle: ctx.handle ?? "main", target: n.id });
    } else {
      // From the toolbar "+": attach after the selected or right-most node.
      const anchor = nodes.find((x) => x.id === selected) ?? [...nodes].sort((a, b) => b.position.x - a.position.x)[0];
      if (anchor && !isTrigger(t.kind)) {
        const at = types[anchor.kind];
        pos = { x: anchor.position.x + nodeW(at) + 120, y: anchor.position.y };
        n = makeNode(wf, t, pos);
        const h = at?.outputs[0] ?? "main";
        if (t.inputs > 0 && !edges.some((x) => x.source === anchor.id && x.sourceHandle === h)) edges.push({ id: uid(), source: anchor.id, sourceHandle: h, target: n.id });
      } else {
        const minX = nodes.length ? Math.min(...nodes.map((x) => x.position.x)) : 0;
        const maxY = nodes.length ? Math.max(...nodes.map((x) => x.position.y)) : -NODE - 80;
        pos = { x: nodes.length ? minX : 0, y: maxY + NODE + 80 };
        n = makeNode(wf, t, pos);
      }
    }
    const next = { ...wf, nodes: [...nodes, n], edges };
    change(next, { force: true });
    setSelected(n.id);
    setCreator(null);
    if (!wf.nodes.length) setFitKey(String(Date.now()));
    // Like n8n: open the node right away, except bare triggers without settings.
    if (t.fields.length > 0) setNdv(n.id);
  };

  const deleteNode = (id: string) => {
    if (!wf) return;
    change({ ...wf, nodes: wf.nodes.filter((n) => n.id !== id), edges: wf.edges.filter((e) => e.source !== id && e.target !== id) }, { force: true });
    setSelected(null);
  };

  /** Ask the AI for a new or changed workflow and show it as a proposal the user keeps or discards. */
  const buildWithAi = async (prompt: string, error?: string) => {
    if (!wf) return;
    if (!ai?.configured) { openAiSettings(); return; }
    setBuilding(true);
    setNdv(null);
    setCreator(null);
    try {
      const r = await api.aiBuild({ prompt, workflow: wf.nodes.length ? wf : null, error });
      const before = wf;
      const next = { ...r.workflow, id: wf.id, active: wf.active } as Workflow;
      if (!wf.nodes.length && wf.name !== "My workflow") next.name = wf.name;
      setUndo((u) => [...u.slice(-79), before]);
      setRedo([]);
      setWf(next);
      setLastRun(null);
      setProposal({ before, title: error ? "AI fix" : before.nodes.length ? "AI changes" : "AI draft", summary: r.summary, warnings: r.warnings });
      setFitKey(String(Date.now()));
    } catch (e: any) {
      notify("err", e.message);
    } finally {
      setBuilding(false);
    }
  };

  const fixWithAi = () => {
    if (!lastRun) return;
    const bad = lastRun.nodeRuns.find((r) => r.status === "error");
    const msg = bad ? `Step “${bad.name}” (${bad.kind}) failed: ${bad.error}` : lastRun.error || "The workflow failed.";
    buildWithAi("", msg);
  };

  const importJson = async (json: unknown) => {
    const r = await api.importN8n(json);
    const w = { ...r.workflow, id: "", active: false } as Workflow;
    open(w);
    setSaved("");
    setProposal({ before: { id: "", name: "My workflow", active: false, nodes: [], edges: [] }, title: "Imported from n8n",
      summary: `${w.nodes.length} steps imported. Review them, choose credentials again, then save.`, warnings: r.warnings });
  };

  const toggleActive = async () => {
    if (!wf) return;
    const next = { ...wf, active: !wf.active };
    if (!wf.id) { setWf(next); notify("ok", "Save to apply"); return; }
    try {
      const out = await api.update(next);
      setWf(out);
      setSaved(JSON.stringify(out));
      refresh();
      notify("ok", out.active ? "Workflow is active — triggers are live" : "Workflow deactivated");
    } catch (e: any) { notify("err", e.message); }
  };

  const removeWorkflow = async (w: Workflow) => {
    if (!confirm(`Delete “${w.name}” and its executions? This cannot be undone.`)) return;
    await api.remove(w.id);
    const l = await refresh();
    if (wf?.id === w.id) { if (l[0]) open(l[0]); else setWf(null); }
  };

  const openExecutions = async () => {
    if (!wf?.id) { notify("err", "Save the workflow first"); return; }
    setTab("executions");
    setNdv(null);
    setCreator(null);
    const h = await api.executions(wf.id);
    setHistory(h);
    if (h[0]) setViewEx(await api.execution(h[0].id));
    else setViewEx(null);
    setFitKey(String(Date.now()));
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = ["INPUT", "TEXTAREA", "SELECT"].includes((e.target as HTMLElement).tagName);
      if ((e.metaKey || e.ctrlKey) && e.key === "s") { e.preventDefault(); save(); return; }
      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); run(); return; }
      if (typing || ndv || credModal || aiModal || importOpen || tab !== "editor" || view !== "editor" || !editable) return;
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") { e.preventDefault(); if (e.shiftKey) redo(); else undo(); return; }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y") { e.preventDefault(); redo(); return; }
      if ((e.key === "Delete" || e.key === "Backspace") && selected) { e.preventDefault(); deleteNode(selected); }
      else if (e.key === "Enter" && selected) { e.preventDefault(); setNdv(selected); }
      else if (e.key === "Tab" || e.key === "n") { e.preventDefault(); setCreator({}); }
      else if (e.key === "1") window.dispatchEvent(new Event("ferro:fit"));
      else if (e.key === "Escape") { setCreator(null); setSelected(null); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // Paste n8n JSON anywhere on the editor to import it.
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement;
      if (["INPUT", "TEXTAREA"].includes(el.tagName) || el.isContentEditable) return;
      const text = e.clipboardData?.getData("text") ?? "";
      if (!PRO || !text.includes('"nodes"') || !text.includes('"connections"')) return;
      try {
        const json = JSON.parse(text);
        e.preventDefault();
        importJson(json).catch((err) => notify("err", err.message));
      } catch { /* not JSON */ }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  });

  const ndvNode = wf?.nodes.find((n) => n.id === ndv);
  const filtered = list.filter((w) => w.name.toLowerCase().includes(q.toLowerCase()));

  return (
    <div className="app">
      {/* ---------- sidebar */}
      <nav className={`sidebar ${side ? "" : "collapsed"}`} aria-label="Main">
        <div className="brand">
          <FerroMark size={26} />
          {side && <b>Ferroflow</b>}
          <span className="grow" />
          <button className="icon-btn" onClick={() => setSide(!side)} aria-label={side ? "Collapse sidebar" : "Expand sidebar"}>
            {side ? <PanelLeftClose size={16} /> : <PanelLeft size={16} />}
          </button>
        </div>
        {side ? (
          <>
            {editable && <button className="btn primary block" onClick={() => { setView("editor"); newWorkflow(); }}><Plus size={15} /> Create workflow</button>}
            <div className="side-nav">
              <button className={`side-link ${view === "editor" ? "on" : ""}`} onClick={() => setView("editor")}><WorkflowsIcon size={15} /> Workflows</button>
              <button className={`side-link ${view === "marketplace" ? "on" : ""}`} onClick={() => setView("marketplace")}><Store size={15} /> Marketplace</button>
            </div>
            <label className="side-search">
              <Search size={14} aria-hidden="true" />
              <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search workflows" aria-label="Search workflows" />
            </label>
            <div className="side-label">Workflows</div>
            <ul className="wf-list">
              {filtered.map((w) => (
                <li key={w.id} className={wf?.id === w.id ? "on" : ""}>
                  <button className="wf-item" onClick={() => (dirty && !confirm("Discard unsaved changes?") ? null : (setView("editor"), open(w)))}>
                    <span className={`dot ${w.active ? "live" : ""}`} aria-label={w.active ? "Active" : "Inactive"} />
                    <span className="grow ellipsis">{w.name}</span>
                  </button>
                  {editable && <button className="icon-btn hover-only" aria-label={`Delete ${w.name}`} onClick={() => removeWorkflow(w)}><Trash2 size={13} /></button>}
                </li>
              ))}
              {!filtered.length && <li className="muted small pad">No workflows.</li>}
            </ul>
            <span className="grow" />
            {PRO && editable && <button className="side-link" onClick={() => setImportOpen(true)}><FileInput size={15} /> Import from n8n</button>}
            <AiChip status={ai} onClick={openAiSettings} />
            <button className="side-link" onClick={() => setCredModal({})}><KeyRound size={15} /> Credentials <span className="badge">{creds.length}</span></button>
            <AccountMenu user={user} pro={edition === "pro"} onPassword={() => setPwModal(true)} onUsers={() => setUsersModal(true)} onAudit={() => setAuditModal(true)} onSignOut={signOut} />
          </>
        ) : (
          <>
            <button className="icon-btn big" onClick={newWorkflow} aria-label="Create workflow"><Plus size={17} /></button>
            <span className="grow" />
            <AiChip status={ai} collapsed onClick={openAiSettings} />
            <button className="icon-btn big" onClick={() => setView("marketplace")} aria-label="Marketplace"><Store size={16} /></button>
            <button className="icon-btn big" onClick={() => setCredModal({})} aria-label="Credentials"><KeyRound size={16} /></button>
            <AccountMenu user={user} collapsed pro={edition === "pro"} onPassword={() => setPwModal(true)} onUsers={() => setUsersModal(true)} onAudit={() => setAuditModal(true)} onSignOut={signOut} />
          </>
        )}
      </nav>

      {/* ---------- main */}
      <main className="main">
        {view === "marketplace" ? (
          <Marketplace types={types} canInstall={editable} onInstalled={async (w) => {
            await refresh();
            open(w);
            setView("editor");
            notify("ok", "Installed. Connect the credentials in each step, then switch the workflow on.");
          }} />
        ) : wf ? (
          <>
            <header className="topbar">
              <div className="crumb">
                <WfIcon size={15} className="muted" aria-hidden="true" />
                <input className="wf-name" value={wf.name} onChange={(e) => change({ ...wf, name: e.target.value })} aria-label="Workflow name" />
                {dirty && <span className="unsaved">Unsaved</span>}
                <span className="undo-group">
                  <button className="icon-btn" onClick={undo} disabled={!undoStack.length || tab !== "editor"} aria-label="Undo" title="Undo (Ctrl+Z)"><Undo2 size={15} /></button>
                  <button className="icon-btn" onClick={redo} disabled={!redoStack.length || tab !== "editor"} aria-label="Redo" title="Redo (Ctrl+Shift+Z)"><Redo2 size={15} /></button>
                </span>
              </div>
              <div className="tabs center" role="tablist">
                <button role="tab" aria-selected={tab === "editor"} className={tab === "editor" ? "on" : ""} onClick={() => { setTab("editor"); setFitKey(String(Date.now())); }}>Editor</button>
                <button role="tab" aria-selected={tab === "executions"} className={tab === "executions" ? "on" : ""} onClick={openExecutions}>Executions</button>
              </div>
              <div className="top-actions">
                <label className="switch" title="Active workflows run on their triggers (webhook, schedule, chat)">
                  <span className="small muted">{wf.active ? "Active" : "Inactive"}</span>
                  <input type="checkbox" role="switch" checked={wf.active} onChange={toggleActive} aria-label="Active" disabled={!editable} />
                  <span className="track"><span className="knob" /></span>
                </label>
                {editable ? (
                  <button className={`btn ${dirty ? "primary" : ""}`} onClick={save} title="Save (Ctrl+S)">{dirty || !wf.id ? "Save" : "Saved"}</button>
                ) : (
                  <span className="view-only"><Eye size={14} /> View only</span>
                )}
              </div>
            </header>

            {tab === "editor" ? (
              <div className="stage">
                <Canvas
                  workflow={wf}
                  types={types}
                  selected={selected}
                  onSelect={setSelected}
                  onChange={change}
                  onOpen={setNdv}
                  onAdd={(ctx) => setCreator(ctx)}
                  onRunNode={() => run()}
                  runs={runs}
                  running={running}
                  fitKey={fitKey}
                  hideEmpty={PRO || !editable}
                  readOnly={!editable}
                />
                {editable && <button className="fab" onClick={() => setCreator(creator ? null : {})} aria-label="Open nodes panel" title="Add node (Tab)"><Plus size={20} /></button>}
                {PRO && editable && wf.nodes.length === 0 && !creator && (
                  <Composer mode="create" busy={building} aiReady={!!ai?.configured} onSubmit={(p) => buildWithAi(p)} onSetupAi={openAiSettings} onManual={() => setCreator({})} />
                )}
                {wf.nodes.length > 0 && editable && (
                  <div className="run-bar">
                    {PRO && editable && !proposal && <Composer mode="edit" busy={building} aiReady={!!ai?.configured} onSubmit={(p) => buildWithAi(p)} onSetupAi={openAiSettings} />}
                    <button className="btn run" onClick={run} disabled={running || building} title="Ctrl+Enter">
                      {running ? <Loader2 size={15} className="spin" /> : <FlaskConical size={15} />} Test workflow
                    </button>
                    {hasChat && <button className="btn" onClick={() => setChat(!chat)}><MessageSquare size={15} /> {chat ? "Hide chat" : "Open chat"}</button>}
                  </div>
                )}
                {building && (
                  <div className="building" role="status"><Loader2 size={15} className="spin" /> AI is building your workflow…</div>
                )}
                {proposal && !building && (
                  <div className="proposal" role="dialog" aria-label={proposal.title}>
                    <div className="proposal-head"><Sparkles size={15} /> <b>{proposal.title}</b><span className="muted small">— review the steps on the canvas</span></div>
                    {proposal.summary && <p className="proposal-sum">{proposal.summary}</p>}
                    {proposal.warnings.length > 0 && (
                      <ul className="proposal-warn">{proposal.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul>
                    )}
                    <div className="row gap8 end">
                      <button className="btn" onClick={() => { setWf(proposal.before); setUndo((u) => u.slice(0, -1)); setProposal(null); setFitKey(String(Date.now())); }}>Discard</button>
                      <button className="btn primary" onClick={() => setProposal(null)}>Keep</button>
                    </div>
                  </div>
                )}
                {lastRun && !running && !proposal && !building && (
                  <div className={`run-result ${lastRun.status}`} role="status">
                    {lastRun.status === "success" ? <CheckCircle2 size={14} /> : <XCircle size={14} />}
                    <span className="ellipsis" title={lastRun.nodeRuns.find((r) => r.error)?.error ?? ""}>
                      {lastRun.status === "success" ? "Workflow executed successfully" : `${lastRun.nodeRuns.find((r) => r.error)?.name ?? "Workflow"} failed — double-click it for details`} · {lastRun.durationMs} ms
                    </span>
                    {PRO && editable && lastRun.status === "error" && (
                      <button className="btn sm fix-btn" onClick={fixWithAi}><Wand2 size={13} /> Fix with AI</button>
                    )}
                  </div>
                )}
                {creator && catalog && (
                  <NodeCreator nodes={catalog.nodes} mode={creatorMode(creator)} onPick={addNode} onClose={() => setCreator(null)} />
                )}
                {chat && hasChat && <ChatPanel workflow={wf} aiReady={!!ai?.configured} onSetupAi={openAiSettings} onExecution={setLastRun} onClose={() => setChat(false)} />}
              </div>
            ) : (
              <div className="exec-view">
                <aside className="exec-list" aria-label="Executions">
                  <div className="side-label pad-x">Executions</div>
                  {history.length === 0 && <p className="muted small pad">No executions yet. Activate the workflow or test it from the editor.</p>}
                  {history.map((h) => (
                    <button key={h.id} className={`exec-item ${viewEx?.id === h.id ? "on" : ""}`} onClick={async () => { setViewEx(await api.execution(h.id)); }}>
                      {h.status === "success" ? <CheckCircle2 size={15} className="ok" /> : <XCircle size={15} className="bad" />}
                      <span className="grow">
                        <span className="block">{new Date(h.startedAt).toLocaleString()}</span>
                        <span className="muted small">{h.status === "success" ? "Succeeded" : "Error"} in {h.durationMs} ms · {h.mode}</span>
                      </span>
                      <span className="muted small">{ago(h.startedAt)}</span>
                    </button>
                  ))}
                </aside>
                <div className="stage">
                  <Canvas workflow={wf} types={types} selected={null} onSelect={() => {}} onChange={() => {}} onOpen={() => {}}
                    onAdd={() => {}} onRunNode={() => {}} runs={runsOf(viewEx)} running={false} fitKey={fitKey + "x"} readOnly />
                  {viewEx?.error && <div className="run-result error"><XCircle size={14} /> {viewEx.error}</div>}
                </div>
              </div>
            )}
          </>
        ) : (
          <div className="welcome">
            <h1>Automate anything.</h1>
            <p className="muted">Build workflows with AI agents, webhooks and your apps.</p>
            <button className="btn primary" onClick={newWorkflow}><Plus size={15} /> Create your first workflow</button>
          </div>
        )}
      </main>

      {ndvNode && wf && catalog && types[ndvNode.kind] && (
        <NDV
          node={ndvNode}
          type={types[ndvNode.kind]}
          catalog={catalog}
          workflow={wf}
          runs={runs}
          credentials={creds}
          running={running}
          onChange={(n) => change({ ...wf, nodes: wf.nodes.map((x) => (x.id === n.id ? n : x)) })}
          onRun={() => run()}
          onNewCredential={(type, assign) => setCredModal({ type, assign })}
          onOpenChat={() => { setNdv(null); setChat(true); }}
          aiReady={!!ai?.configured}
          onSetupAi={openAiSettings}
          onClose={() => setNdv(null)}
        />
      )}

      {credModal && catalog && (
        <CredentialsModal
          types={catalog.credentialTypes}
          credentials={creds}
          createType={credModal.type}
          onChanged={(c) => { refreshCreds(); if (c && credModal.assign) credModal.assign(c.id); }}
          onClose={() => setCredModal(null)}
        />
      )}

      {pwModal && <PasswordModal onClose={() => setPwModal(false)} notify={notify} />}
      {usersModal && <UsersModal me={user} onClose={() => setUsersModal(false)} notify={notify} />}
      {auditModal && <AuditModal onClose={() => setAuditModal(false)} />}

      {importOpen && <ImportModal onImport={importJson} onClose={() => setImportOpen(false)} />}

      {aiModal && <AISetup status={ai} onSaved={(st) => { setAi(st); notify("ok", st.configured ? "AI connected" : "AI disconnected"); }} onClose={() => setAiModal(false)} />}

      {toast && <div className={`toast ${toast.kind}`} role="status">{toast.text}</div>}
    </div>
  );
}
