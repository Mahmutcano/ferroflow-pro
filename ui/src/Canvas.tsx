import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Check, Maximize, Minus, Plus, X, AlertTriangle, Loader2 } from "lucide-react";
import { NodeIcon } from "./icons";
import { NODE_H, NODE_W, type FlowEdge, type FlowNode, type NodeRun, type NodeType, type Pos, type Workflow } from "./types";

interface Props {
  workflow: Workflow;
  types: Record<string, NodeType>;
  selected: string | null;
  onSelect: (id: string | null) => void;
  onChange: (wf: Workflow) => void;
  runs: Record<string, NodeRun>;
  running: boolean;
  fitKey: string;
}

const uid = () => Math.random().toString(36).slice(2, 10);

export function outPort(n: FlowNode, handle: string, t?: NodeType): Pos {
  if (handle === "error") return { x: n.position.x + NODE_W, y: n.position.y + NODE_H / 2 };
  const outs = t?.outputs ?? ["main"];
  const i = Math.max(0, outs.indexOf(handle));
  const off = outs.length === 2 ? (i === 0 ? -58 : 58) : 0;
  return { x: n.position.x + NODE_W / 2 + off, y: n.position.y + NODE_H };
}
export const inPort = (n: FlowNode): Pos => ({ x: n.position.x + NODE_W / 2, y: n.position.y });

function edgePath(a: Pos, b: Pos, side: boolean) {
  if (side) {
    const dx = Math.max(48, Math.abs(b.x - a.x) * 0.5);
    return `M ${a.x} ${a.y} C ${a.x + dx} ${a.y}, ${b.x} ${b.y - 70}, ${b.x} ${b.y}`;
  }
  let dy = Math.max(28, Math.abs(b.y - a.y) * 0.55);
  if (b.y < a.y + 16) dy = Math.max(90, Math.abs(b.y - a.y) * 0.6);
  return `M ${a.x} ${a.y} C ${a.x} ${a.y + dy}, ${b.x} ${b.y - dy}, ${b.x} ${b.y}`;
}

function summary(n: FlowNode): string {
  const p = n.params || {};
  switch (n.kind) {
    case "trigger.webhook": return `${p.method || "ANY"} /${(p.path || "").replace(/^\//, "")}`;
    case "trigger.schedule": return p.cron || "no schedule";
    case "trigger.manual": return "Run from editor or API";
    case "ai.llm": return `${p.provider || "openai"} · ${p.model || "model?"}${p.jsonMode ? " · JSON" : ""}`;
    case "http.request": {
      try { return `${p.method || "GET"} ${new URL(String(p.url)).host}`; } catch { return `${p.method || "GET"} ${p.url || ""}`; }
    }
    case "logic.if": return p.condition || "";
    case "data.set": return `${(p.fields || []).length} field(s)`;
    case "data.split": return p.expression || "";
    case "code.script": return "Rhai script";
    case "flow.delay": return `${p.ms ?? 1000} ms`;
    case "flow.respond": return `HTTP ${p.status ?? 200}`;
    default: return n.kind;
  }
}

