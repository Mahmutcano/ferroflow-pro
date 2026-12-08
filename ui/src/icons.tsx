import {
  Clock, Code2, Globe, GitBranch, Pencil, Play, Reply, Sparkles, Split, Timer, Webhook, Box, Bot,
  MessageSquare, MousePointerClick, Hash, Send, MessageCircle, Phone, Mail, Sheet, BookOpen, Table,
  GitPullRequest, Users, Database, Rss,
} from "lucide-react";

const MAP: Record<string, any> = {
  play: Play, webhook: Webhook, clock: Clock, sparkles: Sparkles, globe: Globe, pencil: Pencil,
  split: Split, code: Code2, "git-branch": GitBranch, timer: Timer, reply: Reply, bot: Bot,
  "message-square": MessageSquare, "mouse-pointer": MousePointerClick, hash: Hash, send: Send,
  "message-circle": MessageCircle, phone: Phone, mail: Mail, sheet: Sheet, "book-open": BookOpen,
  table: Table, "git-pull-request": GitPullRequest, users: Users, database: Database, rss: Rss,
};

/** Coloured glyph, used inside canvas nodes (large) and lists (small, with tile). */
export function NodeGlyph({ name, color, size = 40 }: { name: string; color: string; size?: number }) {
  const I = MAP[name] ?? Box;
  return <I size={size} color={color} strokeWidth={1.8} aria-hidden="true" />;
}

export function NodeIcon({ name, color, size = 28 }: { name: string; color: string; size?: number }) {
  const I = MAP[name] ?? Box;
  return (
    <span className="node-tile" style={{ width: size, height: size, background: `${color}1A`, borderColor: `${color}33` }} aria-hidden="true">
      <I size={size * 0.58} color={color} strokeWidth={2} />
    </span>
  );
}
