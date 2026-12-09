import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Check, Maximize, Minus, Plus, Trash2, AlertTriangle, Loader2, Play, Power, Wrench } from "lucide-react";
import { NodeGlyph } from "./icons";
import { NODE, WIDE_W, GRID, itemsOf, type FlowEdge, type FlowNode, type NodeRun, type NodeType, type Pos, type Workflow } from "./types";

export interface AddContext {
  source?: string;
  handle?: string;
  /** Insert into this edge instead of appending. */
  edgeId?: string;
  /** Canvas position to drop at (when dragging a connection onto empty space). */
  at?: Pos;
}

interface Props {
  workflow: Workflow;
  types: Record<string, NodeType>;
  selected: string | null;
  onSelect: (id: string | null) => void;
  onChange: (wf: Workflow) => void;
  onOpen: (id: string) => void;
  onAdd: (ctx: AddContext) => void;
  onRunNode: (id: string) => void;
  runs: Record<string, NodeRun>;
  running: boolean;
  fitKey: string;
  readOnly?: boolean;
  hideEmpty?: boolean;
}

const uid = () => Math.random().toString(36).slice(2, 10);
const snap = (v: number) => Math.round(v / GRID) * GRID;

export const nodeW = (t?: NodeType) => (t?.shape === "wide" ? WIDE_W : NODE);
export const isTrigger = (kind: string) => kind.startsWith("trigger.");

export function outputsOf(n: FlowNode, t?: NodeType): string[] {
  const outs = [...(t?.outputs ?? ["main"])];
  if (n.params?.continueOnFail) outs.push("error");
  return outs;
}

export function outPort(n: FlowNode, handle: string, t?: NodeType): Pos {
  const w = nodeW(t);
  if (handle === "tool") return { x: n.position.x + w / 2, y: n.position.y + NODE };
  const outs = outputsOf(n, t);
  const i = Math.max(0, outs.indexOf(handle));
  const step = NODE / (outs.length + 1);
  return { x: n.position.x + w, y: n.position.y + step * (i + 1) };
}
export const inPort = (n: FlowNode, asTool: boolean, t?: NodeType): Pos =>
  asTool ? { x: n.position.x + nodeW(t) / 2, y: n.position.y } : { x: n.position.x, y: n.position.y + NODE / 2 };

function edgePath(a: Pos, b: Pos, vertical: boolean) {
  if (vertical) {
    const dy = Math.max(40, Math.abs(b.y - a.y) * 0.5);
    return `M ${a.x} ${a.y} C ${a.x} ${a.y + dy}, ${b.x} ${b.y - dy}, ${b.x} ${b.y}`;
  }
  if (b.x < a.x + 30) {
    const off = 70;
    return `M ${a.x} ${a.y} C ${a.x + off * 2} ${a.y}, ${b.x - off * 2} ${b.y}, ${b.x} ${b.y}`;
  }
  const dx = Math.max(40, (b.x - a.x) * 0.5);
  return `M ${a.x} ${a.y} C ${a.x + dx} ${a.y}, ${b.x - dx} ${b.y}, ${b.x} ${b.y}`;
}
const mid = (a: Pos, b: Pos): Pos => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

export function subtitle(n: FlowNode): string {
  const p = n.params || {};
  switch (n.kind) {
    case "trigger.webhook": return `${p.method || "ANY"} /${String(p.path || "").replace(/^\//, "")}`;
    case "trigger.schedule": return p.cron || "";
    case "ai.agent": return `${p.model || "default model"}${p.memory ? " · memory" : ""}`;
    case "ai.llm": return p.model || "default model";
    case "http.request": {
      try { return `${p.method || "GET"}: ${new URL(String(p.url)).host}`; } catch { return p.method || "GET"; }
    }
    case "flow.delay": return `${p.ms ?? 1000} ms`;
    case "app.sheets": case "app.notion": case "app.airtable": case "app.github": case "app.postgres": return p.operation || "";
    default: return "";
  }
}

