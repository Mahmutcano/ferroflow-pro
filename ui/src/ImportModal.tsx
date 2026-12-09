import { useEffect, useState } from "react";
import { X, Upload, Loader2 } from "lucide-react";

export function ImportModal({ onImport, onClose }: { onImport: (json: unknown) => Promise<void>; onClose: () => void }) {
  const [text, setText] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const go = async (raw: string) => {
    setErr(null);
    let json: unknown;
    try { json = JSON.parse(raw); } catch { setErr("That is not valid JSON. In n8n, select the steps (Ctrl+A), copy (Ctrl+C) and paste here."); return; }
    setBusy(true);
    try { await onImport(json); onClose(); } catch (e: any) { setErr(e.message); } finally { setBusy(false); }
  };

  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <div className="modal" role="dialog" aria-label="Import from n8n" onMouseDown={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <h2>Import from n8n</h2>
          <span className="grow" />
          <button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button>
        </header>
        <div className="modal-body form">
          <p className="muted lead">In n8n, open the workflow, press <kbd>Ctrl</kbd>+<kbd>A</kbd> then <kbd>Ctrl</kbd>+<kbd>C</kbd>, and paste it here — or upload the downloaded <code>.json</code> file. You can also paste straight onto the canvas.</p>
          <textarea className="input mono" rows={9} value={text} onChange={(e) => setText(e.target.value)} placeholder='{ "nodes": [...], "connections": {...} }' aria-label="n8n workflow JSON" />
          {err && <div className="err-box" style={{ marginTop: 10 }}>{err}</div>}
          <div className="row gap8" style={{ marginTop: 14 }}>
            <label className="btn">
              <Upload size={14} /> Upload file
              <input type="file" accept=".json,application/json" hidden onChange={async (e) => { const f = e.target.files?.[0]; if (f) go(await f.text()); }} />
            </label>
            <span className="grow" />
            <button className="btn ghost" onClick={onClose}>Cancel</button>
            <button className="btn primary" disabled={busy || !text.trim()} onClick={() => go(text)}>{busy && <Loader2 size={14} className="spin" />} Import</button>
          </div>
        </div>
      </div>
    </div>
  );
}
