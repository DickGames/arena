//! Optional server-to-server integrations. Endpoints come only from operator configuration.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{collections::BTreeMap, sync::OnceLock, time::Duration};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Provider {
    allocate: Option<String>,
    results: Option<String>,
    token: String,
}
static CONFIG: OnceLock<BTreeMap<String, Provider>> = OnceLock::new();
fn provider(game: &str) -> Option<&'static Provider> {
    CONFIG.get()?.get(game)
}
pub fn external(game: &str) -> bool {
    provider(game).is_some_and(|p| p.allocate.is_some())
}
fn parse(raw: &str) -> Result<BTreeMap<String, Provider>> {
    let config: BTreeMap<String, Provider> =
        serde_json::from_str(raw).context("invalid DG_PROVIDERS")?;
    for p in config.values() {
        ensure!(
            !p.token.is_empty() && (p.allocate.is_some() ^ p.results.is_some()),
            "choose one provider mode and set a token"
        );
        let url = reqwest::Url::parse(p.allocate.as_ref().or(p.results.as_ref()).unwrap())?;
        ensure!(
            url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))),
            "provider needs HTTPS or loopback"
        );
    }
    Ok(config)
}
fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?)
}
pub async fn allocate(game: &str, id: Uuid, role: usize, seats: i32) -> Result<Value> {
    let p = provider(game).context("unknown provider")?;
    let url = p.allocate.as_ref().context("no allocator")?;
    let response = client()?
        .post(url)
        .bearer_auth(&p.token)
        .header("Idempotency-Key", format!("{id}:{role}"))
        .json(&json!({"game":game,"matchId":id,"role":role,"seats":seats}))
        .send()
        .await?;
    ensure!(response.status().is_success(), "allocation failed");
    let mut context: Value = response.json().await?;
    ensure!(
        context.is_object()
            && context["ticket"].as_str().is_some_and(|v| !v.is_empty())
            && context["wsUrl"]
                .as_str()
                .is_some_and(|v| v.starts_with("wss://") || v.starts_with("ws://127.0.0.1:")),
        "invalid seat"
    );
    context["matchId"] = json!(id);
    context["role"] = json!(role);
    context["type"] = json!("dg:context");
    context["version"] = json!(1);
    context["gameId"] = json!(game);
    Ok(context)
}
pub async fn start(db: PgPool) -> Result<()> {
    let config = parse(&std::env::var("DG_PROVIDERS").unwrap_or_else(|_| "{}".into()))?;
    let games: Vec<String> = config
        .iter()
        .filter(|(_, p)| p.results.is_some())
        .map(|(g, _)| g.clone())
        .collect();
    CONFIG
        .set(config)
        .map_err(|_| anyhow::anyhow!("providers already initialized"))?;
    if games.is_empty() {
        return Ok(());
    }
    sqlx::raw_sql(include_str!("../sql/providers.sql"))
        .execute(&db)
        .await?;
    let http = client()?;
    tokio::spawn(async move {
        loop {
            match deliver(&db, &http, &games).await {
                Ok(true) => continue,
                Ok(false) => (),
                Err(_) => tracing::warn!("provider delivery deferred"),
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
    Ok(())
}
async fn deliver(db: &PgPool, http: &reqwest::Client, games: &[String]) -> Result<bool> {
    let row:Option<(Uuid,String,Value)>=sqlx::query_as("WITH due AS (SELECT d.match_id FROM dg_match.provider_delivery d JOIN dg_match.match_sessions s ON s.id=d.match_id WHERE s.game_id=ANY($1) AND d.delivered IS NULL AND d.due<=now() ORDER BY d.due LIMIT 1 FOR UPDATE OF d SKIP LOCKED) UPDATE dg_match.provider_delivery d SET attempts=attempts+1,due=now()+make_interval(secs=>least(3600,10*power(2,least(attempts,9)))::double precision) FROM due,dg_match.match_sessions s WHERE d.match_id=due.match_id AND s.id=d.match_id RETURNING s.id,s.game_id,s.terminal").bind(games).fetch_optional(db).await?;
    let Some((id, game, body)) = row else {
        return Ok(false);
    };
    let p = provider(&game).context("missing provider")?;
    let response = http
        .post(p.results.as_ref().context("missing endpoint")?)
        .bearer_auth(&p.token)
        .header("Idempotency-Key", id.to_string())
        .json(&body)
        .send()
        .await?;
    ensure!(response.status().is_success(), "provider rejected result");
    sqlx::query("UPDATE dg_match.provider_delivery SET delivered=now() WHERE match_id=$1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(true)
}
pub async fn enqueue(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
    game: &str,
) -> Result<()> {
    if provider(game).is_some_and(|p| p.results.is_some()) {
        sqlx::query(
            "INSERT INTO dg_match.provider_delivery(match_id) VALUES($1) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes() {
        assert!(
            parse(r#"{"pong":{"token":"test","results":"https://example.org/results"}}"#).is_ok()
        );
        assert!(parse(r#"{"pong":{"token":"test","allocate":"https://example.org","results":"https://example.org"}}"#).is_err());
        assert!(parse(r#"{"pong":{"token":"test","allocate":"http://example.org"}}"#).is_err());
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use axum::{
        Json, Router,
        http::{HeaderMap, StatusCode},
        routing::post,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    #[tokio::test]
    async fn allocation_and_retry() -> Result<()> {
        let Ok(url) = std::env::var("DG_PROVIDER_EMPTY_TEST_DB") else {
            return Ok(());
        };
        let db = PgPool::connect(&url).await?;
        sqlx::raw_sql("CREATE SCHEMA dg_match; CREATE TABLE dg_match.match_sessions(id uuid PRIMARY KEY,game_id text,terminal jsonb)").execute(&db).await?;
        sqlx::raw_sql(include_str!("../sql/providers.sql"))
            .execute(&db)
            .await?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = attempts.clone();
        let app = Router::new()
            .route(
                "/allocate",
                post(|Json(v): Json<Value>| async move {
                    assert_eq!(v["role"], 1);
                    Json(json!({"ticket":"example","wsUrl":"wss://example.org/game"}))
                }),
            )
            .route(
                "/results",
                post(move |headers: HeaderMap, Json(v): Json<Value>| async move {
                    assert_eq!(headers["idempotency-key"], v["matchId"].as_str().unwrap());
                    if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                        StatusCode::SERVICE_UNAVAILABLE
                    } else {
                        StatusCode::NO_CONTENT
                    }
                }),
            );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        CONFIG.set(parse(&json!({"outside":{"allocate":format!("{base}/allocate"),"token":"test"},"inside":{"results":format!("{base}/results"),"token":"test"}}).to_string())?).ok().unwrap();
        let id = Uuid::new_v4();
        assert_eq!(allocate("outside", id, 1, 2).await?["matchId"], json!(id));
        let mut tx = db.begin().await?;
        sqlx::query("INSERT INTO dg_match.match_sessions VALUES($1,'inside',$2)")
            .bind(id)
            .bind(json!({"matchId":id}))
            .execute(&mut *tx)
            .await?;
        enqueue(&mut tx, id, "inside").await?;
        tx.commit().await?;
        let games = ["inside".to_string()];
        let http = client()?;
        assert!(deliver(&db, &http, &games).await.is_err());
        assert!(!deliver(&db, &http, &games).await?);
        sqlx::query("UPDATE dg_match.provider_delivery SET due=now()")
            .execute(&db)
            .await?;
        assert!(deliver(&db, &http, &games).await?);
        assert!(!deliver(&db, &http, &games).await?);
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        Ok(())
    }
}
