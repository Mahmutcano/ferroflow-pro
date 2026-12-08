//! App integrations. Each receives rendered params and the decrypted credential.

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Map, Value};
use std::time::Duration;

fn s<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p.get(k).and_then(|v| v.as_str()).filter(|x| !x.trim().is_empty())
}
fn need<'a>(p: &'a Value, k: &str) -> Result<&'a str> {
    s(p, k).ok_or_else(|| anyhow!("`{}` is required", k))
}
fn text(p: &Value, k: &str) -> String {
    match p.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(o) => o.to_string(),
    }
}
/// Accept a JSON object given either as an object or as a JSON string.
fn obj(p: &Value, k: &str) -> Result<Map<String, Value>> {
    match p.get(k) {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(m)) => Ok(m.clone()),
        Some(Value::String(t)) if t.trim().is_empty() => Ok(Map::new()),
        Some(Value::String(t)) => match serde_json::from_str::<Value>(t)? {
            Value::Object(m) => Ok(m),
            _ => bail!("`{}` must be a JSON object", k),
        },
        _ => bail!("`{}` must be a JSON object", k),
    }
}
fn cred<'a>(c: &'a Value, k: &str) -> Result<&'a str> {
    c.get(k)
        .and_then(|v| v.as_str())
        .filter(|x| !x.is_empty())
        .ok_or_else(|| anyhow!("credential is missing `{}`", k))
}

enum Auth<'a> {
    None,
    Bearer(&'a str),
}

async fn call(http: &reqwest::Client, method: reqwest::Method, url: &str, auth: Auth<'_>, headers: &[(&str, &str)], body: Option<Value>) -> Result<Value> {
    let mut req = http.request(method, url).timeout(Duration::from_secs(60));
    if let Auth::Bearer(t) = auth {
        req = req.bearer_auth(t);
    }
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.map_err(|e| anyhow!("request failed: {e}"))?;
    let status = resp.status();
    let t = resp.text().await?;
    let v = if t.trim().is_empty() { json!({ "ok": true, "status": status.as_u16() }) } else { serde_json::from_str::<Value>(&t).unwrap_or(Value::String(t)) };
    if !status.is_success() {
        let msg = v.to_string();
        bail!("HTTP {}: {}", status.as_u16(), msg.chars().take(400).collect::<String>());
    }
    Ok(v)
}

use reqwest::Method as M;

