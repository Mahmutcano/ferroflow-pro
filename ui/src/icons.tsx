import {
  Clock, Code2, Globe, GitBranch, Pencil, Play, Reply, Sparkles, Split, Timer, Webhook, Box,
} from "lucide-react";

const MAP: Record<string, any> = {
  play: Play, webhook: Webhook, clock: Clock, sparkles: Sparkles, globe: Globe, pencil: Pencil,
  split: Split, code: Code2, "git-branch": GitBranch, timer: Timer, reply: Reply,
};

export function NodeIcon({ name, color, size = 26 }: { name: string; color: string; size?: number }) {
  const I = MAP[name] ?? Box;
  return (
    <span
      className="node-icon"
      style={{
        width: size, height: size,
        background: `linear-gradient(135deg, ${color}E6, ${color})`,
        boxShadow: `0 2px 8px ${color}55`,
      }}
      aria-hidden="true"
    >
      <I size={size * 0.54} color="#fff" strokeWidth={2.3} />
    </span>
  );
}
