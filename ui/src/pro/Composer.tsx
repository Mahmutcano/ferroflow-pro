import { useEffect, useRef, useState } from "react";
import { ArrowUp, Loader2, Sparkles } from "lucide-react";

const EXAMPLES = [
  "When a form is submitted, score the lead with AI and post hot leads to Slack",
  "Every weekday at 9:00, read the RSS feed and email me a short AI summary",
  "A support chatbot that can look up orders with an HTTP request",
  "When a GitHub issue webhook arrives, add a row to Google Sheets",
];

interface Props {
  mode: "create" | "edit";
  busy: boolean;
  aiReady: boolean;
  onSubmit: (prompt: string) => void;
  onSetupAi: () => void;
  onManual?: () => void;
}

/** Describe the automation in plain words; the AI proposes the steps. */
export function Composer({ mode, busy, aiReady, onSubmit, onSetupAi, onManual }: Props) {
  const [text, setText] = useState("");
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0px";
    el.style.height = Math.min(160, el.scrollHeight) + "px";
  }, [text]);

  const send = () => {
    const t = text.trim();
    if (!t || busy) return;
    if (!aiReady) { onSetupAi(); return; }
    onSubmit(t);
    setText("");
  };

  const box = (
    <form className={`composer ${mode}`} onSubmit={(e) => { e.preventDefault(); send(); }} onMouseDown={(e) => e.stopPropagation()}>
      <Sparkles size={16} className="composer-ico" aria-hidden="true" />
      <textarea
        ref={ref}
        rows={1}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); } }}
        placeholder={mode === "create" ? "Describe your automation…" : "Ask AI to change this workflow…"}
        aria-label={mode === "create" ? "Describe your automation" : "Ask AI to change this workflow"}
        disabled={busy}
      />
      <button className="composer-send" disabled={busy || !text.trim()} aria-label="Build with AI" title="Build with AI (Enter)">
        {busy ? <Loader2 size={16} className="spin" /> : <ArrowUp size={16} />}
      </button>
    </form>
  );

  if (mode === "edit") return box;
  return (
    <div className="composer-hero" onMouseDown={(e) => e.stopPropagation()}>
      <h1>What should happen automatically?</h1>
      <p className="muted">Describe it in your own words, in any language. AI builds the steps; you review them before anything is kept.</p>
      {box}
      <p className="small muted hero-alt">
        {!aiReady && <><button className="text-btn" onClick={onSetupAi}>Connect an AI model</button> to build with prompts · </>}
        or <button className="text-btn" onClick={onManual}>add the first step by hand</button>
      </p>
      <div className="examples">
        {EXAMPLES.map((x) => (
          <button key={x} className="example" onClick={() => { setText(x); ref.current?.focus(); }} disabled={busy}>{x}</button>
        ))}
      </div>
    </div>
  );
}