pub async fn run(kind: &str, p: &Value, c: &Value, http: &reqwest::Client) -> Result<Vec<Value>> {
    let op = s(p, "operation").unwrap_or("");
    match kind {
        "app.slack" => {
            let token = cred(c, "token")?;
            let r = call(http, M::POST, "https://slack.com/api/chat.postMessage", Auth::Bearer(token), &[],
                Some(json!({ "channel": need(p, "channel")?, "text": text(p, "text") }))).await?;
            if r["ok"] != json!(true) {
                bail!("Slack: {}", r["error"]);
            }
            Ok(vec![r])
        }
        "app.telegram" => {
            let token = cred(c, "botToken")?;
            let mut body = json!({ "chat_id": need(p, "chatId")?, "text": text(p, "text") });
            if let Some(pm) = s(p, "parseMode").filter(|x| *x != "none") {
                body["parse_mode"] = json!(pm);
            }
            let r = call(http, M::POST, &format!("https://api.telegram.org/bot{}/sendMessage", token), Auth::None, &[], Some(body)).await?;
            Ok(vec![r.get("result").cloned().unwrap_or(r)])
        }
        "app.discord" => {
            let url = cred(c, "webhookUrl")?;
            let mut body = json!({ "content": text(p, "content") });
            if let Some(u) = s(p, "username") {
                body["username"] = json!(u);
            }
            let r = call(http, M::POST, &format!("{}?wait=true", url), Auth::None, &[], Some(body)).await?;
            Ok(vec![r])
        }
        "app.whatsapp" => {
            let token = cred(c, "accessToken")?;
            let phone_id = cred(c, "phoneNumberId")?;
            let body = json!({ "messaging_product": "whatsapp", "to": need(p, "to")?, "type": "text", "text": { "body": text(p, "text") } });
            let r = call(http, M::POST, &format!("https://graph.facebook.com/v21.0/{}/messages", phone_id), Auth::Bearer(token), &[], Some(body)).await?;
            Ok(vec![r])
        }
        "app.email" => Ok(vec![send_email(p, c).await?]),
        "app.notion" => {
            let token = cred(c, "token")?;
            let h = [("Notion-Version", "2022-06-28")];
            let db = need(p, "databaseId")?;
            match op {
                "query" => {
                    let mut body = json!({ "page_size": p.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).min(100) });
                    let f = obj(p, "filter")?;
                    if !f.is_empty() {
                        body["filter"] = Value::Object(f);
                    }
                    let r = call(http, M::POST, &format!("https://api.notion.com/v1/databases/{}/query", db), Auth::Bearer(token), &h, Some(body)).await?;
                    Ok(r["results"].as_array().cloned().unwrap_or_default())
                }
                _ => {
                    let mut props = obj(p, "properties")?;
                    if let Some(title) = s(p, "title") {
                        let key = s(p, "titleProperty").unwrap_or("Name");
                        props.insert(key.to_string(), json!({ "title": [{ "text": { "content": title } }] }));
                    }
                    let body = json!({ "parent": { "database_id": db }, "properties": props });
                    Ok(vec![call(http, M::POST, "https://api.notion.com/v1/pages", Auth::Bearer(token), &h, Some(body)).await?])
                }
            }
        }
        "app.airtable" => {
            let token = cred(c, "token")?;
            let url = format!("https://api.airtable.com/v0/{}/{}", need(p, "baseId")?, urlencoding::encode(need(p, "table")?));
            match op {
                "list" => {
                    let mut u = format!("{}?maxRecords={}", url, p.get("limit").and_then(|v| v.as_u64()).unwrap_or(100));
                    if let Some(f) = s(p, "filterFormula") {
                        u.push_str(&format!("&filterByFormula={}", urlencoding::encode(f)));
                    }
                    let r = call(http, M::GET, &u, Auth::Bearer(token), &[], None).await?;
                    Ok(r["records"].as_array().cloned().unwrap_or_default().into_iter().map(|rec| {
                        let mut o = rec["fields"].as_object().cloned().unwrap_or_default();
                        o.insert("id".into(), rec["id"].clone());
                        o.insert("createdTime".into(), rec["createdTime"].clone());
                        Value::Object(o)
                    }).collect())
                }
                _ => {
                    let body = json!({ "fields": obj(p, "fields")?, "typecast": true });
                    Ok(vec![call(http, M::POST, &url, Auth::Bearer(token), &[], Some(body)).await?])
                }
            }
        }
        "app.github" => {
            let token = cred(c, "token")?;
            let h = [("Accept", "application/vnd.github+json")];
            let repo = format!("{}/{}", need(p, "owner")?, need(p, "repo")?);
            match op {
                "getRepo" => Ok(vec![call(http, M::GET, &format!("https://api.github.com/repos/{}", repo), Auth::Bearer(token), &h, None).await?]),
                _ => {
                    let mut body = json!({ "title": need(p, "title")?, "body": text(p, "body") });
                    if let Some(l) = s(p, "labels") {
                        body["labels"] = json!(l.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).collect::<Vec<_>>());
                    }
                    Ok(vec![call(http, M::POST, &format!("https://api.github.com/repos/{}/issues", repo), Auth::Bearer(token), &h, Some(body)).await?])
                }
            }
        }
        "app.hubspot" => {
            let token = cred(c, "token")?;
            let mut props = obj(p, "extra")?;
            for k in ["email", "firstname", "lastname", "phone", "company"] {
                if let Some(v) = s(p, k) {
                    props.insert(k.into(), json!(v));
                }
            }
            if !props.contains_key("email") {
                bail!("`email` is required");
            }
            Ok(vec![call(http, M::POST, "https://api.hubapi.com/crm/v3/objects/contacts", Auth::Bearer(token), &[], Some(json!({ "properties": props }))).await?])
        }
        "app.sheets" => sheets(op, p, c, http).await,
        "app.postgres" => postgres(op, p, c).await,
        "app.rss" => {
            let url = need(p, "url")?;
            let bytes = http.get(url).timeout(Duration::from_secs(30)).send().await?.error_for_status()?.bytes().await?;
            let feed = feed_rs::parser::parse(&bytes[..]).map_err(|e| anyhow!("not a valid RSS/Atom feed: {e}"))?;
            let limit = p.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;
            Ok(feed.entries.into_iter().take(limit).map(|e| json!({
                "id": e.id,
                "title": e.title.map(|t| t.content),
                "link": e.links.first().map(|l| l.href.clone()),
                "published": e.published.or(e.updated).map(|d| d.to_rfc3339()),
                "summary": e.summary.map(|t| t.content),
            })).collect())
        }
        other => bail!("unknown app `{}`", other),
    }
}

