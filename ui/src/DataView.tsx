import { useMemo, useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";

export type ViewMode = "schema" | "table" | "json";

const ident = /^[A-Za-z_][A-Za-z0-9_]*$/;
const join = (base: string, key: string | number) =>
  typeof key === "number" ? `${base}[${key}]` : ident.test(key) ? `${base}.${key}` : `${base}["${key}"]`;

function typeOf(v: any) {
  if (v === null) return "null";
  if (Array.isArray(v)) return "array";
  return typeof v;
}
const TYPE_ICON: Record<string, string> = { string: "T", number: "#", boolean: "◐", object: "{}", array: "[]", null: "∅", undefined: "?" };

function preview(v: any) {
  if (v === null) return "null";
  if (typeof v === "string") return v.length > 60 ? v.slice(0, 60) + "…" : v;
  if (typeof v === "object") return Array.isArray(v) ? `${v.length} item${v.length === 1 ? "" : "s"}` : "";
  return String(v);
}

function drag(e: React.DragEvent, expr: string) {
  e.dataTransfer.setData("text/plain", `{{ ${expr} }}`);
  e.dataTransfer.effectAllowed = "copy";
}

function SchemaRow({ k, v, path, depth }: { k: string | number; v: any; path: string; depth: number }) {
  const [open, setOpen] = useState(depth < 2);
  const t = typeOf(v);
  const nested = t === "object" || t === "array";
  const children = nested ? (t === "array" ? (v as any[]).slice(0, 1).map((x, i) => [i, x] as const) : Object.entries(v)) : [];
  return (
    <li>
      <div className="schema-row" style={{ paddingLeft: depth * 14 }}>
        {nested ? (
          <button className="caret" onClick={() => setOpen(!open)} aria-label={open ? "Collapse" : "Expand"}>
            {open ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
          </button>
        ) : <span className="caret" />}
        <span className="schema-pill" draggable onDragStart={(e) => drag(e, path)} title={`Drag into a field: {{ ${path} }}`}>
          <span className={`t-ico t-${t}`}>{TYPE_ICON[t]}</span>
          {String(k)}
        </span>
        <span className="schema-val">{preview(v)}</span>
      </div>
      {nested && open && children.length > 0 && (
        <ul>{children.map(([ck, cv]) => <SchemaRow key={String(ck)} k={ck} v={cv} path={join(path, ck)} depth={depth + 1} />)}</ul>
      )}
    </li>
  );
}

export function SchemaView({ items, base }: { items: any[]; base: string }) {
  const first = items[0];
  if (first === undefined) return <p className="muted small pad">No fields.</p>;
  if (typeof first !== "object" || first === null) {
    return <ul className="schema"><SchemaRow k="value" v={first} path={base} depth={0} /></ul>;
  }
  return (
    <ul className="schema">
      {Object.entries(first).map(([k, v]) => <SchemaRow key={k} k={k} v={v} path={join(base, k)} depth={0} />)}
    </ul>
  );
}

export function TableView({ items, base }: { items: any[]; base: string }) {
  const cols = useMemo(() => {
    const s = new Set<string>();
    items.slice(0, 50).forEach((it) => it && typeof it === "object" && !Array.isArray(it) && Object.keys(it).forEach((k) => s.add(k)));
    return [...s];
  }, [items]);
  if (!cols.length) return <JsonView data={items} />;
  const cell = (v: any) => (v === undefined ? "" : typeof v === "object" ? JSON.stringify(v) : String(v));
  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>{cols.map((c) => <th key={c} draggable onDragStart={(e) => drag(e, join(base, c))} title={`Drag: {{ ${join(base, c)} }}`}>{c}</th>)}</tr>
        </thead>
        <tbody>
          {items.slice(0, 100).map((it, i) => (
            <tr key={i}>{cols.map((c) => <td key={c}>{cell(it?.[c])}</td>)}</tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function JsonView({ data }: { data: any }) {
  return <pre className="json-view">{JSON.stringify(data, null, 2)}</pre>;
}

export function ModeSwitch({ mode, onMode }: { mode: ViewMode; onMode: (m: ViewMode) => void }) {
  return (
    <div className="seg" role="tablist" aria-label="Data view">
      {(["schema", "table", "json"] as ViewMode[]).map((m) => (
        <button key={m} role="tab" aria-selected={mode === m} className={mode === m ? "on" : ""} onClick={() => onMode(m)}>
          {m === "schema" ? "Schema" : m === "table" ? "Table" : "JSON"}
        </button>
      ))}
    </div>
  );
}

export function DataBlock({ items, base, mode }: { items: any[]; base: string; mode: ViewMode }) {
  if (mode === "json") return <JsonView data={items} />;
  if (mode === "table") return <TableView items={items} base={base} />;
  return <SchemaView items={items} base={base} />;
}
