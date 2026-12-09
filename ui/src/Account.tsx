import { useEffect, useRef, useState } from "react";
import { X, LogOut, KeyRound, Users, ScrollText, Loader2, Plus, ChevronUp } from "lucide-react";
import { api } from "./api";
import { isAdmin, type AuditEntry, type Role, type User } from "./types";

const ROLE_HELP: Record<Role, string> = {
  owner: "Everything, including managing owners",
  admin: "Everything except changing owners",
  editor: "Build, run and activate workflows",
  viewer: "Read-only",
};

function useEscape(onClose: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
}

const initials = (u: User) => (u.name || u.email).split(/[\s@.]+/).filter(Boolean).slice(0, 2).map((x) => x[0]!.toUpperCase()).join("");

export function AccountMenu({ user, collapsed, pro, onPassword, onUsers, onAudit, onSignOut }: {
  user: User; collapsed?: boolean; pro: boolean;
  onPassword: () => void; onUsers: () => void; onAudit: () => void; onSignOut: () => void;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const item = (icon: React.ReactNode, label: string, fn: () => void) => (
    <button role="menuitem" className="menu-item" onClick={() => { setOpen(false); fn(); }}>{icon}{label}</button>
  );
  return (
    <div className="account" ref={ref}>
      {open && (
        <div className="menu" role="menu" aria-label="Account">
          <div className="menu-head"><b>{user.name}</b><span className="muted small">{user.email}</span></div>
          {item(<KeyRound size={14} />, "Change password", onPassword)}
          {isAdmin(user) && item(<Users size={14} />, "Users & roles", onUsers)}
          {isAdmin(user) && pro && item(<ScrollText size={14} />, "Audit log", onAudit)}
          <div className="menu-sep" />
          {item(<LogOut size={14} />, "Sign out", onSignOut)}
        </div>
      )}
      <button className={`account-btn ${collapsed ? "icon" : ""}`} onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} aria-label={`Account: ${user.name}`}>
        <span className="avatar">{initials(user)}</span>
        {!collapsed && <span className="grow account-text"><span className="ellipsis">{user.name}</span><span className="muted small">{user.role}</span></span>}
        {!collapsed && <ChevronUp size={14} className="muted" />}
      </button>
    </div>
  );
}

export function PasswordModal({ onClose, notify }: { onClose: () => void; notify: (kind: "ok" | "err", t: string) => void }) {
  useEscape(onClose);
  const [cur, setCur] = useState("");
  const [pw, setPw] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const save = async (e: React.FormEvent) => {
    e.preventDefault(); setBusy(true); setErr(null);
    try { await api.changePassword({ currentPassword: cur, newPassword: pw }); notify("ok", "Password changed. Other devices were signed out."); onClose(); }
    catch (e: any) { setErr(e.message); } finally { setBusy(false); }
  };
  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <form className="modal" role="dialog" aria-label="Change password" onMouseDown={(e) => e.stopPropagation()} onSubmit={save}>
        <header className="modal-head"><h2>Change password</h2><span className="grow" /><button type="button" className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button></header>
        <div className="modal-body form">
          <div className="field"><label className="field-label" htmlFor="pw-cur">Current password</label>
            <input id="pw-cur" className="input" type="password" autoComplete="current-password" value={cur} onChange={(e) => setCur(e.target.value)} required /></div>
          <div className="field"><label className="field-label" htmlFor="pw-new">New password</label>
            <input id="pw-new" className="input" type="password" autoComplete="new-password" placeholder="At least 10 characters" value={pw} onChange={(e) => setPw(e.target.value)} required /></div>
          {err && <div className="err-box">{err}</div>}
          <div className="row end gap8" style={{ marginTop: 12 }}>
            <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
            <button className="btn primary" disabled={busy}>{busy && <Loader2 size={14} className="spin" />} Change password</button>
          </div>
        </div>
      </form>
    </div>
  );
}

