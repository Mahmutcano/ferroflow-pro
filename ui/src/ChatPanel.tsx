import { useEffect, useRef, useState } from "react";
import { Loader2, RotateCcw, Send, X, Wrench } from "lucide-react";
import { api } from "./api";
import type { Execution, Workflow } from "./types";

interface Msg { role: "user" | "bot" | "error"; text: string; steps?: { tool: string; input: any; output?: any }[] }

const newSession = () => Math.random().toString(36).slice(2, 12);

export function ChatPanel({ workflow, onExecution, onClose, aiReady, onSetupAi }: { workflow: Workflow; onExecution: (e: Execution) => void; onClose: () => void; aiReady: boolean; onSetupAi: () => void }) {
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [session, setSession] = useState(newSession);
  const endRef = useRef<HTMLDivElement>(null);
  useEffect(() => { endRef.current?.scrollIntoView({ behavior: "smooth" }); }, [msgs, busy]);

  const send = async () => {
    const m = text.trim();
    if (!m || busy) return;
    setText("");
    setMsgs((x) => [...x, { role: "user", text: m }]);
    setBusy(true);
    try {
      const { execution, reply } = await api.chat(workflow, m, session);
      onExecution(execution);
      const agent = execution.nodeRuns.find((r) => r.kind === "ai.agent" && r.status === "success");
      const steps = agent?.output?.[0]?.steps;
      if (execution.status === "error") {
        setMsgs((x) => [...x, { role: "error", text: execution.error || execution.nodeRuns.find((r) => r.error)?.error || "Workflow failed" }]);
      } else {
        const t = typeof reply === "string" ? reply : reply == null ? "(no reply — end the workflow with an AI Agent or Respond step)" : JSON.stringify(reply, null, 2);
        setMsgs((x) => [...x, { role: "bot", text: t, steps }]);
      }
    } catch (e: any) {
      setMsgs((x) => [...x, { role: "error", text: e.message }]);
    } finally { setBusy(false); }
  };

  return (
    <section className="chat-panel" aria-label="Chat">
      <header className="chat-head">
        <b>Chat</b>
        <span className="muted small">session {session}</span>
        <span className="grow" />
        <button className="icon-btn" title="New session (clears memory)" aria-label="New session" onClick={() => { setSession(newSession()); setMsgs([]); }}><RotateCcw size={14} /></button>
        <button className="icon-btn" aria-label="Close chat" onClick={onClose}><X size={15} /></button>
      </header>
      <div className="chat-log">
        {!aiReady && (
          <div className="ai-banner">
            <span className="grow">Connect an AI model to chat with your agent.</span>
            <button className="btn primary sm" onClick={onSetupAi}>Connect AI</button>
          </div>
        )}
        {msgs.length === 0 && aiReady && <p className="muted small pad">Send a message to test your agent. Each message runs the workflow from the Chat trigger.</p>}
        {msgs.map((m, i) => (
          <div key={i} className={`bubble ${m.role}`}>
            {m.steps && m.steps.length > 0 && (
              <div className="bubble-steps">
                {m.steps.map((s, j) => <span key={j} className="pill"><Wrench size={10} /> {s.tool}</span>)}
              </div>
            )}
            {m.text}
          </div>
        ))}
        {busy && <div className="bubble bot muted"><Loader2 size={13} className="spin" /> thinking…</div>}
        <div ref={endRef} />
      </div>
      <form className="chat-input" onSubmit={(e) => { e.preventDefault(); send(); }}>
        <input value={text} onChange={(e) => setText(e.target.value)} placeholder="Type a message…" aria-label="Message" autoFocus />
        <button className="btn primary sm" disabled={busy || !text.trim()} aria-label="Send"><Send size={14} /></button>
      </form>
    </section>
  );
}
