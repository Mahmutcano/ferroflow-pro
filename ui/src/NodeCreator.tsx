import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronRight, Search, X, Zap, Bot, Blocks, Wrench, GitFork } from "lucide-react";
import { NodeIcon } from "./icons";
import type { NodeType } from "./types";

const CATS: { id: string; label: string; hint: string; icon: any }[] = [
  { id: "AI", label: "AI", hint: "Agents, chat models, structured output", icon: Bot },
  { id: "Apps", label: "Action in an app", hint: "Slack, Telegram, Sheets, Notion, email…", icon: Blocks },
  { id: "Core", label: "Data transformation", hint: "HTTP, code, edit fields, split", icon: Wrench },
  { id: "Flow", label: "Flow", hint: "Branch, wait, respond", icon: GitFork },
  { id: "Triggers", label: "Add another trigger", hint: "Webhook, schedule, chat, manual", icon: Zap },
];

interface Props {
  nodes: NodeType[];
  mode: "trigger" | "step" | "tool";
  onPick: (t: NodeType) => void;
  onClose: () => void;
}

export function NodeCreator({ nodes, mode, onPick, onClose }: Props) {
  const [q, setQ] = useState("");
  const [cat, setCat] = useState<string | null>(mode === "trigger" ? "Triggers" : null);
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => { inputRef.current?.focus(); }, []);

  const pool = useMemo(() => {
    if (mode === "tool") return nodes.filter((n) => n.usableAsTool);
    if (mode === "trigger") return nodes.filter((n) => n.category === "Triggers");
    return nodes;
  }, [nodes, mode]);

  const list = useMemo(() => {
    const s = q.trim().toLowerCase();
    if (s) return pool.filter((n) => `${n.label} ${n.description} ${n.kind}`.toLowerCase().includes(s));
    if (cat) return pool.filter((n) => n.category === cat);
    if (mode === "tool") return pool;
    return [];
  }, [pool, q, cat, mode]);

  useEffect(() => { setActive(0); }, [q, cat]);

  const title = mode === "trigger" ? "What triggers this workflow?" : mode === "tool" ? "Add a tool for the agent" : cat ? CATS.find((c) => c.id === cat)?.label : "What happens next?";
  const showCats = !q.trim() && !cat && mode === "step";

  return (
    <aside
      className="creator"
      role="dialog"
      aria-label={title}
      onKeyDown={(e) => {
        if (e.key === "Escape") { e.stopPropagation(); if (cat && mode === "step") setCat(null); else onClose(); }
        if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(list.length - 1, a + 1)); }
        if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
        if (e.key === "Enter" && list[active]) onPick(list[active]);
      }}
    >
      <header className="creator-head">
        {cat && mode === "step" && (
          <button className="icon-btn" onClick={() => setCat(null)} aria-label="Back"><ChevronRight size={16} style={{ transform: "rotate(180deg)" }} /></button>
        )}
        <h2>{title}</h2>
        <button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button>
      </header>
      <label className="creator-search">
        <Search size={15} aria-hidden="true" />
        <input ref={inputRef} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search nodes…" aria-label="Search nodes" />
      </label>
      <div className="creator-list">
        {showCats &&
          CATS.map((c) => {
            const I = c.icon;
            return (
              <button key={c.id} className="creator-row" onClick={() => setCat(c.id)}>
                <span className="cat-ico"><I size={17} /></span>
                <span className="grow">
                  <span className="creator-label">{c.label}</span>
                  <span className="creator-desc">{c.hint}</span>
                </span>
                <ChevronRight size={15} className="muted" />
              </button>
            );
          })}
        {list.map((n, i) => (
          <button
            key={n.kind}
            className={`creator-row ${i === active ? "active" : ""}`}
            onMouseEnter={() => setActive(i)}
            onClick={() => onPick(n)}
          >
            <NodeIcon name={n.icon} color={n.color} size={32} />
            <span className="grow">
              <span className="creator-label">{n.label}</span>
              <span className="creator-desc">{n.description}</span>
            </span>
          </button>
        ))}
        {!showCats && list.length === 0 && <p className="muted pad small">No nodes match “{q}”.</p>}
      </div>
    </aside>
  );
}
