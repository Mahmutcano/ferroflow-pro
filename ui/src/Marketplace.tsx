import { useEffect, useMemo, useState } from "react";
import { Search, X, Loader2, Lock, Check, Download } from "lucide-react";
import { api } from "./api";
import { NodeGlyph } from "./icons";
import type { MarketItem, NodeType, Workflow } from "./types";

/** Logos of the distinct apps/steps an automation uses (triggers and plumbing left out). */
function AppIcons({ kinds, types, max = 5 }: { kinds: string[]; types: Record<string, NodeType>; max?: number }) {
  const shown = [...new Set(kinds)].filter((k) => !k.startsWith("trigger.") && !["logic.if", "flow.respond", "code.script", "data.set"].includes(k));
  return (
    <div className="m-icons">
      {shown.slice(0, max).map((k) => (
        <span key={k} className="m-icon" title={types[k]?.label ?? k}><NodeGlyph name={types[k]?.icon ?? "box"} color={types[k]?.color ?? "#888"} size={18} /></span>
      ))}
      {shown.length > max && <span className="m-more">+{shown.length - max}</span>}
    </div>
  );
}

export function Marketplace({ types, canInstall, onInstalled }: { types: Record<string, NodeType>; canInstall: boolean; onInstalled: (wf: Workflow) => void }) {
  const [items, setItems] = useState<MarketItem[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [q, setQ] = useState("");
  const [cat, setCat] = useState("All");
  const [open, setOpen] = useState<MarketItem | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => { api.marketplace().then((r) => setItems(r.items)).catch((e) => setErr(e.message)); }, []);
  const cats = useMemo(() => ["All", ...new Set((items ?? []).map((i) => i.category))], [items]);
  const shown = (items ?? []).filter((i) =>
    (cat === "All" || i.category === cat) &&
    `${i.name} ${i.summary} ${i.tags.join(" ")} ${i.category}`.toLowerCase().includes(q.trim().toLowerCase()));

  const install = async (it: MarketItem) => {
    setBusy(it.id); setErr(null);
    try { onInstalled(await api.installItem(it.id)); }
    catch (e: any) { setErr(e.message); }
    finally { setBusy(null); }
  };

  return (
    <div className="market">
      <header className="market-head">
        <div>
          <h1>Marketplace</h1>
          <p className="muted">Ready-made automations. Install one, connect your accounts, switch it on.</p>
        </div>
        <label className="market-search">
          <Search size={15} aria-hidden="true" />
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search automations" aria-label="Search automations" />
        </label>
      </header>
      <div className="chips" role="tablist" aria-label="Category">
        {cats.map((c) => <button key={c} role="tab" aria-selected={cat === c} className={`chip ${cat === c ? "on" : ""}`} onClick={() => setCat(c)}>{c}</button>)}
      </div>
      {err && <div className="err-box" style={{ margin: "0 0 14px" }}>{err}</div>}
      {!items ? <div className="pad"><Loader2 size={18} className="spin" /></div> : (
        <div className="m-grid">
          {shown.map((it) => (
            <article key={it.id} className="m-card" onClick={() => setOpen(it)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && setOpen(it)} aria-label={it.name}>
              <div className="m-card-top">
                <AppIcons kinds={it.kinds} types={types} />
                <span className={`price ${it.price}`}>{it.price === "pro" ? <><Lock size={11} /> Pro</> : "Free"}</span>
              </div>
              <h3>{it.name}</h3>
              <p>{it.summary}</p>
              <div className="m-card-foot"><span className="muted small">{it.category}</span><span className="muted small">{it.steps.length} steps</span></div>
            </article>
          ))}
          {shown.length === 0 && <p className="muted">No automations match “{q}”.</p>}
        </div>
      )}

      {open && (
        <div className="modal-backdrop" onMouseDown={() => setOpen(null)} role="presentation">
          <div className="modal wide" role="dialog" aria-label={open.name} onMouseDown={(e) => e.stopPropagation()}>
            <header className="modal-head">
              <h2>{open.name}</h2><span className="grow" />
              <button className="icon-btn" onClick={() => setOpen(null)} aria-label="Close"><X size={16} /></button>
            </header>
            <div className="modal-body">
              <div className="row gap8" style={{ marginBottom: 12 }}>
                <span className={`price ${open.price}`}>{open.price === "pro" ? <><Lock size={11} /> Pro</> : "Free"}</span>
                <span className="muted small">{open.category} · by {open.author}</span>
              </div>
              <p className="m-desc">{open.description}</p>
              <h4 className="m-h">Steps</h4>
              <ol className="m-steps">
                {open.steps.map((s, i) => (
                  <li key={i}><span className="m-icon sm"><NodeGlyph name={types[s.kind]?.icon ?? "box"} color={types[s.kind]?.color ?? "#888"} size={14} /></span>{s.name}<span className="muted small">{types[s.kind]?.label}</span></li>
                ))}
              </ol>
              {open.setup.length > 0 && (<>
                <h4 className="m-h">You will need</h4>
                <ul className="m-setup">{open.setup.map((s) => <li key={s}><Check size={13} /> {s}</li>)}</ul>
              </>)}
              <div className="row gap8 end" style={{ marginTop: 18 }}>
                {open.locked ? (
                  <span className="note small"><Lock size={13} /> Part of Ferroflow Pro.</span>
                ) : !canInstall ? (
                  <span className="muted small">Viewers cannot install automations.</span>
                ) : (
                  <button className="btn primary" disabled={busy === open.id} onClick={() => install(open)}>
                    {busy === open.id ? <Loader2 size={14} className="spin" /> : <Download size={14} />} Use this automation
                  </button>
                )}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