async fn send_email(p: &Value, c: &Value) -> Result<Value> {
    use lettre::message::{header::ContentType, Mailbox, MultiPart, SinglePart};
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

    let host = cred(c, "host")?;
    let port: u16 = c.get("port").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(587) as u16;
    let from: Mailbox = s(p, "from").or(c.get("from").and_then(|v| v.as_str())).ok_or_else(|| anyhow!("`from` is required"))?.parse()?;
    let mut b = Message::builder().from(from).subject(text(p, "subject"));
    for to in need(p, "to")?.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()) {
        b = b.to(to.parse()?);
    }
    let plain = text(p, "text");
    let html = text(p, "html");
    let msg = if html.trim().is_empty() {
        b.header(ContentType::TEXT_PLAIN).body(plain)?
    } else {
        b.multipart(MultiPart::alternative()
            .singlepart(SinglePart::plain(plain))
            .singlepart(SinglePart::html(html)))?
    };
    let builder = if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)?
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)?
    };
    let mut builder = builder.port(port).timeout(Some(Duration::from_secs(30)));
    if let (Ok(u), Ok(pw)) = (cred(c, "user"), cred(c, "password")) {
        builder = builder.credentials(Credentials::new(u.to_string(), pw.to_string()));
    }
    let r = builder.build().send(msg).await.map_err(|e| anyhow!("SMTP: {e}"))?;
    Ok(json!({ "sent": true, "code": r.code().to_string() }))
}

async fn google_token(http: &reqwest::Client, sa: &Value) -> Result<String> {
    #[derive(serde::Serialize)]
    struct Claims<'a> { iss: &'a str, scope: &'a str, aud: &'a str, iat: i64, exp: i64 }
    let email = sa["client_email"].as_str().ok_or_else(|| anyhow!("service account JSON has no client_email"))?;
    let key = sa["private_key"].as_str().ok_or_else(|| anyhow!("service account JSON has no private_key"))?;
    let now = chrono::Utc::now().timestamp();
    let claims = Claims { iss: email, scope: "https://www.googleapis.com/auth/spreadsheets", aud: "https://oauth2.googleapis.com/token", iat: now, exp: now + 3600 };
    let jwt = jsonwebtoken::encode(&jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256), &claims, &jsonwebtoken::EncodingKey::from_rsa_pem(key.as_bytes())?)?;
    let r: Value = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"), ("assertion", jwt.as_str())])
        .send()
        .await?
        .json()
        .await?;
    r["access_token"].as_str().map(|s| s.to_string()).ok_or_else(|| anyhow!("Google auth failed: {}", r))
}

async fn sheets(op: &str, p: &Value, c: &Value, http: &reqwest::Client) -> Result<Vec<Value>> {
    let sa: Value = match c.get("serviceAccountJson") {
        Some(Value::String(t)) => serde_json::from_str(t).map_err(|_| anyhow!("service account JSON is not valid JSON"))?,
        Some(v @ Value::Object(_)) => v.clone(),
        _ => bail!("credential is missing the service account JSON"),
    };
    let token = google_token(http, &sa).await?;
    let id = need(p, "spreadsheetId")?;
    let range = urlencoding::encode(s(p, "range").unwrap_or("Sheet1"));
    match op {
        "read" => {
            let r = call(http, M::GET, &format!("https://sheets.googleapis.com/v4/spreadsheets/{}/values/{}", id, range), Auth::Bearer(&token), &[], None).await?;
            let rows = r["values"].as_array().cloned().unwrap_or_default();
            let Some((head, body)) = rows.split_first() else { return Ok(vec![]) };
            let keys: Vec<String> = head.as_array().cloned().unwrap_or_default().iter().map(|h| h.as_str().unwrap_or("").to_string()).collect();
            Ok(body.iter().map(|row| {
                let cells = row.as_array().cloned().unwrap_or_default();
                Value::Object(keys.iter().enumerate().map(|(i, k)| (k.clone(), cells.get(i).cloned().unwrap_or(json!("")))).collect())
            }).collect())
        }
        _ => {
            let row = match p.get("row") {
                Some(Value::Array(a)) => a.clone(),
                Some(Value::String(t)) => match serde_json::from_str::<Value>(t) {
                    Ok(Value::Array(a)) => a,
                    _ => t.split(',').map(|x| json!(x.trim())).collect(),
                },
                _ => bail!("`row` must be a list of cell values"),
            };
            let url = format!("https://sheets.googleapis.com/v4/spreadsheets/{}/values/{}:append?valueInputOption=USER_ENTERED", id, range);
            Ok(vec![call(http, M::POST, &url, Auth::Bearer(&token), &[], Some(json!({ "values": [row] }))).await?])
        }
    }
}

async fn postgres(op: &str, p: &Value, c: &Value) -> Result<Vec<Value>> {
    let url = cred(c, "connectionString")?;
    let sql = need(p, "query")?.trim().trim_end_matches(';').to_string();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(15))
        .connect(url)
        .await
        .map_err(|e| anyhow!("Postgres connection failed: {e}"))?;
    let out = if op == "execute" {
        let r = sqlx::query(&sql).execute(&pool).await?;
        vec![json!({ "rowsAffected": r.rows_affected() })]
    } else {
        let wrapped = format!("SELECT coalesce(json_agg(t), '[]'::json)::text FROM ({}) t", sql);
        let txt: String = sqlx::query_scalar(&wrapped).fetch_one(&pool).await?;
        serde_json::from_str::<Vec<Value>>(&txt)?
    };
    pool.close().await;
    Ok(out)
}