export function Canvas(props: Props) {
  const { workflow, types, selected, onSelect, onChange, onOpen, onAdd, onRunNode, runs, running, fitKey, readOnly, hideEmpty } = props;
  const wrapRef = useRef<HTMLDivElement>(null);
  const [pan, setPan] = useState<Pos>({ x: 0, y: 0 });
  const [zoom, setZoom] = useState(1);
  const [hoverEdge, setHoverEdge] = useState<string | null>(null);
  const [hoverNode, setHoverNode] = useState<string | null>(null);
  const [connect, setConnect] = useState<{ source: string; handle: string; from: Pos; to: Pos } | null>(null);
  const dragRef = useRef<{ id: string; sx: number; sy: number; ox: number; oy: number; moved: boolean } | null>(null);
  const panRef = useRef<{ sx: number; sy: number; ox: number; oy: number; moved: boolean } | null>(null);
  const wfRef = useRef(workflow);
  wfRef.current = workflow;

  const byId = useMemo(() => Object.fromEntries(workflow.nodes.map((n) => [n.id, n])), [workflow.nodes]);
  const toolIds = useMemo(() => new Set(workflow.edges.filter((e) => e.sourceHandle === "tool").map((e) => e.target)), [workflow.edges]);

  const toWorld = useCallback((cx: number, cy: number): Pos => {
    const r = wrapRef.current!.getBoundingClientRect();
    return { x: (cx - r.left - pan.x) / zoom, y: (cy - r.top - pan.y) / zoom };
  }, [pan, zoom]);

  const fit = useCallback(() => {
    const el = wrapRef.current;
    const nodes = wfRef.current.nodes;
    if (!el) return;
    if (!nodes.length) { setZoom(1); setPan({ x: el.clientWidth / 2 - NODE / 2, y: el.clientHeight / 2 - NODE / 2 }); return; }
    const xs = nodes.map((n) => n.position.x), ys = nodes.map((n) => n.position.y);
    const xe = nodes.map((n) => n.position.x + nodeW(types[n.kind]));
    const minX = Math.min(...xs) - 80, maxX = Math.max(...xe) + 120;
    const minY = Math.min(...ys) - 70, maxY = Math.max(...ys) + NODE + 150;
    const z = Math.min(1.1, Math.max(0.3, Math.min(el.clientWidth / (maxX - minX), el.clientHeight / (maxY - minY))));
    setZoom(z);
    setPan({ x: (el.clientWidth - (maxX - minX) * z) / 2 - minX * z, y: (el.clientHeight - (maxY - minY) * z) / 2 - minY * z });
  }, [types]);

  useLayoutEffect(() => { fit(); }, [fitKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const onFit = () => fit();
    window.addEventListener("ferro:fit", onFit);
    return () => window.removeEventListener("ferro:fit", onFit);
  }, [fit]);

  // Wheel: pan by default, zoom with Ctrl/⌘ (trackpad pinch sends ctrlKey).
  useEffect(() => {
    const el = wrapRef.current!;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) {
        const r = el.getBoundingClientRect();
        const cx = e.clientX - r.left, cy = e.clientY - r.top;
        setZoom((z) => {
          const nz = Math.min(2, Math.max(0.25, z * Math.exp(-e.deltaY * 0.01)));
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

  useEffect(() => {
    const move = (e: MouseEvent) => {
      if (dragRef.current) {
        const d = dragRef.current;
        const dx = (e.clientX - d.sx) / zoom, dy = (e.clientY - d.sy) / zoom;
        if (Math.abs(dx) + Math.abs(dy) > 2) d.moved = true;
        if (!d.moved) return;
        const wf = wfRef.current;
        onChange({ ...wf, nodes: wf.nodes.map((n) => (n.id === d.id ? { ...n, position: { x: snap(d.ox + dx), y: snap(d.oy + dy) } } : n)) });
      } else if (panRef.current) {
        const p = panRef.current;
        if (Math.abs(e.clientX - p.sx) + Math.abs(e.clientY - p.sy) > 3) p.moved = true;
        setPan({ x: p.ox + e.clientX - p.sx, y: p.oy + e.clientY - p.sy });
      } else if (connect) {
        setConnect({ ...connect, to: toWorld(e.clientX, e.clientY) });
      }
    };
    const up = (e: MouseEvent) => {
      if (panRef.current && !panRef.current.moved) onSelect(null);
      dragRef.current = null;
      panRef.current = null;
      if (connect) {
        const el = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-node]") as HTMLElement | null;
        const target = el?.dataset.node;
        const wf = wfRef.current;
        if (target && target !== connect.source) {
          const t = byId[target];
          const tt = types[t?.kind];
          const okTool = connect.handle !== "tool" || tt?.usableAsTool;
          if (t && tt && tt.inputs > 0 && okTool &&
              !wf.edges.some((x) => x.source === connect.source && x.target === target && x.sourceHandle === connect.handle)) {
            onChange({ ...wf, edges: [...wf.edges, { id: uid(), source: connect.source, sourceHandle: connect.handle, target }] });
          }
        } else if (!target) {
          const moved = Math.abs(connect.to.x - connect.from.x) + Math.abs(connect.to.y - connect.from.y) > 12;
          if (moved) onAdd({ source: connect.source, handle: connect.handle, at: toWorld(e.clientX, e.clientY) });
        }
        setConnect(null);
      }
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
    return () => { window.removeEventListener("mousemove", move); window.removeEventListener("mouseup", up); };
  }, [zoom, connect, toWorld, onChange, onSelect, onAdd, byId, types]);

  const startConnect = (e: React.MouseEvent, n: FlowNode, handle: string) => {
    e.stopPropagation();
    e.preventDefault();
    const from = outPort(n, handle, types[n.kind]);
    setConnect({ source: n.id, handle, from, to: from });
  };

  const removeEdge = (id: string) => {
    const wf = wfRef.current;
    onChange({ ...wf, edges: wf.edges.filter((e) => e.id !== id) });
    setHoverEdge(null);
  };
  const removeNode = (id: string) => {
    const wf = wfRef.current;
    onChange({ ...wf, nodes: wf.nodes.filter((n) => n.id !== id), edges: wf.edges.filter((e) => e.source !== id && e.target !== id) });
    onSelect(null);
    setHoverNode(null);
  };
  const toggleNode = (id: string) => {
    const wf = wfRef.current;
    onChange({ ...wf, nodes: wf.nodes.map((n) => (n.id === id ? { ...n, disabled: !n.disabled } : n)) });
  };

  const edges = workflow.edges
    .map((e) => {
      const s = byId[e.source], t = byId[e.target];
      if (!s || !t) return null;
      const vertical = e.sourceHandle === "tool";
      const a = outPort(s, e.sourceHandle, types[s.kind]);
      const b = inPort(t, vertical, types[t.kind]);
      return { e, a, b, vertical, d: edgePath(a, b, vertical) };
    })
    .filter(Boolean) as { e: FlowEdge; a: Pos; b: Pos; vertical: boolean; d: string }[];

  // Unconnected outputs get an n8n-style "+" stub.
  const stubs: { n: FlowNode; handle: string; a: Pos; vertical: boolean }[] = [];
  for (const n of readOnly ? [] : workflow.nodes) {
    const t = types[n.kind];
    if (!t || toolIds.has(n.id)) continue;
    for (const h of outputsOf(n, t)) {
      if (!workflow.edges.some((e) => e.source === n.id && e.sourceHandle === h)) stubs.push({ n, handle: h, a: outPort(n, h, t), vertical: false });
    }
    if (t.toolPort && !workflow.edges.some((e) => e.source === n.id && e.sourceHandle === "tool")) {
      stubs.push({ n, handle: "tool", a: outPort(n, "tool", t), vertical: true });
    }
  }

  const itemsLabel = (sourceId: string, handle: string) => {
    const r = runs[sourceId];
    if (!r || r.status !== "success") return null;
    const c = itemsOf(r, handle).length;
    return `${c} item${c === 1 ? "" : "s"}`;
  };

  return (
    <div
      ref={wrapRef}
      className={`canvas ${connect ? "connecting" : ""}`}
      onMouseDown={(e) => {
        if (e.button !== 0 && e.button !== 1) return;
        panRef.current = { sx: e.clientX, sy: e.clientY, ox: pan.x, oy: pan.y, moved: false };
      }}
      role="application"
      aria-label="Workflow canvas"
    >
      <div
        className="canvas-grid"
        style={{ backgroundPosition: `${pan.x}px ${pan.y}px`, backgroundSize: `${GRID * zoom}px ${GRID * zoom}px` }}
      />
      <div className="world" style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}>
        <svg className="edges" width="1" height="1">
          {edges.map(({ e, a, b, vertical, d }) => {
            const active = hoverEdge === e.id || selected === e.source || selected === e.target;
            const ran = runs[e.source]?.status === "success" && !!runs[e.target];
            const m = mid(a, b);
            const lbl = !vertical && itemsLabel(e.source, e.sourceHandle);
            return (
              <g key={e.id} onMouseEnter={() => setHoverEdge(e.id)} onMouseLeave={() => setHoverEdge((h) => (h === e.id ? null : h))}>
                <path d={d} className="edge-hit" />
                <path
                  d={d}
                  className={`edge ${vertical ? "tool" : ""} ${active ? "active" : ""} ${ran ? "ran" : ""} ${e.sourceHandle === "error" ? "err" : ""} ${running ? "flow" : ""}`}
                />
                {lbl && hoverEdge !== e.id && <text x={m.x} y={m.y - 9} className="edge-label">{lbl}</text>}
                {hoverEdge === e.id && !readOnly && (
                  <foreignObject x={m.x - 32} y={m.y - 14} width={64} height={28}>
                    <div className="edge-tools" onMouseDown={(ev) => ev.stopPropagation()}>
                      {!vertical && (
                        <button aria-label="Insert step" title="Insert step" onClick={() => onAdd({ edgeId: e.id })}><Plus size={14} /></button>
                      )}
                      <button aria-label="Delete connection" title="Delete connection" onClick={() => removeEdge(e.id)}><Trash2 size={13} /></button>
                    </div>
                  </foreignObject>
                )}
              </g>
            );
          })}
          {stubs.map(({ n, handle, a, vertical }) => {
            const end = vertical ? { x: a.x, y: a.y + 54 } : { x: a.x + 56, y: a.y };
            return (
              <g key={`${n.id}:${handle}`} className="stub">
                <line x1={a.x} y1={a.y} x2={end.x} y2={end.y} className={`stub-line ${vertical ? "tool" : ""}`} />
                <foreignObject x={end.x - (vertical ? 12 : 0)} y={end.y - (vertical ? 0 : 12)} width={24} height={24}>
                  <button
                    className="stub-plus"
                    aria-label={`Add ${handle === "tool" ? "tool to" : "step after"} ${n.name}${handle !== "main" && handle !== "tool" ? ` (${handle})` : ""}`}
                    title={handle === "tool" ? "Add tool" : "Add step"}
                    onMouseDown={(ev) => ev.stopPropagation()}
                    onClick={() => onAdd({ source: n.id, handle })}
                  >
                    <Plus size={14} />
                  </button>
                </foreignObject>
              </g>
            );
          })}
          {connect && <path d={edgePath(connect.from, connect.to, connect.handle === "tool")} className="edge active dashed" />}
        </svg>

        {workflow.nodes.map((n) => {
          const t = types[n.kind];
          const color = t?.color ?? "#64748b";
          const run = runs[n.id];
          const asTool = toolIds.has(n.id);
          const trig = isTrigger(n.kind);
          const w = nodeW(t);
          const outs = outputsOf(n, t);
          const shape = asTool ? "round" : trig ? "trigger" : t?.shape === "wide" ? "wide" : "square";
          return (
            <div
              key={n.id}
              data-node={n.id}
              className={`node ${shape} ${selected === n.id ? "selected" : ""} ${n.disabled ? "disabled" : ""} ${run ? run.status : ""}`}
              style={{ left: n.position.x, top: n.position.y, width: w, height: NODE, ["--c" as any]: color }}
              onMouseDown={(e) => {
                if (e.button !== 0 || readOnly) return;
                e.stopPropagation();
                onSelect(n.id);
                dragRef.current = { id: n.id, sx: e.clientX, sy: e.clientY, ox: n.position.x, oy: n.position.y, moved: false };
              }}
              onDoubleClick={(e) => { e.stopPropagation(); onOpen(n.id); }}
              onMouseEnter={() => setHoverNode(n.id)}
              onMouseLeave={() => setHoverNode((h) => (h === n.id ? null : h))}
              onKeyDown={(e) => { if (e.key === "Enter") onOpen(n.id); }}
              tabIndex={0}
              role="button"
              aria-label={`${n.name}${n.disabled ? " (deactivated)" : ""}`}
            >
              {hoverNode === n.id && !connect && !readOnly && (
                <div className="node-toolbar" onMouseDown={(e) => e.stopPropagation()}>
                  <button title="Execute workflow up to here" aria-label="Execute step" onClick={() => onRunNode(n.id)}><Play size={13} /></button>
                  <button title={n.disabled ? "Activate" : "Deactivate"} aria-label="Toggle step" onClick={() => toggleNode(n.id)}><Power size={13} /></button>
                  <button title="Delete" aria-label="Delete step" onClick={() => removeNode(n.id)}><Trash2 size={13} /></button>
                </div>
              )}
              <div className="node-body">
                {trig && <span className="trigger-bolt" aria-hidden="true">⚡</span>}
                <NodeGlyph name={t?.icon ?? "box"} color={color} size={shape === "round" ? 30 : shape === "wide" ? 32 : 40} />
                {shape === "wide" && <span className="wide-title"><b>{n.name}</b>{subtitle(n) && <small>{subtitle(n)}</small>}</span>}
              </div>
              {run && (
                <span className={`node-status ${run.status}`} title={run.error ?? `${run.outputCount} item(s) · ${run.durationMs} ms`}>
                  {run.status === "success" ? <Check size={12} strokeWidth={3} /> : <AlertTriangle size={11} strokeWidth={2.6} />}
                </span>
              )}
              {running && !run && <span className="node-status pending"><Loader2 size={12} className="spin" /></span>}

              {t && t.inputs > 0 && <span className={`port in ${asTool ? "top" : ""}`} />}
              {!asTool && outs.map((h) => {
                const p = outPort(n, h, t);
                return (
                  <React.Fragment key={h}>
                    <span
                      className={`port out ${h === "error" ? "err" : ""}`}
                      style={{ top: p.y - n.position.y }}
                      onMouseDown={(e) => !readOnly && startConnect(e, n, h)}
                      title={`Drag to connect (${h})`}
                    />
                    {outs.length > 1 && <span className={`port-label ${h}`} style={{ top: p.y - n.position.y }}>{h}</span>}
                  </React.Fragment>
                );
              })}
              {t?.toolPort && (
                <>
                  <span className="port tool" onMouseDown={(e) => !readOnly && startConnect(e, n, "tool")} title="Drag to connect a tool" />
                  <span className="tool-label"><Wrench size={10} /> Tool</span>
                </>
              )}

              <div className="node-caption">
                <div className="node-name">{n.name}</div>
                {n.disabled ? <div className="node-sub">Deactivated</div> : subtitle(n) && <div className="node-sub">{subtitle(n)}</div>}
              </div>
            </div>
          );
        })}
      </div>

      {workflow.nodes.length === 0 && !readOnly && !hideEmpty && (
        <button className="empty-add" onMouseDown={(e) => e.stopPropagation()} onClick={() => onAdd({})}>
          <span className="empty-plus"><Plus size={30} strokeWidth={1.6} /></span>
          <span>Add first step…</span>
        </button>
      )}

      <div className="zoom-ctl" onMouseDown={(e) => e.stopPropagation()}>
        <button onClick={fit} aria-label="Zoom to fit" title="Zoom to fit (1)"><Maximize size={15} /></button>
        <button onClick={() => setZoom((z) => Math.min(2, z * 1.2))} aria-label="Zoom in"><Plus size={15} /></button>
        <button onClick={() => setZoom((z) => Math.max(0.25, z / 1.2))} aria-label="Zoom out"><Minus size={15} /></button>
        <span className="zoom-val tabular">{Math.round(zoom * 100)}%</span>
      </div>
    </div>
  );
}