export function UsersModal({ me, onClose, notify }: { me: User; onClose: () => void; notify: (kind: "ok" | "err", t: string) => void }) {
  useEscape(onClose);
  const [users, setUsers] = useState<User[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [form, setForm] = useState({ name: "", email: "", role: "editor" as Role, password: "" });
  const [err, setErr] = useState<string | null>(null);
  const load = () => api.users().then(setUsers).catch((e) => setErr(e.message));
  useEffect(() => { load(); }, []);
  const roles: Role[] = me.role === "owner" ? ["owner", "admin", "editor", "viewer"] : ["admin", "editor", "viewer"];

  const act = async (fn: () => Promise<unknown>, ok?: string) => {
    setErr(null);
    try { await fn(); if (ok) notify("ok", ok); load(); } catch (e: any) { setErr(e.message); }
  };
  const tempPassword = () => {
    const a = new Uint8Array(12); crypto.getRandomValues(a);
    return Array.from(a, (b) => "abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789"[b % 56]).join("");
  };

  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <div className="modal wide" role="dialog" aria-label="Users and roles" onMouseDown={(e) => e.stopPropagation()}>
        <header className="modal-head"><h2>Users & roles</h2><span className="grow" /><button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button></header>
        <div className="modal-body">
          {err && <div className="err-box" style={{ marginBottom: 12 }}>{err}</div>}
          {!users ? <Loader2 size={18} className="spin" /> : (
            <table className="users-table">
              <thead><tr><th>Name</th><th>Role</th><th>Last sign-in</th><th /></tr></thead>
              <tbody>
                {users.map((u) => {
                  const locked = (u.role === "owner" && me.role !== "owner") || u.id === me.id;
                  return (
                    <tr key={u.id} className={u.disabled ? "disabled" : ""}>
                      <td><b>{u.name}</b>{u.id === me.id && <span className="muted small"> (you)</span>}<br /><span className="muted small">{u.email}</span></td>
                      <td>
                        <select className="input sm" value={u.role} disabled={locked} aria-label={`Role of ${u.name}`}
                          onChange={(e) => act(() => api.updateUser(u.id, { name: u.name, role: e.target.value, disabled: u.disabled }), "Role updated")}>
                          {(locked ? [u.role] : roles).map((r) => <option key={r} value={r}>{r}</option>)}
                        </select>
                      </td>
                      <td className="muted small">{u.disabled ? "Deactivated" : u.lastLoginAt ? new Date(u.lastLoginAt).toLocaleString() : "Never"}</td>
                      <td className="row gap6 end">
                        {!locked && <button className="btn sm" onClick={() => {
                          const p = tempPassword();
                          act(() => api.resetPassword(u.id, p)).then(() => prompt(`New temporary password for ${u.email} — share it privately:`, p));
                        }}>Reset password</button>}
                        {!locked && <button className="btn sm" onClick={() => act(() => api.updateUser(u.id, { name: u.name, role: u.role, disabled: !u.disabled }), u.disabled ? "User reactivated" : "User deactivated")}>
                          {u.disabled ? "Reactivate" : "Deactivate"}</button>}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}

          {adding ? (
            <form className="add-user form" onSubmit={async (e) => {
              e.preventDefault();
              await act(() => api.createUser(form), `${form.email} added. Share the password privately.`);
              setAdding(false); setForm({ name: "", email: "", role: "editor", password: "" });
            }}>
              <div className="grid2">
                <div className="field"><label className="field-label" htmlFor="u-name">Name</label><input id="u-name" className="input" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></div>
                <div className="field"><label className="field-label" htmlFor="u-email">Email</label><input id="u-email" className="input" type="email" required value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} /></div>
                <div className="field"><label className="field-label" htmlFor="u-role">Role</label>
                  <select id="u-role" className="input" value={form.role} onChange={(e) => setForm({ ...form, role: e.target.value as Role })}>
                    {roles.map((r) => <option key={r} value={r}>{r} — {ROLE_HELP[r]}</option>)}
                  </select></div>
                <div className="field"><label className="field-label" htmlFor="u-pw">Temporary password</label>
                  <div className="row gap6"><input id="u-pw" className="input mono" required value={form.password} onChange={(e) => setForm({ ...form, password: e.target.value })} />
                    <button type="button" className="btn sm" onClick={() => setForm({ ...form, password: tempPassword() })}>Generate</button></div></div>
              </div>
              <div className="row end gap8"><button type="button" className="btn ghost" onClick={() => setAdding(false)}>Cancel</button><button className="btn primary">Add user</button></div>
            </form>
          ) : (
            <button className="btn primary" style={{ marginTop: 14 }} onClick={() => setAdding(true)}><Plus size={14} /> Add user</button>
          )}
          <p className="muted small" style={{ marginTop: 14 }}>Roles — owner: everything · admin: everything except owners · editor: build and run workflows · viewer: read-only.</p>
        </div>
      </div>
    </div>
  );
}

const ACTION_LABEL: Record<string, string> = {
  "auth.setup": "Created the workspace", "auth.login": "Signed in", "auth.login_failed": "Failed sign-in", "auth.logout": "Signed out",
  "auth.password_change": "Changed own password", "workflow.create": "Created a workflow", "workflow.update": "Changed a workflow",
  "workflow.delete": "Deleted a workflow", "workflow.run": "Ran a workflow", "workflow.test": "Tested a workflow", "workflow.import": "Imported from n8n",
  "credential.create": "Added a credential", "credential.update": "Changed a credential", "credential.delete": "Deleted a credential",
  "ai.settings.update": "Changed AI settings", "ai.settings.remove": "Disconnected AI", "ai.build": "Built with AI",
  "user.create": "Added a user", "user.update": "Changed a user", "user.delete": "Deleted a user", "user.password_reset": "Reset a password",
  "marketplace.install": "Installed from marketplace",
};

export function AuditModal({ onClose }: { onClose: () => void }) {
  useEscape(onClose);
  const [rows, setRows] = useState<AuditEntry[]>([]);
  const [more, setMore] = useState(true);
  const [err, setErr] = useState<string | null>(null);
  const load = (before?: number) => api.audit(before).then((r) => { setRows((x) => (before ? [...x, ...r] : r)); setMore(r.length === 100); }).catch((e) => setErr(e.message));
  useEffect(() => { load(); }, []);
  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <div className="modal xwide" role="dialog" aria-label="Audit log" onMouseDown={(e) => e.stopPropagation()}>
        <header className="modal-head"><h2>Audit log</h2><span className="grow" /><button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button></header>
        <div className="modal-body">
          <p className="muted lead">Every sign-in and every change to workflows, credentials, AI settings and users, with who did it and from where.</p>
          {err && <div className="err-box">{err}</div>}
          <table className="audit-table">
            <thead><tr><th>When</th><th>Who</th><th>What</th><th>Target</th><th>IP</th></tr></thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id} className={r.action === "auth.login_failed" ? "warn" : ""}>
                  <td className="nowrap">{new Date(r.at).toLocaleString()}</td>
                  <td>{r.user ?? <span className="muted">{r.detail ?? "—"}</span>}</td>
                  <td>{ACTION_LABEL[r.action] ?? r.action}</td>
                  <td className="mono small muted">{r.target ?? ""}</td>
                  <td className="mono small muted">{r.ip ?? ""}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {more && rows.length > 0 && <button className="btn sm" style={{ marginTop: 10 }} onClick={() => load(rows[rows.length - 1].id)}>Load older</button>}
        </div>
      </div>
    </div>
  );
}
