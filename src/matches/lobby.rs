//! Standalone, unranked admission. PostgreSQL serializes room membership per game.
//! Match creation after commit is idempotent: either participant may retry via poll.
use super::*;
use sha2::Digest;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    game: String,
    action: String,
    code: Option<String>,
    member: Option<String>,
    seats: Option<u32>,
}
#[derive(FromRow)]
struct Room {
    code: String,
    seats: i32,
    members: Vec<String>,
    match_id: Option<Uuid>,
    successor: Option<String>,
}
fn bad(reason: &'static str) -> Api {
    Api(StatusCode::BAD_REQUEST, reason)
}
fn missing() -> Api {
    Api(StatusCode::NOT_FOUND, "room_unavailable")
}
fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
async fn room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    game: &str,
    code: &str,
) -> Result<Room, Api> {
    sqlx::query_as(
        "SELECT * FROM dg_match.lobbies WHERE game=$1 AND code=$2 AND expires_at>now() FOR UPDATE",
    )
    .bind(game)
    .bind(code)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or_else(missing)
}
async fn new_room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    game: &str,
    seats: i32,
    quick: bool,
) -> Result<Room, Api> {
    let limit = std::env::var("DG_LOBBY_MAX_ROOMS")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(1024);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM dg_match.lobbies WHERE game=$1")
        .bind(game)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    if count >= limit {
        return Err(Api(StatusCode::TOO_MANY_REQUESTS, "lobby_capacity"));
    }
    let code = Uuid::new_v4().simple().to_string()[..10].to_uppercase();
    sqlx::query_as(
        "INSERT INTO dg_match.lobbies(code,game,seats,quick) VALUES($1,$2,$3,$4) RETURNING *",
    )
    .bind(code)
    .bind(game)
    .bind(seats)
    .bind(quick)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)
}
pub(super) async fn handle(
    State(s): State<Service>,
    Json(q): Json<Request>,
) -> Result<impl IntoResponse, Api> {
    let origin = std::env::var("DG_LOBBY_ORIGIN").map_err(|_| missing())?;
    let origin = origin.trim_end_matches('/');
    let ws = if let Some(host) = origin.strip_prefix("https://") {
        format!("wss://{host}")
    } else if let Some(host) = origin.strip_prefix("http://") {
        format!("ws://{host}")
    } else {
        return Err(bad("invalid_lobby_origin"));
    };
    let enabled = |name: &str| {
        std::env::var(name)
            .unwrap_or_default()
            .split(',')
            .any(|g| !g.is_empty() && g.trim() == q.game)
    };
    if !enabled("DG_LOBBY_GAMES") {
        return Err(missing());
    }
    let watching = q.action == "watch";
    if watching && (!enabled("DG_LOBBY_SPECTATORS") || crate::providers::external(&q.game)) {
        return Err(missing());
    }
    let mut bot = q.action == "bot";
    if bot && !enabled("DG_LOBBY_BOTS") {
        return Err(bad("bot_unavailable"));
    }
    let fresh = watching || matches!(q.action.as_str(), "quick" | "bot" | "create" | "join");
    let member = if fresh {
        Uuid::new_v4().to_string()
    } else {
        q.member.ok_or_else(missing)?
    };
    let key = digest(&member);
    let external = crate::providers::external(&q.game);
    let seats = if external {
        let count = q.seats.unwrap_or(2);
        if bot || !(2..=32).contains(&count) {
            return Err(bad("invalid_external_seats"));
        }
        count
    } else if matches!(q.action.as_str(), "quick" | "create" | "bot") {
        let rel =
            s.0.registry
                .active(&q.game)
                .await
                .map_err(|_| Api(StatusCode::NOT_FOUND, "no_active_game"))?;
        let seats = if bot {
            2
        } else {
            q.seats.unwrap_or(rel.manifest.min_seats)
        };
        if !(rel.manifest.min_seats..=rel.manifest.max_seats).contains(&seats) {
            return Err(bad("invalid_seat_count"));
        }
        seats
    } else {
        0
    };
    let mut tx = s.0.pool.begin().await.map_err(db_error)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1),301)")
        .bind(&q.game)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
    sqlx::query("DELETE FROM dg_match.lobbies WHERE game=$1 AND expires_at<=now()")
        .bind(&q.game)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
    let code = q.code.unwrap_or_default().trim().to_ascii_uppercase();
    let mut r = if matches!(q.action.as_str(), "quick" | "bot" | "create") {
        let quick = q.action == "quick";
        let found = if quick {
            sqlx::query_as("SELECT * FROM dg_match.lobbies WHERE game=$1 AND seats=$2 AND quick AND match_id IS NULL ORDER BY created_at LIMIT 1 FOR UPDATE").bind(&q.game).bind(seats as i32).fetch_optional(&mut *tx).await.map_err(db_error)?
        } else {
            None
        };
        match found {
            Some(r) => r,
            None => new_room(&mut tx, &q.game, seats as i32, quick).await?,
        }
    } else {
        room(&mut tx, &q.game, &code).await?
    };
    if !fresh && !r.members.contains(&key) {
        return Err(missing());
    }
    match q.action.as_str() {
        "create" | "bot" | "quick" | "join" | "poll" => {}
        "watch" => {
            if r.match_id.is_none() {
                return Err(bad("not_matched"));
            }
        }
        "cancel" => {
            if r.match_id.is_some() {
                return Err(Api(StatusCode::CONFLICT, "already_matched"));
            }
            sqlx::query("DELETE FROM dg_match.lobbies WHERE code=$1")
                .bind(&r.code)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            tx.commit().await.map_err(db_error)?;
            return Ok((
                [("cache-control", "no-store")],
                Json(json!({"status":"cancelled","code":r.code,"member":member})),
            ));
        }
        "rematch" => {
            let id = r.match_id.ok_or_else(|| bad("not_matched"))?;
            bot = r.members.iter().any(|k| k == "bot");
            let complete:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dg_match.match_sessions WHERE id=$1 AND terminal IS NOT NULL)").bind(id).fetch_one(&mut *tx).await.map_err(db_error)?;
            if !external && !complete {
                return Err(Api(StatusCode::CONFLICT, "match_in_progress"));
            }
            let next = match &r.successor {
                Some(c) => room(&mut tx, &q.game, c).await.ok(),
                None => None,
            };
            r = if let Some(next) = next {
                next
            } else {
                let next = new_room(&mut tx, &q.game, r.seats, false).await?;
                sqlx::query("UPDATE dg_match.lobbies SET successor=$2 WHERE code=$1")
                    .bind(&r.code)
                    .bind(&next.code)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_error)?;
                next
            };
        }
        _ => return Err(bad("unknown_action")),
    }
    if !watching && !r.members.contains(&key) {
        if r.match_id.is_some() {
            return Err(Api(StatusCode::CONFLICT, "room_full"));
        }
        r.members.push(key.clone());
        if bot {
            r.members.push("bot".into());
        }
        if r.members.len() == r.seats as usize {
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO dg_match.lobby_matches VALUES($1)")
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            r.match_id = Some(id);
        }
        sqlx::query("UPDATE dg_match.lobbies SET members=$2,match_id=$3,expires_at=now()+CASE WHEN $3::uuid IS NULL THEN interval '10 minutes' ELSE interval '24 hours' END WHERE code=$1").bind(&r.code).bind(&r.members).bind(r.match_id).execute(&mut *tx).await.map_err(db_error)?;
    }
    tx.commit().await.map_err(db_error)?;
    let mut out = json!({"status":"waiting","code":r.code,"member":member,"players":r.members.len(),"seats":r.seats});
    if let Some(id) = r.match_id {
        let role = if watching {
            u32::MAX as usize
        } else {
            r.members
                .iter()
                .position(|k| k == &key)
                .ok_or_else(missing)?
        };
        if external {
            match crate::providers::allocate(&q.game, id, role, r.seats).await {
                Ok(context) => {
                    out["status"] = json!("matched");
                    out["context"] = context;
                }
                Err(_) => {
                    out["reason"] = json!("provider_pending");
                }
            }
            return Ok(([("cache-control", "no-store")], Json(out)));
        }
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-admin-token",
            s.0.admin_key.parse().map_err(|_| bad("invalid_config"))?,
        );
        let Json(mut context) = create(
            State(s.clone()),
            Path(id),
            headers,
            Json(Create {
                game_id: q.game,
                seats: r.seats as u32,
                map_id: None,
                ranked: false,
                config: if r.members.iter().any(|k| k == "bot") {
                    json!({"botSeat":1})
                } else {
                    json!({})
                },
            }),
        )
        .await?;
        let exp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            + 300;
        let claims = json!({"aud":"match","matchId":id,"role":role,"gameId":context["gameId"],"release":context["release"],"exp":exp});
        let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
        let mut mac = Hmac::<Sha256>::new_from_slice(s.0.ticket_key.as_bytes())
            .map_err(|_| bad("invalid_config"))?;
        mac.update(payload.as_bytes());
        context["ticket"] = json!(format!(
            "{}.{}",
            payload,
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        ));
        context["role"] = json!(role);
        context["spectator"] = json!(watching);
        context["wsUrl"] = json!(format!("{ws}/ws/{id}"));
        context["type"] = json!("dg:context");
        context["version"] = json!(1);
        out["status"] = json!("matched");
        out["context"] = context;
    }
    Ok(([("cache-control", "no-store")], Json(out)))
}
