import { useEffect, useState } from "react";
import { X, Check, AlertTriangle, Loader2, ExternalLink, Lock, Server } from "lucide-react";
import { siAnthropic, siOllama } from "simple-icons";
import { api } from "./api";
import type { AiStatus } from "./types";

type Provider = "openai" | "anthropic" | "ollama" | "openai_compatible";

const PROVIDERS: { id: Provider; name: string; note: string; keyUrl?: string; placeholder: string; models: string[] }[] = [
  { id: "openai", name: "OpenAI", note: "Paid per use. Create a key in your OpenAI account.", keyUrl: "https://platform.openai.com/api-keys", placeholder: "sk-…", models: ["gpt-4o-mini", "gpt-4o"] },
  { id: "anthropic", name: "Anthropic (Claude)", note: "Paid per use. Create a key in the Claude Console.", keyUrl: "https://console.anthropic.com/settings/keys", placeholder: "sk-ant-…", models: ["claude-haiku-5-5", "claude-sonnet-5-5"] },
  { id: "ollama", name: "Ollama", note: "Free. Runs open models on the same computer as Ferroflow. No key needed.", placeholder: "", models: ["llama3.2", "qwen2.5", "mistral"] },
  { id: "openai_compatible", name: "Other (OpenAI-compatible)", note: "Groq, OpenRouter, Together, LM Studio, vLLM… anything with an OpenAI-style API.", placeholder: "API key (if the server needs one)", models: [] },
];

function Mark({ id }: { id: Provider }) {
  if (id === "anthropic" || id === "ollama") {
    const b = id === "anthropic" ? siAnthropic : siOllama;
    return <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" className="brand-logo ink"><path d={b.path} /></svg>;
  }
  if (id === "openai") {
    // Simple neutral glyph: the OpenAI mark is not in the open icon set we ship.
    return <span className="prov-letter" aria-hidden="true">AI</span>;
  }
  return <Server size={17} aria-hidden="true" />;
}

