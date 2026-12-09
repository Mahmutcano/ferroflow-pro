//! Expression engine. Any string parameter can contain `{{ ... }}` blocks that are
//! evaluated with Rhai, a sandboxed scripting language embedded in Rust.
//! Variables: `json` (current item), `nodes` (outputs of earlier nodes by name),
//! `env` (only variables prefixed with FERRO_), `now` (RFC 3339 timestamp).

use anyhow::{anyhow, Result};
use rhai::{Dynamic, Engine, Scope};
use serde_json::{Map, Value};

pub fn make_engine() -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(2_000_000);
    e.set_max_expr_depths(64, 64);
    e.set_max_string_size(5_000_000);
    e.set_max_array_size(200_000);
    e.set_max_map_size(200_000);
    e.set_max_call_levels(32);
    // Small helpers that make templates pleasant to write.
    e.register_fn("to_json", |d: Dynamic| -> String {
        rhai::serde::from_dynamic::<Value>(&d)
            .map(|v| v.to_string())
            .unwrap_or_default()
    });
    e.register_fn("parse_json", |s: &str| -> Dynamic {
        serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|v| rhai::serde::to_dynamic(v).ok())
            .unwrap_or(Dynamic::UNIT)
    });
    e.register_fn("slug", |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    });
    e
}

pub struct Ctx<'a> {
    pub item: &'a Value,
    pub nodes: &'a Map<String, Value>,
    pub env: &'a Value,
}

pub fn to_dyn(v: &Value) -> Dynamic {
    rhai::serde::to_dynamic(v).unwrap_or(Dynamic::UNIT)
}

pub fn from_dyn(d: &Dynamic) -> Value {
    rhai::serde::from_dynamic::<Value>(d).unwrap_or(Value::Null)
}

pub fn scope_for(ctx: &Ctx) -> Scope<'static> {
    let mut s = Scope::new();
    s.push_dynamic("json", to_dyn(ctx.item));
    s.push_dynamic("nodes", to_dyn(&Value::Object(ctx.nodes.clone())));
    s.push_dynamic("env", to_dyn(ctx.env));
    s.push("now", chrono::Utc::now().to_rfc3339());
    s
}

