import { useCallback, useEffect, useState } from "react";
import { Loader2, Lock, ShieldCheck, Cpu, Server, Eye, EyeOff } from "lucide-react";
import { api } from "./api";
import App from "./App";
import type { AuthStatus, User } from "./types";

export function FerroMark({ size = 26, inverted = false }: { size?: number; inverted?: boolean }) {
  const tile = inverted ? "#faf9f5" : undefined;
  const ink = inverted ? "#141413" : undefined;
  return (
    <svg className={inverted ? "" : "logo-mark"} width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7.5" className={inverted ? "" : "logo-tile"} fill={tile} />
      <g fill="none" strokeWidth="2.2" strokeLinecap="round" className={inverted ? "" : "logo-ink"} stroke={ink}>
        <path d="M10.5 22.5V9.5" /><path d="M10.5 9.5H20" /><path d="M10.5 16C13.5 16 14 16 17 16" />
      </g>
      <circle cx="10.5" cy="23" r="2.6" fill="#D97757" />
      <circle cx="21.4" cy="9.5" r="2.4" className={inverted ? "" : "logo-dot"} fill={ink} />
      <circle cx="18.4" cy="16" r="2.4" className={inverted ? "" : "logo-dot"} fill={ink} />
    </svg>
  );
}

/** A quiet drawing of a workflow for the sign-in page. */
function FlowArt() {
  const n = (x: number, y: number, r = 10) => <rect x={x} y={y} width="54" height="54" rx={r} className="art-node" />;
  return (
    <svg className="auth-art" viewBox="0 0 420 220" aria-hidden="true">
      <path d="M74 110 C 110 110, 110 110, 146 110" className="art-edge" />
      <path d="M200 110 C 240 110, 240 50, 280 50" className="art-edge" />
      <path d="M200 110 C 240 110, 240 170, 280 170" className="art-edge" />
      <path d="M173 137 C 173 170, 173 170, 173 190" className="art-edge dashed" />
      <path d="M334 50 C 352 50, 352 50, 370 50" className="art-edge" />
      {n(20, 83, 27)}{n(146, 83)}{n(280, 23)}{n(280, 143)}
      <circle cx="173" cy="198" r="12" className="art-node" />
      <rect x="370" y="36" width="28" height="28" rx="8" className="art-plus" />
      <circle cx="47" cy="110" r="5" fill="#D97757" />
    </svg>
  );
}

function Shell({ children }: { children: React.ReactNode }) {
  return (
    <div className="auth">
      <main className="auth-form-side">
        <div className="auth-brand"><FerroMark size={30} /><span>Ferroflow</span></div>
        <div className="auth-card">{children}</div>
        <p className="auth-foot">Self-hosted · your data stays on this server</p>
      </main>
      <aside className="auth-story" aria-hidden="true">
        <div className="auth-story-inner">
          <FerroMark size={44} inverted />
          <h2>Automations that stay on your servers.</h2>
          <FlowArt />
          <ul>
            <li><Cpu size={16} /> Local AI models — nothing leaves your network</li>
            <li><Lock size={16} /> Credentials encrypted with AES-256</li>
            <li><Server size={16} /> One binary, runs anywhere you do</li>
            <li><ShieldCheck size={16} /> Roles, sessions and an audit trail</li>
          </ul>
        </div>
      </aside>
    </div>
  );
}

function PasswordInput({ id, value, onChange, autoComplete, placeholder }: { id: string; value: string; onChange: (v: string) => void; autoComplete: string; placeholder?: string }) {
  const [show, setShow] = useState(false);
  return (
    <div className="pw-wrap">
      <input id={id} className="input" type={show ? "text" : "password"} value={value} autoComplete={autoComplete} placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)} required />
      <button type="button" className="pw-eye" onClick={() => setShow(!show)} aria-label={show ? "Hide password" : "Show password"}>
        {show ? <EyeOff size={15} /> : <Eye size={15} />}
      </button>
    </div>
  );
}

function SetupPage({ onDone }: { onDone: (u: User) => void }) {
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    if (pw !== pw2) { setErr("The passwords do not match."); return; }
    setBusy(true);
    try { onDone((await api.setup({ name, email, password: pw })).user); }
    catch (e: any) { setErr(e.message); }
    finally { setBusy(false); }
  };
  return (
    <Shell>
      <h1>Set up Ferroflow</h1>
      <p className="auth-sub">Create the owner account. You can invite your team afterwards.</p>
      <form onSubmit={submit} className="form">
        <div className="field"><label className="field-label" htmlFor="s-name">Your name</label>
          <input id="s-name" className="input" value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" /></div>
        <div className="field"><label className="field-label" htmlFor="s-email">Work email</label>
          <input id="s-email" className="input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="email" required /></div>
        <div className="field"><label className="field-label" htmlFor="s-pw">Password</label>
          <PasswordInput id="s-pw" value={pw} onChange={setPw} autoComplete="new-password" placeholder="At least 10 characters" /></div>
        <div className="field"><label className="field-label" htmlFor="s-pw2">Repeat password</label>
          <PasswordInput id="s-pw2" value={pw2} onChange={setPw2} autoComplete="new-password" /></div>
        {err && <div className="err-box" role="alert">{err}</div>}
        <button className="btn primary block lg" disabled={busy}>{busy && <Loader2 size={15} className="spin" />} Create owner account</button>
      </form>
    </Shell>
  );
}

function LoginPage({ onDone }: { onDone: (u: User) => void }) {
  const [email, setEmail] = useState("");
  const [pw, setPw] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    setBusy(true);
    try { onDone((await api.login({ email, password: pw })).user); }
    catch (e: any) { setErr(e.message); }
    finally { setBusy(false); }
  };
  return (
    <Shell>
      <h1>Welcome back</h1>
      <p className="auth-sub">Sign in to your Ferroflow workspace.</p>
      <form onSubmit={submit} className="form">
        <div className="field"><label className="field-label" htmlFor="l-email">Email</label>
          <input id="l-email" className="input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="username" autoFocus required /></div>
        <div className="field"><label className="field-label" htmlFor="l-pw">Password</label>
          <PasswordInput id="l-pw" value={pw} onChange={setPw} autoComplete="current-password" /></div>
        {err && <div className="err-box" role="alert">{err}</div>}
        <button className="btn primary block lg" disabled={busy}>{busy && <Loader2 size={15} className="spin" />} Sign in</button>
      </form>
      <p className="auth-hint">Forgot your password? Ask a workspace owner or admin to reset it.</p>
    </Shell>
  );
}

/** Decides between first-run setup, sign-in and the editor. */
export default function Root() {
  const [st, setSt] = useState<AuthStatus | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const load = useCallback(() => {
    api.authStatus().then(setSt).catch((e) => setErr(e.message));
  }, []);
  useEffect(load, [load]);
  useEffect(() => {
    const onOut = () => setSt((s) => (s ? { ...s, user: null } : s));
    window.addEventListener("ferro:signed-out", onOut);
    return () => window.removeEventListener("ferro:signed-out", onOut);
  }, []);

  if (err) return <div className="auth-loading"><div className="err-box">Cannot reach the Ferroflow server: {err}</div></div>;
  if (!st) return <div className="auth-loading"><Loader2 size={20} className="spin" /></div>;
  const signedIn = (user: User) => setSt({ ...st, setupRequired: false, user });
  if (st.setupRequired) return <SetupPage onDone={signedIn} />;
  if (!st.user) return <LoginPage onDone={signedIn} />;
  return <App user={st.user} edition={st.edition} onSignedOut={() => setSt({ ...st, user: null })} />;
}
