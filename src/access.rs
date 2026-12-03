use axum::{
    extract::{Request, State},
    http::{HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct ClubAccess {
    pub key: String,
    pub publisher: String,
    pub internal: HeaderValue,
}
/// A club can resolve a published game, stage content-addressed world bytes and
/// manage its matches. Release activation and storage administration stay in CI.
pub async fn scope_club(State(keys): State<ClubAccess>, mut req: Request, next: Next) -> Response {
    let supplied = req
        .headers()
        .get("x-admin-token")
        .map(|v| v.as_bytes())
        .unwrap_or_default();
    let path = req.uri().path();
    let method = req.method();
    let allowed = (path.starts_with("/internal/matches/") && method == Method::POST)
        || (path
            .strip_prefix("/internal/games/")
            .is_some_and(|g| !g.contains('/'))
            && method == Method::GET)
        || (path.starts_with("/internal/blobs/")
            && matches!(*method, Method::GET | Method::HEAD | Method::PUT));
    let publishing = (path.starts_with("/internal/blobs/")
        && matches!(*method, Method::HEAD | Method::PUT))
        || (path == "/internal/releases" && method == Method::POST)
        || (path.starts_with("/internal/games/") && method == Method::POST);
    let club = allowed && !keys.key.is_empty() && bool::from(supplied.ct_eq(keys.key.as_bytes()));
    let ci = publishing
        && !keys.publisher.is_empty()
        && bool::from(supplied.ct_eq(keys.publisher.as_bytes()));
    if club || ci {
        req.headers_mut()
            .insert("x-admin-token", keys.internal.clone());
    }
    next.run(req).await
}