/// Translate n8n-style expressions so workflows and habits carry over:
/// `$json.x`, `$('Node').item.json.x`, `$node["Node"].json`, `$now`, `$env.X`, `.length`, `.toUpperCase()`.
pub fn n8n_compat(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    let mut i = 0;
    while i < expr.len() {
        let rest_all = &expr[i..];
        if rest_all.starts_with("$('") || rest_all.starts_with("$(\"") {
            let q = rest_all.as_bytes()[2] as char;
            if let Some(end) = expr[i + 3..].find(q) {
                let name = &expr[i + 3..i + 3 + end];
                let mut j = i + 3 + end + 1;
                if expr[j..].starts_with(')') {
                    j += 1;
                    let rest = &expr[j..];
                    let (repl, skip) = if rest.starts_with(".item.json") {
                        ("json", ".item.json".len())
                    } else if rest.starts_with(".first().json") {
                        ("json", ".first().json".len())
                    } else if rest.starts_with(".last().json") {
                        ("json", ".last().json".len())
                    } else if rest.starts_with(".all()") {
                        ("items", ".all()".len())
                    } else {
                        ("", 0)
                    };
                    out.push_str(&format!("nodes[\"{}\"]", name.replace('"', "\\\"")));
                    if !repl.is_empty() {
                        out.push('.');
                        out.push_str(repl);
                    }
                    i = j + skip;
                    continue;
                }
            }
        }
        let ch = rest_all.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    let mut s = out;
    for (from, to) in [
        ("$node[", "nodes["),
        ("$input.item.json", "json"),
        ("$input.first().json", "json"),
        ("$json", "json"),
        ("$now", "now"),
        ("$today", "now"),
        ("$env", "env"),
        (".toUpperCase()", ".to_upper()"),
        (".toLowerCase()", ".to_lower()"),
        (".length", ".len()"),
        ("JSON.stringify(", "to_json("),
        ("===", "=="),
        ("!==", "!="),
    ] {
        s = s.replace(from, to);
    }
    s
}

pub fn eval(engine: &Engine, expr: &str, ctx: &Ctx) -> Result<Value> {
    let expr = &n8n_compat(expr);
    let mut scope = scope_for(ctx);
    let d: Dynamic = engine
        .eval_with_scope(&mut scope, expr)
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("not registered for type '()'") || msg.contains("Unknown property") {
                let field = msg.split('\'').nth(1).unwrap_or("?");
                anyhow!("expression `{}` failed: the data has no field '{}' here (or something before it is empty). Check the field name, or run the previous step to see its data.", expr.trim(), field)
            } else {
                anyhow!("expression `{}` failed: {}", expr.trim(), msg)
            }
        })?;
    Ok(from_dyn(&d))
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::String(s) => !s.is_empty() && s != "false",
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn value_to_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Render a template string. A string that is exactly one `{{ expr }}` keeps the
/// expression's type (number, object...); otherwise blocks are interpolated as text.
pub fn render_str(engine: &Engine, s: &str, ctx: &Ctx) -> Result<Value> {
    // n8n stores expressions with a leading "=" (e.g. "={{ $json.x }}").
    let s = if s.starts_with("={{") { &s[1..] } else { s };
    if !s.contains("{{") {
        return Ok(Value::String(s.to_string()));
    }
    let trimmed = s.trim();
    if trimmed.starts_with("{{")
        && trimmed.ends_with("}}")
        && trimmed.matches("{{").count() == 1
    {
        let inner = &trimmed[2..trimmed.len() - 2];
        return eval(engine, inner, ctx);
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| anyhow!("unclosed {{{{ in template"))?;
        let v = eval(engine, &after[..end], ctx)?;
        out.push_str(&value_to_text(&v));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(Value::String(out))
}

/// Render every string inside a JSON value.
pub fn render(engine: &Engine, v: &Value, ctx: &Ctx) -> Result<Value> {
    Ok(match v {
        Value::String(s) => render_str(engine, s, ctx)?,
        Value::Array(a) => Value::Array(
            a.iter()
                .map(|x| render(engine, x, ctx))
                .collect::<Result<Vec<_>>>()?,
        ),
        Value::Object(o) => {
            let mut m = Map::new();
            for (k, x) in o {
                m.insert(k.clone(), render(engine, x, ctx)?);
            }
            Value::Object(m)
        }
        other => other.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_and_interpolated() {
        let e = make_engine();
        let item = json!({"name":"Ada","n":4});
        let nodes = Map::new();
        let env = json!({});
        let ctx = Ctx { item: &item, nodes: &nodes, env: &env };
        assert_eq!(render_str(&e, "{{ json.n * 2 }}", &ctx).unwrap(), json!(8));
        assert_eq!(
            render_str(&e, "Hi {{ json.name.to_upper() }}!", &ctx).unwrap(),
            json!("Hi ADA!")
        );
        assert_eq!(render_str(&e, "{{ slug(\"Hello World!\") }}", &ctx).unwrap(), json!("hello-world"));
    }

    #[test]
    fn n8n_syntax() {
        let e = make_engine();
        let item = json!({"name":"Ada"});
        let mut nodes = Map::new();
        nodes.insert("Lead".into(), json!({"json": {"score": 91}, "items": [{"score": 91}]}));
        let env = json!({});
        let ctx = Ctx { item: &item, nodes: &nodes, env: &env };
        assert_eq!(render_str(&e, "={{ $json.name.toUpperCase() }}", &ctx).unwrap(), json!("ADA"));
        assert_eq!(render_str(&e, "{{ $('Lead').item.json.score }}", &ctx).unwrap(), json!(91));
        assert_eq!(render_str(&e, "{{ $('Lead').all().length }}", &ctx).unwrap(), json!(1));
        assert_eq!(render_str(&e, "{{ $json.name.length === 3 }}", &ctx).unwrap(), json!(true));
    }
}
