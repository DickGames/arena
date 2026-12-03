// Start separate OS processes so SIGKILL exercises the actual lease, database and outbox.
use axum::{Router, routing::get};
use dg_match_service::{artifacts, matches};
use object_store::local::LocalFileSystem;
use std::{env, process::Command, sync::Arc};

#[tokio::test]
async fn serve_lifecycle_fixture() {
    let Ok(root) = env::var("DG_LIFECYCLE_FIXTURE") else {
        return;
    };
    let pool = sqlx::PgPool::connect(&env::var("DG_MATCH_TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let store = Arc::new(LocalFileSystem::new_with_prefix(root).unwrap());
    let admin = env::var("DG_ADMIN_TOKEN").unwrap();
    let registry = artifacts::Registry::new(pool.clone(), store.clone(), store, admin.clone())
        .await
        .unwrap();
    let service = matches::Service::new(
        pool,
        registry.clone(),
        env::var("DG_TICKET_SECRET").unwrap(),
        env::var("DG_CLUB_URL").unwrap(),
        admin,
    )
    .await
    .unwrap();
    let router = Router::new()
        .route("/readyz", get(|| async { "ok" }))
        .route(
            "/sdk/match-v1.js",
            get(|| async {
                (
                    [("content-type", "application/javascript")],
                    include_str!("../sdk/browser/match-v1.js"),
                )
            }),
        )
        .merge(matches::router(service))
        .merge(artifacts::router(registry));
    let socket = tokio::net::TcpListener::bind(format!(
        "127.0.0.1:{}",
        env::var("DG_FIXTURE_PORT").unwrap_or_else(|_| "0".into())
    ))
    .await
    .unwrap();
    std::fs::write(
        env::var("DG_PORT_FILE").unwrap(),
        socket.local_addr().unwrap().port().to_string(),
    )
    .unwrap();
    axum::serve(socket, router).await.unwrap();
}
#[test]
fn websocket_lifecycle_and_crash_recovery() {
    if env::var_os("DG_MATCH_TEST_DATABASE_URL").is_none() {
        eprintln!("Set DG_MATCH_TEST_DATABASE_URL to an isolated local PostgreSQL database to run");
        return;
    }
    let status = Command::new("node")
        .arg("tests/lifecycle.mjs")
        .env("DG_FIXTURE_BINARY", env::current_exe().unwrap())
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .unwrap();
    assert!(status.success(), "match lifecycle integration failed");
}
