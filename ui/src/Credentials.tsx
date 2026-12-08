import { useEffect, useState } from "react";
import { KeyRound, Plus, Trash2, X, Lock, ArrowLeft } from "lucide-react";
import { api } from "./api";
import type { Credential, CredentialType } from "./types";

interface Props {
  types: CredentialType[];
  credentials: Credential[];
  /** Open straight into "create" for this type (from a node's credential select). */
  createType?: string | null;
  onChanged: (created?: Credential) => void;
  onClose: () => void;
}

export function CredentialsModal({ types, credentials, createType, onChanged, onClose }: Props) {
  const [editing, setEditing] = useState<{ id?: string; type: string; name: string; data: Record<string, string> } | null>(
    createType ? { type: createType, name: `${types.find((t) => t.type === createType)?.label ?? createType} account`, data: {} } : null,
  );
  const [pickType, setPickType] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
  const tdef = editing ? types.find((t) => t.type === editing.type) : undefined;

  const save = async () => {
    if (!editing) return;
    setBusy(true); setErr(null);
    try {
      const body = { name: editing.name, type: editing.type, data: editing.data };
      const out = editing.id ? await api.updateCredential(editing.id, body) : await api.createCredential(body);
      onChanged(editing.id ? undefined : out);
      if (createType) onClose(); else setEditing(null);
    } catch (e: any) { setErr(e.message); } finally { setBusy(false); }
  };

  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <div className="modal" role="dialog" aria-label="Credentials" onMouseDown={(e) => e.stopPropagation()}>
        <header className="modal-head">
          {editing && !createType && <button className="icon-btn" onClick={() => setEditing(null)} aria-label="Back"><ArrowLeft size={16} /></button>}
          <h2>{editing ? (editing.id ? "Edit credential" : `New ${tdef?.label ?? ""} credential`) : pickType ? "Choose an app" : "Credentials"}</h2>
          <span className="grow" />
          <button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button>
        </header>

        {editing ? (
          <div className="modal-body form">
            {tdef?.help && <p className="note">{tdef.help}</p>}
            <div className="field">
              <label className="field-label" htmlFor="cred-name">Name</label>
              <input id="cred-name" className="input" value={editing.name} onChange={(e) => setEditing({ ...editing, name: e.target.value })} />
            </div>
            {tdef?.fields.map((f) => (
              <div className="field" key={f.key}>
                <label className="field-label" htmlFor={`c-${f.key}`}>{f.label}</label>
                {f.type === "textarea" ? (
                  <textarea id={`c-${f.key}`} className="input mono" rows={6} value={editing.data[f.key] ?? ""}
                    placeholder={editing.id ? "•••• unchanged — paste to replace" : f.placeholder}
                    onChange={(e) => setEditing({ ...editing, data: { ...editing.data, [f.key]: e.target.value } })} />
                ) : (
                  <input id={`c-${f.key}`} className="input" type={f.type === "password" ? "password" : "text"} autoComplete="off"
                    value={editing.data[f.key] ?? ""} placeholder={editing.id ? "•••• unchanged" : f.placeholder}
                    onChange={(e) => setEditing({ ...editing, data: { ...editing.data, [f.key]: e.target.value } })} />
                )}
              </div>
            ))}
            <p className="note muted small"><Lock size={12} /> Stored encrypted (AES-256-GCM) on your server. Secrets are never sent back to the browser.</p>
            {err && <div className="err-box">{err}</div>}
            <div className="row end gap8">
              <button className="btn ghost" onClick={() => (createType ? onClose() : setEditing(null))}>Cancel</button>
              <button className="btn primary" disabled={busy || !editing.name.trim()} onClick={save}>Save</button>
            </div>
          </div>
        ) : pickType ? (
          <div className="modal-body grid2">
            {types.map((t) => (
              <button key={t.type} className="type-card" onClick={() => { setPickType(false); setEditing({ type: t.type, name: `${t.label} account`, data: {} }); }}>
                <KeyRound size={16} /> {t.label}
              </button>
            ))}
          </div>
        ) : (
          <div className="modal-body">
            {credentials.length === 0 && <p className="muted">No credentials yet. Add one to connect Slack, Gmail, Sheets and more.</p>}
            <ul className="cred-list">
              {credentials.map((c) => (
                <li key={c.id}>
                  <KeyRound size={15} className="muted" />
                  <button className="link grow" onClick={() => setEditing({ id: c.id, type: c.type, name: c.name, data: {} })}>{c.name}</button>
                  <span className="muted small">{types.find((t) => t.type === c.type)?.label ?? c.type}</span>
                  <button className="icon-btn" aria-label={`Delete ${c.name}`} onClick={async () => {
                    if (!confirm(`Delete credential “${c.name}”? Steps that use it will stop working.`)) return;
                    await api.removeCredential(c.id); onChanged();
                  }}><Trash2 size={14} /></button>
                </li>
              ))}
            </ul>
            <button className="btn primary" onClick={() => setPickType(true)}><Plus size={14} /> Add credential</button>
          </div>
        )}
      </div>
    </div>
  );
}