export function Canvas({ workflow, types, selected, onSelect, onChange, runs, running, fitKey }: Props) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const [pan, setPan] = useState<Pos>({ x: 0, y: 0 });
  const [zoom, setZoom] = useState(1);
  const [drag, setDrag] = useState<string | null>(null);
  const [panning, setPanning] = useState(false);
  const [selEdge, setSelEdge] = useState<string | null>(null);
  const [connect, setConnect] = useState<{ source: string; handle: string; from: Pos; to: Pos } | null>(null);
  const dragRef = useRef<{ id: string; sx: number; sy: number; ox: number; oy: number; moved: boolean } | null>(null);
  const panRef = useRef<{ sx: number; sy: number; ox: number; oy: number; moved: boolean } | null>(null);
  const wfRef = useRef(workflow);
  wfRef.current = workflow;

  const byId = useMemo(() => Object.fromEntries(workflow.nodes.map((n) => [n.id, n])), [workflow.nodes]);

  const toWorld = useCallback((cx: number, cy: number): Pos => {
    const r = wrapRef.current!.getBoundingClientRect();
    return { x: (cx - r.left - pan.x) / zoom, y: (cy - r.top - pan.y) / zoom };
  }, [pan, zoom]);

  const fit = useCallback(() => {
    const el = wrapRef.current;
    const nodes = wfRef.current.nodes;
    if (!el) return;
    const r = el.getBoundingClientRect();
    if (!nodes.length) { setPan({ x: r.width / 2 - NODE_W / 2, y: 80 }); setZoom(1); return; }
    const minX = Math.min(...nodes.map((n) => n.position.x)), maxX = Math.max(...nodes.map((n) => n.position.x + NODE_W));
    const minY = Math.min(...nodes.map((n) => n.position.y)), maxY = Math.max(...nodes.map((n) => n.position.y + NODE_H));
    const z = Math.min(1, Math.max(0.45, Math.min((r.width - 120) / (maxX - minX), (r.height - 140) / (maxY - minY))));
    setZoom(z);
    setPan({ x: (r.width - (maxX - minX) * z) / 2 - minX * z, y: (r.height - (maxY - minY) * z) / 2 - minY * z });
  }, []);

  useLayoutEffect(() => { fit(); }, [fitKey, fit]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement).tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if ((e.key === "Delete" || e.key === "Backspace") && selEdge) {
        onChange({ ...wfRef.current, edges: wfRef.current.edges.filter((x) => x.id !== selEdge) });
        setSelEdge(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selEdge, onChange]);

  // Wheel: pinch / ctrl+wheel zooms around the cursor, plain wheel pans.
  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) {
        const r = el.getBoundingClientRect();
        const cx = e.clientX - r.left, cy = e.clientY - r.top;
        setZoom((z) => {
          const nz = Math.min(1.8, Math.max(0.35, z * (e.deltaY < 0 ? 1.08 : 0.93)));
          setPan((p) => ({ x: cx - ((cx - p.x) / z) * nz, y: cy - ((cy - p.y) / z) * nz }));
          return nz;
        });
      } else {
        setPan((p) => ({ x: p.x - e.deltaX, y: p.y - e.deltaY }));
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const zoomBy = (f: number) => {
    const r = wrapRef.current!.getBoundingClientRect();
    const cx = r.width / 2, cy = r.height / 2;
    const nz = Math.min(1.8, Math.max(0.35, zoom * f));
    setPan({ x: cx - ((cx - pan.x) / zoom) * nz, y: cy - ((cy - pan.y) / zoom) * nz });
    setZoom(nz);
  };

  // ---- node drag
  const onNodeDown = (id: string, e: React.PointerEvent) => {
    if ((e.target as HTMLElement).closest("[data-port]")) return;
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const n = byId[id];
    dragRef.current = { id, sx: e.clientX, sy: e.clientY, ox: n.position.x, oy: n.position.y, moved: false };
    setDrag(id);
    setSelEdge(null);
  };
  const onNodeMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d) return;
    const dx = (e.clientX - d.sx) / zoom, dy = (e.clientY - d.sy) / zoom;
    if (!d.moved && Math.hypot(dx, dy) < 3) return;
    d.moved = true;
    const nx = Math.round((d.ox + dx) / 4) * 4, ny = Math.round((d.oy + dy) / 4) * 4;
    onChange({ ...wfRef.current, nodes: wfRef.current.nodes.map((n) => (n.id === d.id ? { ...n, position: { x: nx, y: ny } } : n)) });
  };
  const onNodeUp = (e: React.PointerEvent) => {
    const d = dragRef.current;
    dragRef.current = null;
    setDrag(null);
    if (d && !d.moved) onSelect(d.id);
    try { (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId); } catch {}
  };

  // ---- canvas pan
  const onBgDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    panRef.current = { sx: e.clientX, sy: e.clientY, ox: pan.x, oy: pan.y, moved: false };
    setPanning(true);
  };
  const onBgMove = (e: React.PointerEvent) => {
    if (connect) {
      setConnect({ ...connect, to: toWorld(e.clientX, e.clientY) });
      return;
    }
    const p = panRef.current;
    if (!p) return;
    const dx = e.clientX - p.sx, dy = e.clientY - p.sy;
    if (!p.moved && Math.hypot(dx, dy) > 3) p.moved = true;
    if (p.moved) setPan({ x: p.ox + dx, y: p.oy + dy });
  };
  const onBgUp = (e: React.PointerEvent) => {
    if (connect) { finishConnect(e); return; }
    const p = panRef.current;
    panRef.current = null;
    setPanning(false);
    if (p && !p.moved) { onSelect(null); setSelEdge(null); }
  };

  // ---- connecting
  const startConnect = (n: FlowNode, handle: string, e: React.PointerEvent) => {
    e.stopPropagation();
    e.preventDefault();
    wrapRef.current?.setPointerCapture(e.pointerId);
    const from = outPort(n, handle, types[n.kind]);
    setConnect({ source: n.id, handle, from, to: from });
  };
  const finishConnect = (e: React.PointerEvent) => {
    const c = connect;
    setConnect(null);
    if (!c) return;
    const w = toWorld(e.clientX, e.clientY);
    const target = wfRef.current.nodes.find(
      (n) => w.x >= n.position.x - 12 && w.x <= n.position.x + NODE_W + 12 && w.y >= n.position.y - 18 && w.y <= n.position.y + NODE_H + 12,
    );
    if (!target || target.id === c.source || (types[target.kind]?.inputs ?? 1) === 0) return;
    const wf = wfRef.current;
    if (wf.edges.some((x) => x.source === c.source && x.sourceHandle === c.handle && x.target === target.id)) return;
    const edge: FlowEdge = { id: uid(), source: c.source, sourceHandle: c.handle, target: target.id };
    onChange({ ...wf, edges: [...wf.edges, edge] });
  };

  const edgeActive = (e: FlowEdge) =>
    selEdge === e.id || selected === e.source || selected === e.target || drag === e.source || drag === e.target;
  const edgeRan = (e: FlowEdge) => runs[e.source]?.status === "success" && !!runs[e.target];

  return (
    <div
      ref={wrapRef}
      className={`canvas ${panning ? "is-panning" : ""}`}
      onPointerDown={onBgDown}
      onPointerMove={onBgMove}
      onPointerUp={onBgUp}
      onPointerCancel={onBgUp}
      style={{
        backgroundSize: `${20 * zoom}px ${20 * zoom}px`,
        backgroundPosition: `${pan.x % (20 * zoom)}px ${pan.y % (20 * zoom)}px`,
      }}
    >
      <div className="world" style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}>
        <svg className="edges" width="1" height="1" aria-hidden="true">
          <defs>
            <marker id="arrow" viewBox="0 0 10 10" refX="6" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
              <path d="M 1 1.5 L 6 5 L 1 8.5" fill="none" stroke="context-stroke" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
            </marker>
          </defs>
          {workflow.edges.map((e) => {
            const s = byId[e.source], t = byId[e.target];
            if (!s || !t) return null;
            const a = outPort(s, e.sourceHandle, types[s.kind]);
            const b = inPort(t);
            const d = edgePath(a, b, e.sourceHandle === "error");
            const active = edgeActive(e) || edgeRan(e);
            const color = e.sourceHandle === "error" ? "#F87171" : active ? "var(--edge-active)" : "var(--edge)";
            return (
              <g key={e.id}>
                <path d={d} className="edge-hit" onPointerDown={(ev) => { ev.stopPropagation(); setSelEdge(e.id); onSelect(null); }} />
                <path
                  d={d}
                  stroke={color}
                  strokeWidth={selEdge === e.id ? 2.6 : active ? 2 : 1.6}
                  strokeDasharray={e.sourceHandle === "error" ? "5 5" : undefined}
                  strokeLinecap="round"
                  fill="none"
                  style={{ pointerEvents: "none" }}
                />
                {(running || edgeRan(e)) && e.sourceHandle !== "error" && (
                  <path d={d} className={`edge-flow ${running ? "fast" : ""}`} fill="none" />
                )}
              </g>
            );
          })}
          {connect && <path d={edgePath(connect.from, connect.to, connect.handle === "error")} stroke="var(--edge-active)" strokeWidth={2} strokeDasharray="5 5" fill="none" />}
        </svg>

        {workflow.edges.map((e) => {
          if (selEdge !== e.id) return null;
          const s = byId[e.source], t = byId[e.target];
          if (!s || !t) return null;
          const a = outPort(s, e.sourceHandle, types[s.kind]), b = inPort(t);
          return (
            <button
              key={`x-${e.id}`}
              className="edge-delete"
              style={{ left: (a.x + b.x) / 2 - 11, top: (a.y + b.y) / 2 - 11 }}
              onPointerDown={(ev) => ev.stopPropagation()}
              onClick={() => { onChange({ ...workflow, edges: workflow.edges.filter((x) => x.id !== e.id) }); setSelEdge(null); }}
              aria-label="Delete connection"
            >
              <X size={12} />
            </button>
          );
        })}

        {workflow.nodes.map((n) => {
          const t = types[n.kind];
          const run = runs[n.id];
          const color = t?.color ?? "#64748B";
          const isSel = selected === n.id;
          return (
            <div
              key={n.id}
              className={`node ${isSel ? "selected" : ""} ${drag === n.id ? "dragging" : ""} ${n.disabled ? "disabled" : ""} ${run?.status === "error" ? "errored" : ""}`}
              style={{ left: n.position.x, top: n.position.y, width: NODE_W, height: NODE_H }}
              onPointerDown={(e) => onNodeDown(n.id, e)}
              onPointerMove={onNodeMove}
              onPointerUp={onNodeUp}
              role="button"
              tabIndex={0}
              aria-pressed={isSel}
              aria-label={`${n.name} (${t?.label ?? n.kind})`}
              onKeyDown={(e) => { if (e.key === "Enter") onSelect(n.id); }}
            >
              {(t?.inputs ?? 1) > 0 && <span data-port className="port port-in" />}
              <NodeIcon name={t?.icon ?? "box"} color={color} />
              <div className="node-text">
                <div className="node-title">{n.name}</div>
                <div className="node-sub">{t?.label ?? n.kind}<span className="dot">·</span>{summary(n)}</div>
              </div>
              {run && (
                <span className={`badge ${run.status}`} title={run.error ?? `${run.outputCount} item(s) · ${run.durationMs} ms`}>
                  {run.status === "success" ? <Check size={11} strokeWidth={3} /> : <AlertTriangle size={11} strokeWidth={2.6} />}
                  {run.status === "success" ? run.outputCount : "error"}
                </span>
              )}
              {!run && running && <Loader2 className="spin node-spin" size={14} />}
              {(t?.outputs ?? ["main"]).map((h) => {
                const p = outPort(n, h, t);
                return (
                  <span
                    key={h}
                    data-port
                    className={`port port-out ${h}`}
                    style={{ left: p.x - n.position.x - 6, top: NODE_H - 6 }}
                    onPointerDown={(e) => startConnect(n, h, e)}
                    title={`Drag to connect (${h})`}
                  >
                    {h !== "main" && <em>{h}</em>}
                  </span>
                );
              })}
              {!n.kind.startsWith("trigger.") && (isSel || workflow.edges.some((e) => e.source === n.id && e.sourceHandle === "error")) && (
                <span data-port className="port port-err" onPointerDown={(e) => startConnect(n, "error", e)} title="Drag to handle errors" />
              )}
            </div>
          );
        })}
      </div>

      {workflow.nodes.length === 0 && (
        <div className="empty-hint">
          <div className="empty-title">Start with a trigger</div>
          <div className="empty-sub">Use “Add step” to place a Webhook, Schedule or Manual trigger.</div>
        </div>
      )}

      <div className="zoombar" onPointerDown={(e) => e.stopPropagation()}>
        <button onClick={() => zoomBy(0.85)} aria-label="Zoom out"><Minus size={13} /></button>
        <span className="tabular">{Math.round(zoom * 100)}%</span>
        <button onClick={() => zoomBy(1.15)} aria-label="Zoom in"><Plus size={13} /></button>
        <span className="sep" />
        <button onClick={fit} aria-label="Fit to screen"><Maximize size={13} /></button>
      </div>
    </div>
  );
}

export function newNode(t: NodeType, at: Pos): FlowNode {
  const params: Record<string, any> = {};
  for (const f of t.fields) if (f.default !== undefined) params[f.key] = JSON.parse(JSON.stringify(f.default));
  return { id: uid(), kind: t.kind, name: t.label, params, position: at };
}