export function AISetup({ status, onSaved, onClose }: { status: AiStatus | null; onSaved: (s: AiStatus) => void; onClose: () => void }) {
  const saved = status?.source === "settings";
  const [provider, setProvider] = useState<Provider>((saved ? status?.provider : "openai") as Provider);
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState(saved ? status?.baseUrl ?? "" : "");
  const [model, setModel] = useState(saved ? status?.model ?? "" : "");
  const [models, setModels] = useState<string[]>([]);
  const [test, setTest] = useState<{ ok: boolean; message: string } | null>(null);
  const [busy, setBusy] = useState<"test" | "save" | null>(null);
  const p = PROVIDERS.find((x) => x.id === provider)!;
  const keepsKey = saved && status?.provider === provider && status?.hasKey;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const pick = (id: Provider) => {
    setProvider(id);
    setTest(null);
    setModels([]);
    setApiKey("");
    if (!(saved && status?.provider === id)) { setModel(""); setBaseUrl(""); }
  };

  const body = () => ({ provider, apiKey: apiKey.trim(), baseUrl: baseUrl.trim(), model: model.trim() });

  const runTest = async () => {
    setBusy("test"); setTest(null);
    try {
      const r = await api.aiTest(body());
      setTest(r);
      if (r.ok && r.models?.length) {
        setModels(r.models);
        if (!model && provider === "ollama") setModel(r.models[0]);
      }
    } catch (e: any) { setTest({ ok: false, message: e.message }); }
    finally { setBusy(null); }
  };

  const save = async () => {
    setBusy("save");
    try { onSaved(await api.aiSave(body())); onClose(); }
    catch (e: any) { setTest({ ok: false, message: e.message }); }
    finally { setBusy(null); }
  };

  const needsKey = provider === "openai" || provider === "anthropic";
  const canSave = (!needsKey || apiKey.trim() || keepsKey) && (provider !== "openai_compatible" || baseUrl.trim());
  const suggestions = models.length ? models : p.models;

  return (
    <div className="modal-backdrop" onMouseDown={onClose} role="presentation">
      <div className="modal wide" role="dialog" aria-label="AI settings" onMouseDown={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <h2>Connect an AI model</h2>
          <span className="grow" />
          <button className="icon-btn" onClick={onClose} aria-label="Close"><X size={16} /></button>
        </header>
        <div className="modal-body form">
          <p className="muted lead">AI Agent and Basic LLM steps use this model unless a step picks its own. You can change it any time.</p>

          <div className="prov-grid" role="radiogroup" aria-label="Provider">
            {PROVIDERS.map((x) => (
              <button key={x.id} role="radio" aria-checked={provider === x.id} className={`prov ${provider === x.id ? "on" : ""}`} onClick={() => pick(x.id)}>
                <span className="prov-ico"><Mark id={x.id} /></span>
                <span className="grow">
                  <span className="prov-name">{x.name}{x.id === "ollama" && <span className="free">Free</span>}</span>
                  <span className="prov-note">{x.note}</span>
                </span>
              </button>
            ))}
          </div>

          {provider === "ollama" && (
            <ol className="steps">
              <li>Install Ollama from <a href="https://ollama.com/download" target="_blank" rel="noreferrer">ollama.com/download <ExternalLink size={11} /></a> on the machine that runs Ferroflow.</li>
              <li>Download a model in a terminal: <code>ollama pull llama3.2</code></li>
              <li>Click <b>Test connection</b> below.</li>
            </ol>
          )}

          {provider !== "ollama" && (
            <div className="field">
              <label className="field-label" htmlFor="ai-key">API key {!needsKey && <span className="muted small">(optional)</span>}</label>
              <input id="ai-key" className="input" type="password" autoComplete="off" value={apiKey} onChange={(e) => setApiKey(e.target.value)}
                placeholder={keepsKey ? `Saved key ${status?.keyHint ?? ""} — leave empty to keep it` : p.placeholder} />
              {p.keyUrl && <a className="help link-inline" href={p.keyUrl} target="_blank" rel="noreferrer">Where do I get a key? <ExternalLink size={11} /></a>}
            </div>
          )}

          {(provider === "ollama" || provider === "openai_compatible") && (
            <div className="field">
              <label className="field-label" htmlFor="ai-base">Server address</label>
              <input id="ai-base" className="input" value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)}
                placeholder={provider === "ollama" ? "http://localhost:11434/v1" : "https://api.groq.com/openai/v1"} />
              {provider === "ollama" && <div className="help">Leave empty if Ollama runs on the same machine.</div>}
            </div>
          )}

          <div className="field">
            <label className="field-label" htmlFor="ai-model">Default model</label>
            <input id="ai-model" className="input" list="ai-models" value={model} onChange={(e) => setModel(e.target.value)}
              placeholder={p.models[0] ? `${p.models[0]} (default)` : "model name"} />
            <datalist id="ai-models">{suggestions.map((m) => <option key={m} value={m} />)}</datalist>
            {models.length > 0 && <div className="help">{models.length} models found on this account — pick one from the list.</div>}
          </div>

          {test && (
            <div className={test.ok ? "ok-box" : "err-box"} role="status">
              {test.ok ? <Check size={15} /> : <AlertTriangle size={15} />}<span>{test.message}</span>
            </div>
          )}

          <p className="note muted small"><Lock size={12} /> The key is stored encrypted on your server and is never shown again in the browser.</p>

          <div className="row gap8">
            {saved && (
              <button className="btn ghost" onClick={async () => { if (confirm("Disconnect the AI model? AI steps will stop until you connect one again.")) { onSaved(await api.aiClear()); onClose(); } }}>
                Disconnect
              </button>
            )}
            <span className="grow" />
            <button className="btn" disabled={busy !== null} onClick={runTest}>
              {busy === "test" && <Loader2 size={14} className="spin" />} Test connection
            </button>
            <button className="btn primary" disabled={busy !== null || !canSave} onClick={save}>
              {busy === "save" && <Loader2 size={14} className="spin" />} Save
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

/** Sidebar status line: tells the user at a glance whether AI steps can run. */
export function AiChip({ status, collapsed, onClick }: { status: AiStatus | null; collapsed?: boolean; onClick: () => void }) {
  const ok = !!status?.configured;
  const label = !status ? "Checking AI…" : ok ? `AI · ${status.model}` : "No AI model";
  return (
    <button className={`ai-chip ${ok ? "ok" : "warn"} ${collapsed ? "icon" : ""}`} onClick={onClick} title={ok ? `Using ${status?.provider} (${status?.source === "env" ? "server env" : "AI settings"})` : "AI steps need a model. Click to connect one."}
      aria-label={`AI settings: ${ok ? `connected (${status?.model})` : "not connected"}`}>
      <span className="ai-dot" />
      {!collapsed && <span className="grow ellipsis">{label}</span>}
      {!collapsed && !ok && status && <span className="ai-cta">Set up</span>}
    </button>
  );
}
