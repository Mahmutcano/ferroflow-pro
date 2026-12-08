import {
  Clock, Code2, Globe, GitBranch, Pencil, Play, Reply, Sparkles, Split, Timer, Webhook, Box, Bot,
  MessageSquare, MousePointerClick, Mail,
} from "lucide-react";
import {
  siTelegram, siDiscord, siWhatsapp, siGooglesheets, siNotion, siAirtable, siGithub, siHubspot, siPostgresql, siRss,
} from "simple-icons";

const MAP: Record<string, any> = {
  play: Play, webhook: Webhook, clock: Clock, sparkles: Sparkles, globe: Globe, pencil: Pencil,
  split: Split, code: Code2, "git-branch": GitBranch, timer: Timer, reply: Reply, bot: Bot,
  "message-square": MessageSquare, "mouse-pointer": MousePointerClick, mail: Mail,
};

/** Real brand marks (Simple Icons, CC0). Near-black marks follow the text colour so they stay visible in dark mode. */
const BRANDS: Record<string, { path: string; hex: string; title: string }> = {
  telegram: siTelegram, discord: siDiscord, whatsapp: siWhatsapp, googlesheets: siGooglesheets, notion: siNotion,
  airtable: siAirtable, github: siGithub, hubspot: siHubspot, postgresql: siPostgresql, rss: siRss,
};

function SlackMark({ size }: { size: number }) {
  return (
    <svg className="brand-logo" width={size} height={size} viewBox="0 0 122.8 122.8" aria-hidden="true">
      <path fill="#e01e5a" d="M25.8 77.6c0 7.1-5.8 12.9-12.9 12.9S0 84.7 0 77.6s5.8-12.9 12.9-12.9h12.9v12.9zm6.5 0c0-7.1 5.8-12.9 12.9-12.9s12.9 5.8 12.9 12.9v32.3c0 7.1-5.8 12.9-12.9 12.9s-12.9-5.8-12.9-12.9V77.6z" />
      <path fill="#36c5f0" d="M45.2 25.8c-7.1 0-12.9-5.8-12.9-12.9S38.1 0 45.2 0s12.9 5.8 12.9 12.9v12.9H45.2zm0 6.5c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9H12.9C5.8 58.1 0 52.3 0 45.2s5.8-12.9 12.9-12.9h32.3z" />
      <path fill="#2eb67d" d="M97 45.2c0-7.1 5.8-12.9 12.9-12.9s12.9 5.8 12.9 12.9-5.8 12.9-12.9 12.9H97V45.2zm-6.5 0c0 7.1-5.8 12.9-12.9 12.9s-12.9-5.8-12.9-12.9V12.9C64.7 5.8 70.5 0 77.6 0s12.9 5.8 12.9 12.9v32.3z" />
      <path fill="#ecb22e" d="M77.6 97c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9-12.9-5.8-12.9-12.9V97h12.9zm0-6.5c-7.1 0-12.9-5.8-12.9-12.9s5.8-12.9 12.9-12.9h32.3c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9H77.6z" />
    </svg>
  );
}

const dark = (hex: string) => {
  const n = parseInt(hex, 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 60;
};

/** Icon for a step: a brand logo for app steps (`si:<slug>`), otherwise a line icon. */
export function NodeGlyph({ name, color, size = 40 }: { name: string; color: string; size?: number }) {
  if (name === "si:slack") return <SlackMark size={size * 0.9} />;
  if (name.startsWith("si:")) {
    const b = BRANDS[name.slice(3)];
    if (b) {
      const ink = dark(b.hex);
      return (
        <svg className={`brand-logo ${ink ? "ink" : ""}`} width={size * 0.9} height={size * 0.9} viewBox="0 0 24 24" aria-hidden="true">
          <path d={b.path} fill={ink ? undefined : `#${b.hex}`} />
        </svg>
      );
    }
  }
  const I = MAP[name] ?? Box;
  // Core steps stay monochrome so the real app logos stand out.
  void color;
  return <I size={size} color="currentColor" strokeWidth={1.6} style={{ color: "var(--text-2)" }} aria-hidden="true" />;
}

export function NodeIcon({ name, color, size = 28 }: { name: string; color: string; size?: number }) {
  return (
    <span className="node-tile" style={{ width: size, height: size }} aria-hidden="true">
      <NodeGlyph name={name} color={color} size={size * 0.6} />
    </span>
  );
}
