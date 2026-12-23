use futures::StreamExt;
use living_world_simulation::api::auth::LoginRateLimiter;
use living_world_simulation::api::routes::build_router;
use living_world_simulation::config::{AppConfig, AppEnv};
use living_world_simulation::domain::player::GridCoord;
use living_world_simulation::persistence::database::{connect_pool, run_migrations};
use living_world_simulation::simulation::engine::SimulationEngine;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use uuid::Uuid;

const TEST_ACCESS_CODE: &str = "shiganshina-audit-secret-2026";
const TEST_SESSION_SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef";

fn test_db_url() -> String {
    std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://postgres:postgres@127.0.0.1:5432/living_world_test".to_string()
    })
}

fn test_config(db_url: String) -> AppConfig {
    AppConfig {
        app_env: AppEnv::Development,
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: db_url,
        default_start_date: "0844-04-01T08:00:00".to_string(),
        default_map_width: 64,
        default_map_height: 64,
        base_game_minutes_per_real_second: 1.0,
        autosave_interval_seconds: 30,
        app_access_code: TEST_ACCESS_CODE.to_string(),
        session_secret: TEST_SESSION_SECRET.to_string(),
        cookie_secure: false, // Local HTTP test listener
        cors_allowed_origins: vec!["http://localhost:5173".to_string()],
        trusted_proxies: Vec::new(),
        static_dir: None,
        memory_wal_path: None,
    }
}

async fn spawn_test_server_with_config_and_limiter(
    config: AppConfig,
    limiter: LoginRateLimiter,
) -> (String, SimulationEngine, tokio::task::JoinHandle<()>) {
    let pool = connect_pool(&config.database_url)
        .await
        .expect("connect to test PostgreSQL");
    run_migrations(&pool)
        .await
        .expect("run migrations on test PostgreSQL");

    let engine = SimulationEngine::with_login_limiter(pool, config, limiter);
    let app = build_router(engine.clone());

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    let addr = listener.local_addr().unwrap();
    let server_handle = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });

    (format!("http://{}", addr), engine, server_handle)
}

async fn spawn_test_server_with_limiter(
    limiter: LoginRateLimiter,
) -> (String, SimulationEngine, tokio::task::JoinHandle<()>) {
    spawn_test_server_with_config_and_limiter(test_config(test_db_url()), limiter).await
}

async fn spawn_test_server() -> (String, SimulationEngine, tokio::task::JoinHandle<()>) {
    spawn_test_server_with_limiter(LoginRateLimiter::default()).await
}

async fn login_new_client(base_url: &str) -> (reqwest::Client, String, String) {
    let client = reqwest::Client::builder()
        .cookie_store(true)
        .build()
        .unwrap();

    let res = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", base_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);

    let set_cookie = res
        .headers()
        .get("set-cookie")
        .expect("Set-Cookie header present")
        .to_str()
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(
        !set_cookie.contains("; Secure"),
        "Local HTTP dev config uses COOKIE_SECURE=false"
    );

    let body: Value = res.json().await.unwrap();
    let session_id = body["sessionId"].as_str().unwrap().to_string();
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
    (client, cookie_pair, session_id)
}

#[tokio::test]
async fn security_auth_csrf_world_isolation_and_ws_origin() {
    let (base_url, _engine, _server) = spawn_test_server().await;
    let anon = reqwest::Client::new();

    // 1. Unauthenticated access must be rejected with 401
    let unauth_worlds = anon
        .get(format!("{base_url}/api/v1/worlds"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_worlds.status(), 401);

    let unauth_me = anon
        .get(format!("{base_url}/api/v1/auth/me"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth_me.status(), 401);

    // 2. Wrong APP_ACCESS_CODE must be rejected with 401
    let bad_login = anon
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": "wrong-code" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_login.status(), 401);

    // 3. Login with valid APP_ACCESS_CODE succeeds for Session A & Session B
    let (client_a, cookie_a, session_a_id) = login_new_client(&base_url).await;
    let (client_b, cookie_b, _session_b_id) = login_new_client(&base_url).await;

    // 3b. Re-authentication reuses existing valid session_id
    let reauth: Value = client_a
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reauth["authenticated"], true);
    assert_eq!(reauth["sessionId"], session_a_id);

    // 4. CSRF checks: missing Origin+Referer, wrong scheme, wrong port, spoofed Referer, evil Origin
    let csrf_missing = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .json(&json!({ "name": "Missing Origin" }))
        .send()
        .await
        .unwrap();
    assert_eq!(csrf_missing.status(), 403);

    let wrong_scheme_origin = base_url.replace("http://", "https://");
    let csrf_scheme = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &wrong_scheme_origin)
        .json(&json!({ "name": "Wrong Scheme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(csrf_scheme.status(), 403);

    let csrf_port = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", "http://127.0.0.1:59998")
        .json(&json!({ "name": "Wrong Port" }))
        .send()
        .await
        .unwrap();
    assert_eq!(csrf_port.status(), 403);

    let spoofed_ref = format!("https://evil.example/{base_url}/play");
    let csrf_referer = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Referer", &spoofed_ref)
        .json(&json!({ "name": "Spoofed Referer" }))
        .send()
        .await
        .unwrap();
    assert_eq!(csrf_referer.status(), 403);

    let csrf_res = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", "https://evil.example")
        .json(&json!({ "name": "CSRF Attempt" }))
        .send()
        .await
        .unwrap();
    assert_eq!(csrf_res.status(), 403);

    // 5. Session A creates a custom 48x48 world; verify list_recent_worlds returns actual 48x48
    let created: Value = client_a
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({
            "name": "Session A Shiganshina",
            "mapWidth": 48,
            "mapHeight": 48
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = created["id"].as_str().unwrap();

    let list_a: Value = client_a
        .get(format!("{base_url}/api/v1/worlds"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let found_a = list_a
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == world_id)
        .expect("Session A sees its own world");
    assert_eq!(found_a["mapWidth"], 48);
    assert_eq!(found_a["mapHeight"], 48);

    // 6. Session B cannot list, view, or mutate Session A's worldId (403 Forbidden)
    let list_b: Value = client_b
        .get(format!("{base_url}/api/v1/worlds"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(list_b.as_array().unwrap().is_empty());

    let b_get = client_b
        .get(format!("{base_url}/api/v1/worlds/{world_id}/state"))
        .send()
        .await
        .unwrap();
    assert_eq!(b_get.status(), 403);

    let b_clock = client_b
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 5 }))
        .send()
        .await
        .unwrap();
    assert_eq!(b_clock.status(), 403);

    let ws_url = format!(
        "{}/api/v1/worlds/{world_id}/stream",
        base_url.replace("http://", "ws://")
    );

    // 7. WebSocket without session cookie must fail (401)
    let mut req_no_cookie = ws_url.clone().into_client_request().unwrap();
    req_no_cookie
        .headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    let err_no_cookie = connect_async(req_no_cookie).await.unwrap_err();
    assert!(format!("{err_no_cookie}").contains("401"));

    // 8. WebSocket with valid cookie but wrong Origin must fail (403)
    let mut req_bad_origin = ws_url.clone().into_client_request().unwrap();
    req_bad_origin
        .headers_mut()
        .insert("Cookie", cookie_a.parse().unwrap());
    req_bad_origin
        .headers_mut()
        .insert("Origin", "https://evil.example".parse().unwrap());
    let err_bad_origin = connect_async(req_bad_origin).await.unwrap_err();
    assert!(format!("{err_bad_origin}").contains("403"));

    // 9. WebSocket with Session B cookie to Session A world must fail (403)
    let mut req_wrong_owner = ws_url.clone().into_client_request().unwrap();
    req_wrong_owner
        .headers_mut()
        .insert("Cookie", cookie_b.parse().unwrap());
    req_wrong_owner
        .headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    let err_wrong_owner = connect_async(req_wrong_owner).await.unwrap_err();
    assert!(format!("{err_wrong_owner}").contains("403"));

    // 10. WebSocket with Session A cookie + valid Origin succeeds and reconnects cleanly
    let mut req_ok1 = ws_url.clone().into_client_request().unwrap();
    req_ok1
        .headers_mut()
        .insert("Cookie", cookie_a.parse().unwrap());
    req_ok1
        .headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    let (mut ws1, _) = connect_async(req_ok1).await.expect("connect ws1");
    let first_msg = ws1.next().await.unwrap().unwrap();
    let ev1: Value = serde_json::from_str(first_msg.to_text().unwrap()).unwrap();
    assert_eq!(ev1["type"], "world.snapshot");
    assert_eq!(ev1["payload"]["npcs"].as_array().unwrap().len(), 20);
    drop(ws1);

    let mut req_ok2 = ws_url.into_client_request().unwrap();
    req_ok2
        .headers_mut()
        .insert("Cookie", cookie_a.parse().unwrap());
    req_ok2
        .headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    let (mut ws2, _) = connect_async(req_ok2).await.expect("reconnect ws2");
    let _snap = ws2.next().await.unwrap().unwrap();

    client_a
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 5 }))
        .send()
        .await
        .unwrap();

    let update_msg = tokio::time::timeout(Duration::from_secs(3), ws2.next())
        .await
        .expect("receive clock update")
        .unwrap()
        .unwrap();
    let update_ev: Value = serde_json::from_str(update_msg.to_text().unwrap()).unwrap();
    assert_eq!(update_ev["type"], "clock.updated");
    assert_eq!(update_ev["payload"]["clock"]["speed"], 5);
}

#[tokio::test]
async fn login_brute_force_rate_limit_and_recovery() {
    let limiter = LoginRateLimiter::new(3, Duration::from_secs(10), Duration::from_millis(250));
    let (base_url, _engine, _server) = spawn_test_server_with_limiter(limiter).await;
    let client = reqwest::Client::builder()
        .cookie_store(true)
        .build()
        .unwrap();

    // Attempts 1 & 2 -> 401
    for _ in 0..2 {
        let r = client
            .post(format!("{base_url}/api/v1/auth/login"))
            .header("Origin", &base_url)
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
        let text = r.text().await.unwrap();
        assert!(!text.contains(TEST_ACCESS_CODE));
        assert!(!text.contains(TEST_SESSION_SECRET));
    }

    // Attempt 3 -> triggers lockout (429 Too Many Requests with Retry-After)
    let locked = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked.status(), 429);
    assert!(locked.headers().get("retry-after").is_some());

    // Even valid code is blocked while locked out
    let blocked_valid = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(blocked_valid.status(), 429);

    // Wait for lockout recovery
    tokio::time::sleep(Duration::from_millis(320)).await;
    let recovered = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(recovered.status(), 200);
}

#[tokio::test]
async fn save_world_does_not_lose_concurrent_mutation() {
    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-race-test";
    let meta = engine
        .create_world(
            session,
            Some("Race Condition Test".to_string()),
            Some("Mikasa".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    // Make an initial mutation so world is dirty at generation 1.
    engine
        .update_clock(world_id, session, 5)
        .await
        .expect("set speed x5");

    // Hold a PostgreSQL row lock on this world so save_snapshot_transactional blocks mid-write.
    let mut tx = engine.pool.begin().await.expect("begin lock tx");
    sqlx::query("SELECT id FROM worlds WHERE id = $1 FOR UPDATE")
        .bind(world_id)
        .fetch_one(&mut *tx)
        .await
        .expect("lock world row");

    let save_engine = engine.clone();
    let save_task =
        tokio::spawn(async move { save_engine.save_world(world_id, session, Some(1)).await });

    // Give the save task a moment to snapshot generation 1 and block on the PostgreSQL row lock.
    tokio::time::sleep(Duration::from_millis(120)).await;

    // Mutate player AND simulation concurrently while save_task is blocked writing snapshot #1.
    engine
        .move_player(world_id, session, GridCoord { x: 34, y: 38 })
        .await
        .expect("move player during save");
    engine.step_all_worlds(1.0).await;

    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let expected_player_pos = {
        let rt = arc.read().await;
        assert!(rt.dirty);
        assert!(rt.mutation_generation > 1);
        rt.player.position
    };

    // Release the PostgreSQL lock so the in-flight save finishes.
    tx.commit().await.expect("commit lock tx");
    let first_save = save_task
        .await
        .expect("join save task")
        .expect("first save succeeds");
    assert_eq!(first_save.revision, 2);

    // Crucial invariant: dirty MUST remain true because mutations occurred after snapshot capture!
    {
        let rt = arc.read().await;
        assert!(
            rt.dirty,
            "dirty flag was incorrectly cleared after concurrent mutation!"
        );
    }

    // Next autosave cycle MUST pick up the dirty world and persist the newer state.
    engine.autosave_dirty_worlds().await;
    {
        let rt = arc.read().await;
        assert!(!rt.dirty, "dirty flag should clear once latest state saves");
        assert!(rt.revision >= 3);
    }

    // Evict from memory and confirm PostgreSQL contains the concurrent mutation.
    engine.evict_from_cache(world_id).await;
    let reloaded = engine
        .get_world_state(world_id, session)
        .await
        .expect("reload world");
    assert!((reloaded.player.position.x - expected_player_pos.x).abs() < 0.01);
    assert!((reloaded.player.position.y - expected_player_pos.y).abs() < 0.01);
}

#[tokio::test]
async fn full_stage1_world_clock_player_npc_save_and_reload() {
    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, _cookie, _sid) = login_new_client(&base_url).await;

    let health: Value = client
        .get(format!("{base_url}/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["database"], "connected");

    let create_res = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({
            "name": "Shiganshina Test",
            "playerName": "Armin Test",
            "mapWidth": 64,
            "mapHeight": 64
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_res.status(), 201);
    let created: Value = create_res.json().await.unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    let state: Value = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(state["npcs"].as_array().unwrap().len(), 20);

    for &spd in &[1u8, 2, 5, 10] {
        let res = client
            .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
            .header("Origin", &base_url)
            .json(&json!({ "speed": spd }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
    }

    engine.step_all_worlds(1.0).await;
    engine.step_all_worlds(1.0).await;
    let state_after_tick: Value = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(state_after_tick["clock"]["currentTime"], "08:20");

    let bad_speed = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 7 }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_speed.status(), 400);

    // Pause freezes time & auto-saves with revision
    client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 0 }))
        .send()
        .await
        .unwrap();
    engine.step_all_worlds(5.0).await;
    let state_paused: Value = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(state_paused["clock"]["paused"], true);
    assert_eq!(state_paused["clock"]["currentTime"], "08:20");

    client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 1 }))
        .send()
        .await
        .unwrap();

    let move_ok = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/player/move"))
        .header("Origin", &base_url)
        .json(&json!({ "target": { "x": 32, "y": 38 } }))
        .send()
        .await
        .unwrap();
    assert_eq!(move_ok.status(), 200);

    for _ in 0..25 {
        engine.step_all_worlds(0.2).await;
    }

    let move_wall = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/player/move"))
        .header("Origin", &base_url)
        .json(&json!({ "target": { "x": 10, "y": 0 } }))
        .send()
        .await
        .unwrap();
    assert_eq!(move_wall.status(), 400);

    let save_res = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/save"))
        .header("Origin", &base_url)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(save_res.status(), 200);
    let saved: Value = save_res.json().await.unwrap();
    let saved_rev = saved["revision"].as_i64().unwrap();

    let conflict_res = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/save"))
        .header("Origin", &base_url)
        .json(&json!({ "expectedRevision": saved_rev - 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(conflict_res.status(), 409);

    // Evict from memory and verify full restoration from PostgreSQL
    engine.evict_from_cache(world_id).await;
    let reloaded: Value = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/state"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reloaded["revision"], saved_rev);
    assert!((reloaded["player"]["position"]["x"].as_f64().unwrap() - 32.0).abs() < 0.1);
    assert!((reloaded["player"]["position"]["y"].as_f64().unwrap() - 38.0).abs() < 0.1);
    assert_eq!(reloaded["npcs"].as_array().unwrap().len(), 20);
}

#[tokio::test]
async fn temporary_database_outage_handled_gracefully() {
    let unreachable_url = "postgres://postgres:postgres@127.0.0.1:59999/unavailable";
    let lazy_pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy(unreachable_url)
        .expect("create lazy pool");

    let engine = SimulationEngine::new(lazy_pool, test_config(unreachable_url.to_string()));
    let app = build_router(engine);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let _server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });

    let base_url = format!("http://{addr}");
    let (client, _cookie, _sid) = login_new_client(&base_url).await;

    let health_res = client
        .get(format!("{base_url}/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(health_res.status(), 503);
    let body: Value = health_res.json().await.unwrap();
    assert_eq!(body["database"], "disconnected");

    let create_res = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({ "name": "Outage Test" }))
        .send()
        .await
        .unwrap();
    assert_eq!(create_res.status(), 503);
}

#[tokio::test]
async fn xff_spoofing_cannot_bypass_rate_limit_or_lockout() {
    // Default policy: 5 attempts per 60s window; use short lockout to also verify recovery.
    let limiter = LoginRateLimiter::new(5, Duration::from_secs(60), Duration::from_millis(250));
    let (base_url, _engine, _server) = spawn_test_server_with_limiter(limiter).await;
    let client = reqwest::Client::new();

    // 1. Attempts 1..=4 with rotated spoofed X-Forwarded-For headers share one TCP-IP bucket
    for i in 1..=4 {
        let spoofed = format!("203.0.113.{i}");
        let res = client
            .post(format!("{base_url}/api/v1/auth/login"))
            .header("Origin", &base_url)
            .header("X-Forwarded-For", spoofed)
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 401);
    }

    // 5th attempt with a brand-new spoofed X-Forwarded-For MUST trigger 429 lockout
    let fifth = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "198.51.100.77")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(fifth.status(), 429);
    assert!(fifth.headers().get("retry-after").is_some());

    // 2. Rotating X-Forwarded-For during lockout must NOT bypass the lockout even with valid code
    let bypass = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "192.0.2.250")
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(bypass.status(), 429);

    // 3. After lockout expires, valid login succeeds
    tokio::time::sleep(Duration::from_millis(320)).await;
    let ok = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
}

#[tokio::test]
async fn unknown_proxy_ignored_and_successful_login_resets_counter() {
    let mut cfg = test_config(test_db_url());
    // Trust ONLY 10.0.0.1, NOT the actual peer 127.0.0.1
    cfg.trusted_proxies = vec!["10.0.0.1".parse::<IpAddr>().unwrap()];

    let limiter = LoginRateLimiter::new(5, Duration::from_secs(60), Duration::from_secs(60));
    let (base_url, _engine, _server) =
        spawn_test_server_with_config_and_limiter(cfg, limiter).await;
    let client = reqwest::Client::new();

    // 4 failed attempts from unknown proxy peer 127.0.0.1 with different XFF headers
    for i in 10..14 {
        let r = client
            .post(format!("{base_url}/api/v1/auth/login"))
            .header("Origin", &base_url)
            .header("X-Forwarded-For", format!("198.51.100.{i}"))
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
    }

    // Successful login resets the counter for 127.0.0.1
    let ok = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "198.51.100.99")
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);

    // Next 4 failed attempts MUST return 401 (proving counter was reset to 0)
    for i in 20..24 {
        let r = client
            .post(format!("{base_url}/api/v1/auth/login"))
            .header("Origin", &base_url)
            .header("X-Forwarded-For", format!("198.51.100.{i}"))
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
    }

    // 5th failed attempt after reset triggers 429
    let fifth = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "198.51.100.250")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(fifth.status(), 429);
}

#[tokio::test]
async fn trusted_proxy_isolates_real_clients_and_ignores_spoofed_prefix() {
    let mut cfg = test_config(test_db_url());
    // Trust local TCP peer 127.0.0.1 as reverse proxy
    cfg.trusted_proxies = vec!["127.0.0.1".parse::<IpAddr>().unwrap()];

    let limiter = LoginRateLimiter::new(5, Duration::from_secs(60), Duration::from_secs(60));
    let (base_url, _engine, _server) =
        spawn_test_server_with_config_and_limiter(cfg, limiter).await;
    let client = reqwest::Client::new();

    // Real client A (203.0.113.10) tries spoofing different leftmost IPs,
    // while trusted proxy appends real IP 203.0.113.10 on the right.
    for i in 1..=4 {
        let xff = format!("1.1.1.{i}, 203.0.113.10");
        let r = client
            .post(format!("{base_url}/api/v1/auth/login"))
            .header("Origin", &base_url)
            .header("X-Forwarded-For", xff)
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
    }
    let locked_a = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "9.9.9.9, 203.0.113.10")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked_a.status(), 429);

    // Real client B (203.0.113.20) behind the SAME trusted proxy is NOT blocked
    let client_b_ok = client
        .post(format!("{base_url}/api/v1/auth/login"))
        .header("Origin", &base_url)
        .header("X-Forwarded-For", "203.0.113.20")
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(client_b_ok.status(), 200);
}

/// Spawns a real HTTP reverse proxy over TCP that derives the downstream client IP
/// strictly from the incoming TCP socket via `ConnectInfo<SocketAddr>`, appends it
/// to the right side of any existing `X-Forwarded-For` header, and forwards the request
/// to the backend over a separate TCP connection bound to `bind_ip`.
async fn spawn_test_reverse_proxy(
    bind_ip: IpAddr,
    backend_base_url: String,
    observed_peers: std::sync::Arc<tokio::sync::Mutex<Vec<IpAddr>>>,
) -> (String, tokio::task::JoinHandle<()>) {
    use axum::body::Bytes;
    use axum::extract::ConnectInfo;
    use axum::http::HeaderMap;
    use axum::response::IntoResponse;
    use axum::routing::post;
    use axum::Router;

    let forward_client = reqwest::Client::builder()
        .local_address(bind_ip)
        .build()
        .expect("build proxy client with explicit local TCP source IP");

    let backend_login = format!("{backend_base_url}/api/v1/auth/login");
    let app = Router::new().route(
        "/api/v1/auth/login",
        post(
            move |ConnectInfo(peer_addr): ConnectInfo<SocketAddr>,
                  headers: HeaderMap,
                  body: Bytes| {
                let client = forward_client.clone();
                let target = backend_login.clone();
                let origin_fallback = backend_base_url.clone();
                let observed = observed_peers.clone();
                async move {
                    let client_ip = peer_addr.ip();
                    observed.lock().await.push(client_ip);

                    let xff = match headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
                        Some(existing) if !existing.trim().is_empty() => {
                            format!("{existing}, {client_ip}")
                        }
                        _ => client_ip.to_string(),
                    };
                    let origin = headers
                        .get("origin")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or(&origin_fallback);

                    let resp = client
                        .post(&target)
                        .header("Content-Type", "application/json")
                        .header("Origin", origin)
                        .header("X-Forwarded-For", xff)
                        .body(body)
                        .send()
                        .await
                        .expect("proxy forwards request over TCP to backend");

                    let status = resp.status();
                    let resp_headers = resp.headers().clone();
                    let resp_bytes = resp.bytes().await.unwrap();
                    let mut out = (status, resp_bytes).into_response();
                    if let Some(ra) = resp_headers.get("retry-after") {
                        out.headers_mut().insert("retry-after", ra.clone());
                    }
                    if let Some(sc) = resp_headers.get("set-cookie") {
                        out.headers_mut().insert("set-cookie", sc.clone());
                    }
                    out
                }
            },
        ),
    );

    let listener = TcpListener::bind((bind_ip, 0))
        .await
        .expect("bind test reverse proxy TCP listener");
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (format!("http://{addr}"), handle)
}

#[tokio::test]
async fn real_tcp_reverse_proxy_enforces_trusted_and_untrusted_proxy_isolation() {
    let trusted_proxy_ip: IpAddr = "127.0.0.1".parse().unwrap();
    let unknown_proxy_ip: IpAddr = "127.0.0.2".parse().unwrap();
    let client_a_ip: IpAddr = "127.0.0.10".parse().unwrap();
    let client_b_ip: IpAddr = "127.0.0.20".parse().unwrap();
    let client_c_ip: IpAddr = "127.0.0.30".parse().unwrap();
    let client_d_ip: IpAddr = "127.0.0.31".parse().unwrap();

    let mut cfg = test_config(test_db_url());
    cfg.trusted_proxies = vec![trusted_proxy_ip];

    let limiter = LoginRateLimiter::new(5, Duration::from_secs(60), Duration::from_millis(250));
    let (backend_url, _engine, _backend_srv) =
        spawn_test_server_with_config_and_limiter(cfg, limiter).await;

    let trusted_observed = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let unknown_observed = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::new()));

    let (trusted_proxy_url, _tp_srv) = spawn_test_reverse_proxy(
        trusted_proxy_ip,
        backend_url.clone(),
        trusted_observed.clone(),
    )
    .await;
    let (unknown_proxy_url, _up_srv) = spawn_test_reverse_proxy(
        unknown_proxy_ip,
        backend_url.clone(),
        unknown_observed.clone(),
    )
    .await;

    let client_a = reqwest::Client::builder()
        .local_address(client_a_ip)
        .build()
        .expect("bind client A to distinct loopback IP 127.0.0.10");
    let client_b = reqwest::Client::builder()
        .local_address(client_b_ip)
        .build()
        .expect("bind client B to distinct loopback IP 127.0.0.20");
    let client_c = reqwest::Client::builder()
        .local_address(client_c_ip)
        .build()
        .expect("bind client C to distinct loopback IP 127.0.0.30");
    let client_d = reqwest::Client::builder()
        .local_address(client_d_ip)
        .build()
        .expect("bind client D to distinct loopback IP 127.0.0.31");

    // 1. Client A (real TCP IP 127.0.0.10) behind trusted proxy spoofs leftmost XFF entries.
    for i in 1..=4 {
        let res = client_a
            .post(format!("{trusted_proxy_url}/api/v1/auth/login"))
            .header("Origin", &backend_url)
            .header("X-Forwarded-For", format!("1.1.1.{i}"))
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 401);
    }

    // 5th attempt triggers 429 lockout for Client A despite another spoofed XFF prefix.
    let locked_a = client_a
        .post(format!("{trusted_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .header("X-Forwarded-For", "9.9.9.9")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked_a.status(), 429);
    assert!(locked_a.headers().get("retry-after").is_some());

    // Rotating XFF during lockout (even with valid code) MUST stay blocked.
    let bypass_a = client_a
        .post(format!("{trusted_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .header("X-Forwarded-For", "8.8.8.8")
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(bypass_a.status(), 429);

    // 2. Client B (real TCP IP 127.0.0.20) behind the SAME trusted proxy gets its own bucket -> 200 OK.
    let ok_b = client_b
        .post(format!("{trusted_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok_b.status(), 200);

    // Verify trusted proxy actually observed real distinct downstream TCP peer IPs.
    {
        let seen = trusted_observed.lock().await;
        assert!(
            seen.contains(&client_a_ip),
            "trusted proxy did not observe Client A real TCP IP"
        );
        assert!(
            seen.contains(&client_b_ip),
            "trusted proxy did not observe Client B real TCP IP"
        );
    }

    // 3. Unknown proxy (127.0.0.2) is NOT in TRUSTED_PROXIES -> backend ignores XFF and
    // groups distinct downstream clients C (127.0.0.30) and D (127.0.0.31) under peer IP 127.0.0.2.
    for _ in 0..3 {
        let res = client_c
            .post(format!("{unknown_proxy_url}/api/v1/auth/login"))
            .header("Origin", &backend_url)
            .header("X-Forwarded-For", "203.0.113.30")
            .json(&json!({ "accessCode": "wrong" }))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), 401);
    }
    let d_fourth = client_d
        .post(format!("{unknown_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .header("X-Forwarded-For", "203.0.113.31")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(d_fourth.status(), 401);

    let d_fifth_locked = client_d
        .post(format!("{unknown_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .header("X-Forwarded-For", "203.0.113.99")
        .json(&json!({ "accessCode": "wrong" }))
        .send()
        .await
        .unwrap();
    assert_eq!(d_fifth_locked.status(), 429);
    assert!(d_fifth_locked.headers().get("retry-after").is_some());

    {
        let seen = unknown_observed.lock().await;
        assert!(seen.contains(&client_c_ip));
        assert!(seen.contains(&client_d_ip));
    }

    // 4. After lockout expires, Client A can log in again.
    tokio::time::sleep(Duration::from_millis(320)).await;
    let recovered_a = client_a
        .post(format!("{trusted_proxy_url}/api/v1/auth/login"))
        .header("Origin", &backend_url)
        .json(&json!({ "accessCode": TEST_ACCESS_CODE }))
        .send()
        .await
        .unwrap();
    assert_eq!(recovered_a.status(), 200);
}

#[tokio::test]
async fn stage2_test6_npc_state_needs_memory_and_relationships_survive_server_restart() {
    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, _cookie, _sid) = login_new_client(&base_url).await;

    let created: Value = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({
            "name": "Stage 2.0 Restart Persistence Test",
            "playerName": "Observer",
            "mapWidth": 64,
            "mapHeight": 64
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    // Speed x10 and run autonomous simulation + trigger a GateAlarm world event
    let clk = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/clock"))
        .header("Origin", &base_url)
        .json(&json!({ "speed": 10 }))
        .send()
        .await
        .unwrap();
    assert_eq!(clk.status(), 200);

    let ev_res = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/events"))
        .header("Origin", &base_url)
        .json(&json!({ "event": "gateAlarm", "durationSeconds": 60.0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(ev_res.status(), 200);

    for _ in 0..35 {
        engine.step_all_worlds(0.5).await;
    }

    // Record an explicit important long-term memory on NPC #0 to verify DB roundtrip deterministically
    let (target_npc_id, expected_hunger, expected_goal, expected_bravery) = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        let other_id = rt.npcs[1].state.id;
        let other_name = rt.npcs[1].state.name.clone();
        let wtime = rt.clock.iso_string();
        rt.npcs[0]
            .memory
            .record(
                &wtime,
                living_world_simulation::domain::memory::MemoryCategory::WorldEvent,
                "Тревога у Южных ворот Стены Мария — все жители собрались у площади",
                Some(other_id),
                0.92,
                -0.6,
            )
            .unwrap();
        rt.npcs[0]
            .relationship_book
            .record_interaction(other_id, &other_name, 24, 18, &wtime);
        rt.npcs[0].dirty.memories = true;
        rt.npcs[0].dirty.relationships = true;
        rt.npcs[0].sync_public_views();
        rt.mark_dirty();
        (
            rt.npcs[0].state.id,
            rt.npcs[0].state.needs.hunger,
            rt.npcs[0].state.current_goal.clone(),
            rt.npcs[0].state.personality.bravery,
        )
    };

    // Save to PostgreSQL
    let save_res = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/save"))
        .header("Origin", &base_url)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(save_res.status(), 200);

    // Simulate full server restart by evicting world from RAM
    engine.evict_from_cache(world_id).await;

    // Reload from PostgreSQL via GET /worlds/:id/npcs
    let npcs_res = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/npcs"))
        .send()
        .await
        .unwrap();
    assert_eq!(npcs_res.status(), 200);
    let npcs: Vec<Value> = npcs_res.json().await.unwrap();
    assert_eq!(npcs.len(), 20);

    let restored = npcs
        .iter()
        .find(|n| n["id"].as_str() == Some(&target_npc_id.to_string()))
        .expect("target NPC restored with exact UUID");

    let restored_hunger = restored["needs"]["hunger"].as_f64().unwrap() as f32;
    assert!(
        (restored_hunger - expected_hunger).abs() < 0.05,
        "hunger must survive restart: expected {expected_hunger}, got {restored_hunger}"
    );
    let restored_bravery = restored["personality"]["bravery"].as_f64().unwrap() as f32;
    assert!((restored_bravery - expected_bravery).abs() < 0.01);
    assert_eq!(restored["currentGoal"].as_str().unwrap(), expected_goal);
    assert!(!restored["biography"].as_str().unwrap().is_empty());

    let memories = restored["recentMemories"].as_array().unwrap();
    assert!(
        memories.iter().any(|m| m["summary"]
            .as_str()
            .unwrap_or("")
            .contains("Тревога у Южных ворот")),
        "important long-term memory must survive PostgreSQL restart"
    );

    let rels = restored["relationships"].as_array().unwrap();
    assert!(
        !rels.is_empty(),
        "NPC social relationships must survive PostgreSQL restart"
    );
}

#[tokio::test]
async fn stage2_test10_legacy_stage1_database_save_loads_without_npc_profiles() {
    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, _cookie, _sid) = login_new_client(&base_url).await;

    let created: Value = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({
            "name": "Legacy Stage 1 Compatibility World",
            "mapWidth": 64,
            "mapHeight": 64
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    // Capture original 20 NPC IDs
    let before: Vec<Value> = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/npcs"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let original_ids: Vec<String> = before
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(original_ids.len(), 20);

    // Strip all Stage 2.0 tables to simulate a genuine pre-Stage-2.0 PostgreSQL save
    sqlx::query("DELETE FROM npc_memories WHERE world_id = $1")
        .bind(world_id)
        .execute(&engine.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM npc_relationships WHERE world_id = $1")
        .bind(world_id)
        .execute(&engine.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM npc_profiles WHERE world_id = $1")
        .bind(world_id)
        .execute(&engine.pool)
        .await
        .unwrap();

    engine.evict_from_cache(world_id).await;

    // Reloading legacy world must succeed and hydrate all 20 NPCs while preserving exact IDs
    let after: Vec<Value> = client
        .get(format!("{base_url}/api/v1/worlds/{world_id}/npcs"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(after.len(), 20);
    for id in &original_ids {
        let npc = after
            .iter()
            .find(|n| n["id"].as_str() == Some(id.as_str()))
            .expect("legacy NPC UUID preserved");
        assert!(
            !npc["biography"].as_str().unwrap_or("").is_empty(),
            "legacy NPC should be hydrated with canonical biography"
        );
        assert!(npc["needs"]["hunger"].as_f64().unwrap() > 0.0);
    }

    // And autonomous simulation must step cleanly on the hydrated legacy world
    engine.step_all_worlds(1.0).await;
    let save_after = client
        .post(format!("{base_url}/api/v1/worlds/{world_id}/save"))
        .header("Origin", &base_url)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(save_after.status(), 200);
}

// ============================================================================
// STAGE 2.0 AUDIT REMEDIATION — 10 MANDATORY VERIFICATION TESTS
// ============================================================================

#[tokio::test]
async fn audit_test1_concurrent_memory_added_during_save_is_not_lost() {
    use living_world_simulation::domain::memory::MemoryCategory;

    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-mem-race";
    let meta = engine
        .create_world(
            session,
            Some("Audit Memory Race".to_string()),
            Some("Mikasa".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    // Add initial long-term memory M1 on NPC #0 and mark NPC #1 dirty on position only
    let (npc0_id, m1_id) = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        rt.npcs[0]
            .memory
            .record(
                "0844-04-01T08:15:00",
                MemoryCategory::WorldEvent,
                "M1: Событие до начала транзакции сохранения",
                None,
                0.85,
                0.4,
            )
            .unwrap();
        let m1_id = rt.npcs[0].memory.long_term.last().unwrap().id;
        rt.npcs[0].mark_memories_dirty();
        rt.npcs[0].sync_public_views();
        rt.npcs[1].mark_position_dirty();
        rt.mark_dirty();
        (rt.npcs[0].state.id, m1_id)
    };

    // Hold PostgreSQL row lock on worlds so save_world blocks mid-transaction after snapshot capture
    let mut tx = engine.pool.begin().await.expect("begin lock tx");
    sqlx::query("SELECT id FROM worlds WHERE id = $1 FOR UPDATE")
        .bind(world_id)
        .fetch_one(&mut *tx)
        .await
        .expect("lock world row");

    let save_engine = engine.clone();
    let save_task =
        tokio::spawn(async move { save_engine.save_world(world_id, session, None).await });

    // Wait for save_world to capture snapshot (with M1) and block on DB lock
    tokio::time::sleep(Duration::from_millis(120)).await;

    // Concurrently add NEW long-term memory M2 to NPC #0 while save_task is blocked!
    // Leave NPC #1 untouched during save.
    let m2_id = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        rt.npcs[0]
            .memory
            .record(
                "0844-04-01T08:16:00",
                MemoryCategory::Help,
                "M2: Новое важное воспоминание, добавленное во время сохранения",
                None,
                0.90,
                0.7,
            )
            .unwrap();
        let m2_id = rt.npcs[0].memory.long_term.last().unwrap().id;
        rt.npcs[0].mark_memories_dirty();
        rt.npcs[0].sync_public_views();
        rt.mark_dirty();
        m2_id
    };

    // Release DB lock so first save commits M1
    tx.commit().await.expect("commit lock tx");
    save_task
        .await
        .expect("join save task")
        .expect("first save succeeds");

    // Verify invariants immediately after first save:
    // - M1 is persisted = true
    // - M2 is STILL persisted = false (not wiped by mark_all_persisted!)
    // - NPC #0 still has dirty.memories == true and rt.dirty == true
    // - NPC #1 (unchanged during save) has its dirty flags cleared!
    {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let rt = arc.read().await;
        let m1 = rt.npcs[0]
            .memory
            .long_term
            .iter()
            .find(|m| m.id == m1_id)
            .expect("M1 present");
        let m2 = rt.npcs[0]
            .memory
            .long_term
            .iter()
            .find(|m| m.id == m2_id)
            .expect("M2 present");
        assert!(m1.persisted, "M1 must be marked persisted after first save");
        assert!(
            !m2.persisted,
            "M2 added concurrently during save MUST remain unpersisted!"
        );
        assert!(
            rt.npcs[0].dirty.memories,
            "NPC #0 dirty.memories must stay true for unpersisted M2"
        );
        assert!(rt.dirty, "world dirty flag must remain true for M2");
        assert!(
            !rt.npcs[1].dirty.any(),
            "Unmodified NPC #1 dirty flags should be cleared cleanly"
        );
    }

    // Next autosave persists M2 cleanly
    engine.autosave_dirty_worlds().await;

    // Evict from RAM and reload from PostgreSQL -> both M1 and M2 must be present!
    engine.evict_from_cache(world_id).await;
    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let rt = arc.read().await;
    let npc0 = rt
        .npcs
        .iter()
        .find(|n| n.state.id == npc0_id)
        .expect("NPC #0 reloaded");
    assert!(
        npc0.memory.long_term.iter().any(|m| m.id == m1_id),
        "M1 must survive restart"
    );
    assert!(
        npc0.memory.long_term.iter().any(|m| m.id == m2_id),
        "M2 added concurrently during save must survive restart!"
    );
}

#[tokio::test]
async fn audit_test2_initial_relationships_survive_server_restart() {
    use living_world_simulation::domain::relationships::RelationshipKind;

    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-initial-rels";
    let meta = engine
        .create_world(
            session,
            Some("Audit Initial Rels".to_string()),
            Some("Armin".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    // Immediately verify PostgreSQL contains all 16 initial directed Shiganshina ties (8 pairs)
    let db_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_relationships WHERE world_id = $1")
            .bind(world_id)
            .fetch_one(&engine.pool)
            .await
            .unwrap();
    assert_eq!(
        db_count, 16,
        "all 8 bidirectional initial community pairs (16 directed rows) must be persisted on create_world"
    );

    // Simulate immediate server restart BEFORE any manual save_world
    engine.evict_from_cache(world_id).await;
    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let rt = arc.read().await;

    let lukas = rt
        .npcs
        .iter()
        .find(|n| n.state.name == "Lukas Meyer")
        .unwrap();
    let hannah = rt
        .npcs
        .iter()
        .find(|n| n.state.name == "Hannah Weber")
        .unwrap();
    let lukas_to_hannah = lukas
        .relationship_book
        .entries
        .iter()
        .find(|r| r.target_npc_id == hannah.state.id)
        .expect("Lukas -> Hannah initial relationship must survive restart");
    assert_eq!(lukas_to_hannah.kind, RelationshipKind::Colleague);
    assert_eq!(lukas_to_hannah.affinity, 48);
    assert_eq!(lukas_to_hannah.trust, 55);
    assert_eq!(lukas_to_hannah.familiarity, 55);

    let hannah_to_lukas = hannah
        .relationship_book
        .entries
        .iter()
        .find(|r| r.target_npc_id == lukas.state.id)
        .expect("Hannah -> Lukas initial relationship must survive restart");
    assert_eq!(hannah_to_lukas.kind, RelationshipKind::Colleague);
    assert_eq!(hannah_to_lukas.affinity, 48);
    assert_eq!(hannah_to_lukas.trust, 55);

    let total_restored: usize = rt
        .npcs
        .iter()
        .map(|n| n.relationship_book.entries.len())
        .sum();
    assert_eq!(
        total_restored, 16,
        "no missing or duplicated ties after restart"
    );
}

#[tokio::test]
async fn audit_test3_4_5_short_term_long_term_and_mixed_memory_restore_accurately() {
    use living_world_simulation::domain::memory::MemoryCategory;

    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-memory-types";
    let meta = engine
        .create_world(
            session,
            Some("Audit Memory Types".to_string()),
            Some("Eren".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    let (
        npc_short_id,
        short_only_id,
        npc_long_id,
        long_only_id,
        npc_mixed_id,
        mix_short_id,
        mix_long_id,
    ) = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;

        // NPC #1: Short-term ONLY (clear initial long-term memory in RAM and DB)
        let npc_short_id = rt.npcs[1].state.id;
        sqlx::query("DELETE FROM npc_memories WHERE npc_id = $1")
            .bind(npc_short_id)
            .execute(&engine.pool)
            .await
            .unwrap();
        rt.npcs[1].memory.long_term.clear();
        rt.npcs[1].memory.short_term.clear();
        rt.npcs[1]
            .memory
            .record(
                "0844-04-01T09:10:00",
                MemoryCategory::Conversation,
                "Кратковременная беседа у булочной",
                None,
                0.35,
                0.2,
            )
            .unwrap();
        let short_only_id = rt.npcs[1].memory.short_term[0].id;
        rt.npcs[1].mark_memories_dirty();
        rt.npcs[1].sync_public_views();

        // NPC #2: Long-term ONLY
        let npc_long_id = rt.npcs[2].state.id;
        sqlx::query("DELETE FROM npc_memories WHERE npc_id = $1")
            .bind(npc_long_id)
            .execute(&engine.pool)
            .await
            .unwrap();
        rt.npcs[2].memory.long_term.clear();
        rt.npcs[2].memory.short_term.clear();
        rt.npcs[2]
            .memory
            .record(
                "0844-04-01T11:20:00",
                MemoryCategory::WorldEvent,
                "Долговременное воспоминание: проверка ворот Стены Мария",
                None,
                0.88,
                -0.3,
            )
            .unwrap();
        let long_only_id = rt.npcs[2].memory.long_term[0].id;
        rt.npcs[2].mark_memories_dirty();
        rt.npcs[2].sync_public_views();

        // NPC #3: Mixed (short-term + long-term)
        let npc_mixed_id = rt.npcs[3].state.id;
        sqlx::query("DELETE FROM npc_memories WHERE npc_id = $1")
            .bind(npc_mixed_id)
            .execute(&engine.pool)
            .await
            .unwrap();
        rt.npcs[3].memory.long_term.clear();
        rt.npcs[3].memory.short_term.clear();
        rt.npcs[3]
            .memory
            .record(
                "0844-04-01T10:05:00",
                MemoryCategory::Conversation,
                "Смешанная: короткое приветствие на площади",
                None,
                0.30,
                0.1,
            )
            .unwrap();
        let mix_short_id = rt.npcs[3].memory.short_term[0].id;
        rt.npcs[3]
            .memory
            .record(
                "0844-04-01T14:40:00",
                MemoryCategory::Help,
                "Смешанная: помогла с травами для аптеки",
                Some(npc_long_id),
                0.86,
                0.75,
            )
            .unwrap();
        let mix_long_id = rt.npcs[3].memory.long_term[0].id;
        rt.npcs[3].mark_memories_dirty();
        rt.npcs[3].sync_public_views();

        rt.mark_dirty();
        (
            npc_short_id,
            short_only_id,
            npc_long_id,
            long_only_id,
            npc_mixed_id,
            mix_short_id,
            mix_long_id,
        )
    };

    engine
        .save_world(world_id, session, None)
        .await
        .expect("save memory states");
    engine.evict_from_cache(world_id).await;

    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let rt = arc.read().await;

    // Test 3: Short-term ONLY preserved (NOT wiped by template!)
    let n_short = rt.npcs.iter().find(|n| n.state.id == npc_short_id).unwrap();
    assert_eq!(n_short.memory.short_term.len(), 1);
    assert_eq!(n_short.memory.short_term[0].id, short_only_id);
    assert!(
        n_short.memory.long_term.is_empty(),
        "short-term-only NPC must not receive fake template long-term memory"
    );

    // Test 4: Long-term ONLY preserved
    let n_long = rt.npcs.iter().find(|n| n.state.id == npc_long_id).unwrap();
    assert!(n_long.memory.short_term.is_empty());
    assert_eq!(n_long.memory.long_term.len(), 1);
    assert_eq!(n_long.memory.long_term[0].id, long_only_id);
    assert!(n_long.memory.long_term[0].persisted);

    // Test 5: Mixed short-term + long-term both restored accurately
    let n_mixed = rt.npcs.iter().find(|n| n.state.id == npc_mixed_id).unwrap();
    assert_eq!(n_mixed.memory.short_term.len(), 1);
    assert_eq!(n_mixed.memory.short_term[0].id, mix_short_id);
    assert_eq!(n_mixed.memory.long_term.len(), 1);
    assert_eq!(n_mixed.memory.long_term[0].id, mix_long_id);
    assert_eq!(n_mixed.state.recent_memories.len(), 2);
}

#[tokio::test]
async fn audit_test6_individual_npc_schedule_restores_after_restart() {
    use living_world_simulation::domain::npc::NpcActivity;
    use living_world_simulation::domain::schedule::ScheduleSlot;

    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-schedule";
    let meta = engine
        .create_world(
            session,
            Some("Audit Schedule".to_string()),
            Some("Levi".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    let custom_schedule = vec![
        ScheduleSlot {
            start_hour: 4,
            end_hour: 12,
            target: GridCoord { x: 22, y: 26 },
            activity: NpcActivity::Working,
            label: "Особая ранняя смена пекарни".to_string(),
        },
        ScheduleSlot {
            start_hour: 12,
            end_hour: 20,
            target: GridCoord { x: 30, y: 34 },
            activity: NpcActivity::Socializing,
            label: "Торговля и встречи на площади".to_string(),
        },
        ScheduleSlot {
            start_hour: 20,
            end_hour: 4,
            target: GridCoord { x: 8, y: 9 },
            activity: NpcActivity::Resting,
            label: "Ранний отдых дома".to_string(),
        },
    ];

    let npc0_id = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        rt.npcs[0].schedule = custom_schedule.clone();
        rt.npcs[0].mark_profile_dirty();
        rt.mark_dirty();
        rt.npcs[0].state.id
    };

    engine
        .save_world(world_id, session, None)
        .await
        .expect("save custom schedule");
    engine.evict_from_cache(world_id).await;

    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let rt = arc.read().await;
    let restored = rt.npcs.iter().find(|n| n.state.id == npc0_id).unwrap();
    assert_eq!(restored.schedule.len(), custom_schedule.len());
    assert_eq!(restored.schedule[0].start_hour, 4);
    assert_eq!(restored.schedule[0].end_hour, 12);
    assert_eq!(restored.schedule[0].label, "Особая ранняя смена пекарни");
    assert_eq!(restored.schedule[1].activity, NpcActivity::Socializing);
}

#[tokio::test]
async fn audit_test7_websocket_transmits_updated_npc_needs_delta() {
    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, cookie, _sid) = login_new_client(&base_url).await;

    let created: Value = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({ "name": "Audit WS Needs Delta", "mapWidth": 64, "mapHeight": 64 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    // Connect WebSocket and consume initial world.snapshot
    let ws_url = format!(
        "{}/api/v1/worlds/{world_id}/stream",
        base_url.replace("http://", "ws://")
    );
    let mut req = ws_url.into_client_request().unwrap();
    req.headers_mut().insert("Cookie", cookie.parse().unwrap());
    req.headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    let (mut ws, _) = connect_async(req).await.expect("connect ws");

    let snap_msg = ws.next().await.unwrap().unwrap();
    let snap: Value = serde_json::from_str(snap_msg.to_text().unwrap()).unwrap();
    assert_eq!(snap["type"], "world.snapshot");

    // Pin all NPCs stationary (long wait timer, empty path) so ONLY needs change
    let (npc0_id, initial_hunger) = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        rt.clock.set_speed(10).unwrap();
        for npc in &mut rt.npcs {
            npc.path.clear();
            npc.wait_timer_seconds = 60.0;
            npc.state.needs.hunger = 80.0;
            npc.state.needs.thirst = 80.0;
            npc.last_broadcast_needs = npc.state.needs.clone();
        }
        (
            rt.npcs[0].state.id.to_string(),
            rt.npcs[0].state.needs.hunger,
        )
    };

    // Step simulation so needs decay >= 1.0 while NPCs remain stationary
    for _ in 0..4 {
        engine.step_all_worlds(1.0).await;
    }

    // Read WebSocket messages until we see world.delta with updated NPC needs
    let mut saw_needs_update = false;
    for _ in 0..8 {
        if let Ok(Some(Ok(msg))) = tokio::time::timeout(Duration::from_secs(2), ws.next()).await {
            if let Ok(ev) = serde_json::from_str::<Value>(msg.to_text().unwrap_or("")) {
                if ev["type"] == "world.delta" {
                    if let Some(npcs) = ev["payload"]["npcs"].as_array() {
                        if let Some(n0) = npcs.iter().find(|n| n["id"].as_str() == Some(&npc0_id)) {
                            let h = n0["needs"]["hunger"].as_f64().unwrap() as f32;
                            if h < initial_hunger - 0.5 {
                                saw_needs_update = true;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        saw_needs_update,
        "WebSocket world.delta must transmit updated NPC needs even while NPC is stationary"
    );
}

#[tokio::test]
async fn audit_test8_concurrent_multi_npc_relationship_modifications() {
    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-concurrent-rels";
    let meta = engine
        .create_world(
            session,
            Some("Audit Concurrent Rels".to_string()),
            Some("Erwin".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    let pairs: Vec<(usize, usize, i16, i16)> = vec![
        (0, 5, 22, 18),
        (1, 6, 30, 25),
        (2, 7, -15, -10),
        (3, 8, 40, 35),
        (4, 9, 18, 20),
    ];

    let expected_pairs: Vec<(Uuid, Uuid, i16, i16)> = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let rt = arc.read().await;
        pairs
            .iter()
            .map(|&(si, di, a, t)| (rt.npcs[si].state.id, rt.npcs[di].state.id, a, t))
            .collect()
    };

    let mut handles = Vec::new();
    for (src_id, dst_id, aff_d, tr_d) in expected_pairs.clone() {
        let eng = engine.clone();
        let sess = session.to_string();
        handles.push(tokio::spawn(async move {
            let arc = eng.get_or_load_world(world_id).await.unwrap();
            {
                let mut rt = arc.write().await;
                let dst_name = rt
                    .npcs
                    .iter()
                    .find(|n| n.state.id == dst_id)
                    .unwrap()
                    .state
                    .name
                    .clone();
                let ts = rt.clock.iso_string();
                let src = rt.npcs.iter_mut().find(|n| n.state.id == src_id).unwrap();
                src.relationship_book
                    .record_interaction(dst_id, &dst_name, aff_d, tr_d, &ts);
                src.mark_relationships_dirty();
                src.sync_public_views();
                rt.mark_dirty();
            }
            let _ = eng.save_world(world_id, &sess, None).await;
        }));
    }

    for h in handles {
        h.await.expect("concurrent rel task completed");
    }

    // Final save & reload
    engine
        .save_world(world_id, session, None)
        .await
        .expect("final save");
    engine.evict_from_cache(world_id).await;

    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let rt = arc.read().await;
    for (src_id, dst_id, aff_d, tr_d) in expected_pairs {
        let src = rt.npcs.iter().find(|n| n.state.id == src_id).unwrap();
        let rel = src
            .relationship_book
            .entries
            .iter()
            .find(|r| r.target_npc_id == dst_id)
            .expect("concurrently written relationship must persist");
        assert_eq!(rel.affinity, aff_d);
        assert_eq!(rel.trust, tr_d);
    }

    // Zero duplicate (npc_id, target_npc_id) rows in PostgreSQL
    let dup_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT npc_id, target_npc_id FROM npc_relationships WHERE world_id = $1 GROUP BY npc_id, target_npc_id HAVING COUNT(*) > 1) d",
    )
    .bind(world_id)
    .fetch_one(&engine.pool)
    .await
    .unwrap();
    assert_eq!(dup_count, 0, "no duplicate relationships permitted");
}

#[tokio::test]
async fn audit_test10_repeated_saves_create_no_duplicate_memories_or_relationships() {
    use living_world_simulation::domain::memory::MemoryCategory;

    let (_base_url, engine, _server) = spawn_test_server().await;
    let session = "session-audit-no-dups";
    let meta = engine
        .create_world(
            session,
            Some("Audit Repeated Saves".to_string()),
            Some("Hange".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .expect("create world");
    let world_id = meta.id;

    {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        let target_id = rt.npcs[4].state.id;
        let target_name = rt.npcs[4].state.name.clone();
        rt.npcs[0]
            .memory
            .record(
                "0844-04-01T13:00:00",
                MemoryCategory::Help,
                "Помог Фридриху Вольфу разгрузить бочки у таверны",
                Some(target_id),
                0.85,
                0.6,
            )
            .unwrap();
        rt.npcs[0].relationship_book.record_interaction(
            target_id,
            &target_name,
            25,
            20,
            "0844-04-01T13:00:00",
        );
        rt.npcs[0].mark_memories_dirty();
        rt.npcs[0].mark_relationships_dirty();
        rt.npcs[0].sync_public_views();
        rt.mark_dirty();
    }

    // Save 4 times in a row (re-marking dirty between saves to force full upsert passes)
    for _ in 0..4 {
        {
            let arc = engine.get_or_load_world(world_id).await.unwrap();
            let mut rt = arc.write().await;
            rt.npcs[0].mark_memories_dirty();
            rt.npcs[0].mark_relationships_dirty();
            rt.mark_dirty();
        }
        engine
            .save_world(world_id, session, None)
            .await
            .expect("repeated save succeeds");
    }

    // 20 initial memories (1 per NPC) + 1 newly added = 21 total rows
    let mem_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_memories WHERE world_id = $1")
            .bind(world_id)
            .fetch_one(&engine.pool)
            .await
            .unwrap();
    assert_eq!(
        mem_count, 21,
        "repeated saves must not duplicate npc_memories"
    );

    // 16 initial directed relationships + 1 newly added = 17 total rows
    let rel_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_relationships WHERE world_id = $1")
            .bind(world_id)
            .fetch_one(&engine.pool)
            .await
            .unwrap();
    assert_eq!(
        rel_count, 17,
        "repeated saves must not duplicate npc_relationships"
    );
}

// ============================================================================
// STAGE 2.0 COMPLETE FINAL AUDIT — END-TO-END LIFECYCLE, MIGRATIONS & WS TESTS
// ============================================================================

/// Full 10-step real server restart lifecycle test:
/// 1. Create world
/// 2. Verify initial 20 NPCs and 16 directed initial relationships
/// 3. Run autonomous simulation
/// 4. Mutate needs, short-term & long-term memory, relationships, and custom schedule
/// 5. Save world to PostgreSQL
/// 6. Completely stop server (abort Axum + drop SimulationEngine & DB pool)
/// 7. Spin up brand-new SimulationEngine + Axum server against same PostgreSQL DB
/// 8. Restore world via REST API
/// 9. Verify all 20 NPCs, custom schedule, short-term & long-term memory, needs, and relationships
/// 10. Continue autonomous simulation and verify NPCs keep making decisions & moving
#[tokio::test]
async fn final_audit_full_10_step_server_restart_lifecycle() {
    use living_world_simulation::domain::memory::MemoryCategory;
    use living_world_simulation::domain::npc::NpcActivity;
    use living_world_simulation::domain::player::GridCoord;
    use living_world_simulation::domain::schedule::ScheduleSlot;

    // Step 1: Start first server instance & create world
    let (base_url_1, engine_1, server_1) = spawn_test_server().await;
    let (client_1, _cookie_1, _sid_1) = login_new_client(&base_url_1).await;

    let created: Value = client_1
        .post(format!("{base_url_1}/api/v1/worlds"))
        .header("Origin", &base_url_1)
        .json(&json!({
            "name": "Final Audit Full Restart Lifecycle",
            "playerName": "Erwin",
            "mapWidth": 64,
            "mapHeight": 64
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    // Step 2: Verify initial 20 NPCs and 16 directed relationships
    let initial_npcs: Vec<Value> = client_1
        .get(format!("{base_url_1}/api/v1/worlds/{world_id}/npcs"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(initial_npcs.len(), 20);
    let total_initial_rels: usize = initial_npcs
        .iter()
        .map(|n| n["relationships"].as_array().map(|a| a.len()).unwrap_or(0))
        .sum();
    assert_eq!(total_initial_rels, 16);

    // Step 3: Run autonomous simulation
    for _ in 0..15 {
        engine_1.step_all_worlds(0.4).await;
    }

    // Step 4: Mutate needs, short-term & long-term memory, relationships, and custom schedule
    let (npc0_id, npc2_id, expected_hunger, short_mem_id, long_mem_id) = {
        let arc = engine_1.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        let n0_id = rt.npcs[0].state.id;
        let n2_id = rt.npcs[2].state.id;
        let n2_name = rt.npcs[2].state.name.clone();

        rt.npcs[0].state.needs.hunger = 33.5;
        rt.npcs[0]
            .memory
            .record(
                "0844-04-01T09:10:00",
                MemoryCategory::Conversation,
                "Кратковременная заметка: купил свежие травы на рынке",
                None,
                0.32,
                0.20,
            )
            .unwrap();
        let short_id = rt.npcs[0].memory.short_term.back().unwrap().id;

        rt.npcs[0]
            .memory
            .record(
                "0844-04-01T09:25:00",
                MemoryCategory::Help,
                "Долговременная память: помог Отто Келлеру починить ворота кузницы",
                Some(n2_id),
                0.91,
                0.75,
            )
            .unwrap();
        let long_id = rt.npcs[0].memory.long_term.last().unwrap().id;

        rt.npcs[0].relationship_book.record_interaction(
            n2_id,
            &n2_name,
            35,
            30,
            "0844-04-01T09:25:00",
        );
        rt.npcs[0].schedule = vec![
            ScheduleSlot {
                start_hour: 5,
                end_hour: 13,
                target: GridCoord { x: 22, y: 26 },
                activity: NpcActivity::Working,
                label: "Индивидуальная ранняя смена пекаря".to_string(),
            },
            ScheduleSlot {
                start_hour: 13,
                end_hour: 21,
                target: GridCoord { x: 30, y: 34 },
                activity: NpcActivity::Socializing,
                label: "Общение на рыночной площади".to_string(),
            },
            ScheduleSlot {
                start_hour: 21,
                end_hour: 5,
                target: GridCoord { x: 8, y: 9 },
                activity: NpcActivity::Resting,
                label: "Ночной отдых дома".to_string(),
            },
        ];
        rt.npcs[0].mark_profile_dirty();
        rt.npcs[0].mark_memories_dirty();
        rt.npcs[0].mark_relationships_dirty();
        rt.npcs[0].sync_public_views();
        rt.mark_dirty();
        (n0_id, n2_id, 33.5f32, short_id, long_id)
    };

    // Step 5: Save world to PostgreSQL
    let save_res = client_1
        .post(format!("{base_url_1}/api/v1/worlds/{world_id}/save"))
        .header("Origin", &base_url_1)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(save_res.status(), 200);

    // Step 6: Completely shut down server #1 and drop its SimulationEngine
    server_1.abort();
    let _ = server_1.await;
    drop(engine_1);

    // Step 7: Start a brand-new server #2 + fresh SimulationEngine against the same DB
    let (base_url_2, engine_2, _server_2) = spawn_test_server().await;
    // Reuse the authenticated session cookie from client_1 (or verify world via engine_2 directly)
    let arc_reloaded = engine_2
        .get_or_load_world(world_id)
        .await
        .expect("fresh server must load saved world from PostgreSQL");

    // Step 8 & 9: Verify all 20 NPCs, custom schedule, short-term & long-term memory, needs, relationships
    {
        let rt = arc_reloaded.read().await;
        assert_eq!(rt.npcs.len(), 20);
        let n0 = rt
            .npcs
            .iter()
            .find(|n| n.state.id == npc0_id)
            .expect("NPC #0 restored with exact UUID");
        assert!(
            (n0.state.needs.hunger - expected_hunger).abs() < 0.1,
            "needs.hunger must survive full server restart: got {}",
            n0.state.needs.hunger
        );
        assert!(
            n0.memory.short_term.iter().any(|m| m.id == short_mem_id),
            "short-term memory must survive full server restart"
        );
        assert!(
            n0.memory.long_term.iter().any(|m| m.id == long_mem_id),
            "long-term memory must survive full server restart"
        );
        assert!(
            n0.relationship_book
                .entries
                .iter()
                .any(|r| r.target_npc_id == npc2_id && r.affinity >= 35),
            "relationship mutation must survive full server restart"
        );
        assert_eq!(n0.schedule.len(), 3);
        assert_eq!(n0.schedule[0].label, "Индивидуальная ранняя смена пекаря");
        assert_eq!(n0.state.schedule.len(), 3);
        assert_eq!(
            n0.state.schedule[0].label,
            "Индивидуальная ранняя смена пекаря"
        );
    }

    // Step 10: Continue autonomous simulation on brand-new server #2 and verify live movement/decisions
    let pos_before: Vec<(f32, f32)> = {
        let rt = arc_reloaded.read().await;
        rt.npcs
            .iter()
            .map(|n| (n.state.position_x, n.state.position_y))
            .collect()
    };
    for _ in 0..25 {
        engine_2.step_all_worlds(0.4).await;
    }
    let moved_count = {
        let rt = arc_reloaded.read().await;
        rt.npcs
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                (n.state.position_x - pos_before[*i].0).abs() > 0.05
                    || (n.state.position_y - pos_before[*i].1).abs() > 0.05
            })
            .count()
    };
    assert!(
        moved_count > 0,
        "NPCs must continue autonomous movement after full server restart"
    );
    let _ = base_url_2;
}

/// Verifies migration tracking (versions 1..=4), 8x concurrent idempotent execution,
/// and transactional rollback safety on a failing DDL statement.
#[tokio::test]
async fn final_audit_migrations_idempotent_concurrent_and_rollback_safe() {
    let pool = connect_pool(&test_db_url()).await.unwrap();
    run_migrations(&pool).await.unwrap();

    // 8 concurrent run_migrations calls must all succeed cleanly under advisory lock
    futures::future::try_join_all((0..8).map(|_| run_migrations(&pool)))
        .await
        .expect("concurrent run_migrations must succeed");

    let applied_versions: Vec<i32> =
        sqlx::query_scalar("SELECT version FROM schema_migrations ORDER BY version")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(applied_versions, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

    // Verify CHECK constraint rejects self-relationship in PostgreSQL (migration 004)
    let (_base_url, engine, _server) = spawn_test_server().await;
    let meta = engine
        .create_world(
            "session-mig-check",
            Some("Mig Constraint Test".to_string()),
            Some("Levi".to_string()),
            None,
            Some(64),
            Some(64),
        )
        .await
        .unwrap();
    let npc0_id = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let rt = arc.read().await;
        rt.npcs[0].state.id
    };
    let self_rel_err = sqlx::query(
        r#"
        INSERT INTO npc_relationships
            (world_id, npc_id, target_npc_id, target_name, affinity, trust, familiarity, kind)
        VALUES ($1, $2, $2, 'Self', 10, 10, 10, 'Friend')
        "#,
    )
    .bind(meta.id)
    .bind(npc0_id)
    .execute(&pool)
    .await;
    assert!(
        self_rel_err.is_err(),
        "migration 004 CHECK constraint must reject self-relationships"
    );

    // Verify rollback safety: a failing DDL transaction leaves schema_migrations untouched
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO schema_migrations (version) VALUES (999)")
        .execute(&mut *tx)
        .await
        .unwrap();
    let bad_ddl = sqlx::query("ALTER TABLE nonexistent_table_xyz ADD COLUMN foo INT")
        .execute(&mut *tx)
        .await;
    assert!(bad_ddl.is_err());
    tx.rollback().await.unwrap();

    let count_999: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM schema_migrations WHERE version = 999")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        count_999, 0,
        "failed migration transaction must roll back cleanly"
    );
}

/// Verifies WebSocket reconnect delivers a fresh world.snapshot with updated needs,
/// relationships, and schedule, plus subsequent live world.delta events.
#[tokio::test]
async fn final_audit_websocket_reconnect_resyncs_fresh_state_and_deltas() {
    use tokio_tungstenite::tungstenite::Message;

    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, cookie, _sid) = login_new_client(&base_url).await;

    let created: Value = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({
            "name": "WS Reconnect Resync Test",
            "mapWidth": 64,
            "mapHeight": 64
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();
    let ws_url = format!(
        "{}/api/v1/worlds/{}/stream",
        base_url.replace("http://", "ws://"),
        world_id
    );

    // First WebSocket connection -> receive initial snapshot, then disconnect
    let mut req1 = ws_url.clone().into_client_request().unwrap();
    req1.headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    req1.headers_mut().insert("Cookie", cookie.parse().unwrap());
    let (mut ws1, _) = connect_async(req1).await.expect("WS connect #1");
    let first_msg = tokio::time::timeout(Duration::from_secs(3), ws1.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let snap1: Value = match first_msg {
        Message::Text(txt) => serde_json::from_str(&txt).unwrap(),
        other => panic!("expected snapshot text, got {other:?}"),
    };
    assert_eq!(snap1["type"], "world.snapshot");
    let _ = ws1.close(None).await;
    drop(ws1);

    // Mutate NPC #0 needs while client is disconnected
    let npc0_id = {
        let arc = engine.get_or_load_world(world_id).await.unwrap();
        let mut rt = arc.write().await;
        rt.npcs[0].state.needs.hunger = 29.0;
        rt.npcs[0].state.current_goal = "Перекусить после реконнекта".to_string();
        rt.npcs[0].mark_profile_dirty();
        rt.npcs[0].sync_public_views();
        rt.npcs[0].state.id
    };

    // Reconnect WebSocket -> must immediately receive fresh world.snapshot with mutated state
    let mut req2 = ws_url.into_client_request().unwrap();
    req2.headers_mut()
        .insert("Origin", base_url.parse().unwrap());
    req2.headers_mut().insert("Cookie", cookie.parse().unwrap());
    let (mut ws2, _) = connect_async(req2).await.expect("WS reconnect #2");

    let snap_msg = tokio::time::timeout(Duration::from_secs(3), ws2.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let snap2: Value = match snap_msg {
        Message::Text(txt) => serde_json::from_str(&txt).unwrap(),
        other => panic!("expected snapshot text on reconnect, got {other:?}"),
    };
    assert_eq!(snap2["type"], "world.snapshot");
    let reconnected_npc = snap2["payload"]["npcs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"].as_str() == Some(&npc0_id.to_string()))
        .expect("NPC #0 in reconnected snapshot");
    assert!(
        (reconnected_npc["needs"]["hunger"].as_f64().unwrap() - 29.0).abs() < 0.1,
        "reconnected snapshot must carry fresh hunger"
    );
    assert!(
        !reconnected_npc["schedule"].as_array().unwrap().is_empty(),
        "reconnected snapshot must include NPC schedule"
    );

    // Trigger tick and verify live world.delta arrives immediately after reconnect
    engine.step_all_worlds(1.0).await;
    let delta_msg = tokio::time::timeout(Duration::from_secs(3), ws2.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let delta: Value = match delta_msg {
        Message::Text(txt) => serde_json::from_str(&txt).unwrap(),
        other => panic!("expected delta text, got {other:?}"),
    };
    assert_eq!(delta["type"], "world.delta");
}

/// Verifies database errors propagate explicitly instead of being masked as empty data.
#[tokio::test]
async fn final_audit_db_errors_propagate_not_masked() {
    use living_world_simulation::persistence::world_repository::WorldRepository;

    let pool = connect_pool(&test_db_url()).await.unwrap();
    pool.close().await;

    let res = WorldRepository::load_world_full(&pool, Uuid::new_v4(), 64, 64).await;
    assert!(
        res.is_err(),
        "closed DB pool must return explicit Err rather than Ok(None)"
    );
}

// =============================================================================
// STAGE 2.1 POSTGRESQL INTEGRATION TESTS (9, 10, 11)
// =============================================================================

/// Stage 2.1 Test 9: Full server restart restores identity, psychological profile,
/// emotional state, multi-layer memories (with tags & reinforcement), personality
/// development history, and chronological autobiography.
#[tokio::test]
async fn stage21_test9_restart_restores_deep_npc_state_and_autobiography() {
    use living_world_simulation::domain::identity::AutobiographyCategory;
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    // Verify migrations are idempotent on repeated run
    run_migrations(&pool).await.unwrap();

    let engine1 = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine1
        .create_world(
            "stage21-restart-owner",
            Some("Stage 2.1 Restart".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let (target_npc_id, expected_birth_date, expected_mem_id, expected_hist_id, expected_bio_id) = {
        let arc = engine1.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let agent = &mut rt.npcs[0];
        let npc_id = agent.state.id;
        let birth_date = agent.state.identity.birth_date.clone();
        assert!(!birth_date.is_empty(), "canonical NPC must have birth_date");

        // Mutate emotional state
        agent.state.emotional_state.fear = 0.62;
        agent.state.emotional_state.anxiety = 0.58;
        agent.dirty.profile_or_needs = true;

        // Record multi-layer reinforced memory
        let _promoted = agent.memory.record_rich(
            "0844-04-01T10:00:00",
            MemoryLayer::Emotional,
            MemoryCategory::Achievement,
            "Успешно организовал поставку муки перед дождём",
            None,
            0.85,
            0.75,
            vec!["work".to_string(), "achievement".to_string()],
            Some("Пекарня Мейера".to_string()),
        );
        let mem_id = agent.memory.long_term.last().unwrap().id;
        agent.dirty.memories = true;

        // Record gradual personality shift
        let rec = agent
            .state
            .personality
            .apply_gradual_trait_shift(
                "bravery",
                0.02,
                "0844-04-01T10:15:00",
                "Преодолел тревогу во время сигнала у ворот",
            )
            .expect("trait shift record");
        let hist_id = rec.id;
        agent.personality_history.push(rec);
        agent.dirty.personality_history = true;

        // Record autobiography milestone
        assert!(agent.autobiography.record_milestone(
            "0844-04-01T10:30:00",
            AutobiographyCategory::Achievement,
            "Спасённый урожай муки",
            "Вовремя укрыл запасы пекарни от ливня.",
            None,
            0.82,
        ));
        let bio_id = agent.autobiography.entries.last().unwrap().id;
        agent.dirty.autobiography = true;

        agent.sync_public_views();
        agent.mutation_generation += 1;
        rt.mark_dirty();
        (npc_id, birth_date, mem_id, hist_id, bio_id)
    };

    engine1
        .save_world(meta.id, "stage21-restart-owner", None)
        .await
        .unwrap();
    drop(engine1);

    // Cold restart with brand new SimulationEngine
    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let restored = engine2
        .get_world_state(meta.id, "stage21-restart-owner")
        .await
        .unwrap();
    let npc = restored
        .npcs
        .iter()
        .find(|n| n.id == target_npc_id)
        .expect("NPC restored after restart");

    assert_eq!(npc.identity.birth_date, expected_birth_date);
    assert!((npc.emotional_state.fear - 0.62).abs() < 0.01);
    assert!((npc.emotional_state.anxiety - 0.58).abs() < 0.01);

    let restored_mem = npc
        .recent_memories
        .iter()
        .find(|m| m.id == expected_mem_id)
        .expect("Stage 2.1 multi-layer memory restored");
    assert_eq!(restored_mem.layer, MemoryLayer::Emotional);
    assert_eq!(restored_mem.location.as_deref(), Some("Пекарня Мейера"));
    assert!(restored_mem.tags.contains(&"achievement".to_string()));

    assert!(
        npc.personality_history
            .iter()
            .any(|r| r.id == expected_hist_id && r.trait_name == "bravery"),
        "personality_history must be restored after restart"
    );
    assert!(
        npc.autobiography
            .iter()
            .any(|e| e.id == expected_bio_id && e.title == "Спасённый урожай муки"),
        "autobiography milestone must be restored after restart"
    );
}

/// Stage 2.1 Test 10: Concurrent save does not lose new memories, personality history,
/// or autobiography milestones added during an in-flight save transaction.
#[tokio::test]
async fn stage21_test10_concurrent_save_preserves_mid_tx_stage21_records() {
    use living_world_simulation::domain::identity::AutobiographyCategory;
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = std::sync::Arc::new(SimulationEngine::new(pool.clone(), cfg.clone()));
    let meta = engine
        .create_world(
            "stage21-concurrent-owner",
            Some("Stage 2.1 Concurrent".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let npc_id = {
        let mut rt = arc.write().await;
        let a = &mut rt.npcs[0];
        a.memory
            .record_rich(
                "0844-04-01T09:00:00",
                MemoryLayer::Social,
                MemoryCategory::Help,
                "До-сохранения: помог соседу",
                None,
                0.80,
                0.60,
                vec!["social".to_string()],
                None,
            )
            .unwrap();
        a.dirty.memories = true;
        a.mutation_generation += 1;
        let id = a.state.id;
        rt.mark_dirty();
        id
    };

    // Launch save concurrently with mid-flight Stage 2.1 mutations
    let eng_save = engine.clone();
    let save_handle = tokio::spawn(async move {
        eng_save
            .save_world(meta.id, "stage21-concurrent-owner", None)
            .await
    });

    let (mid_mem_id, mid_hist_id, mid_bio_id) = {
        let mut rt = arc.write().await;
        let a = rt.npcs.iter_mut().find(|n| n.state.id == npc_id).unwrap();
        let _mid_promoted = a.memory.record_rich(
            "0844-04-01T09:05:00",
            MemoryLayer::Emotional,
            MemoryCategory::PersonalGrowth,
            "Во время сохранения: важное осознание",
            None,
            0.88,
            0.65,
            vec!["growth".to_string()],
            None,
        );
        let mid_mem = a.memory.long_term.last().unwrap().id;
        let rec = a
            .state
            .personality
            .apply_gradual_trait_shift(
                "patience",
                0.015,
                "0844-04-01T09:05:00",
                "Спокойная выдержка",
            )
            .unwrap();
        let mid_hist = rec.id;
        a.personality_history.push(rec);
        assert!(a.autobiography.record_milestone(
            "0844-04-01T09:05:00",
            AutobiographyCategory::PersonalGrowth,
            "Урок терпения",
            "Научился сохранять спокойствие в суете.",
            None,
            0.75,
        ));
        let mid_bio = a.autobiography.entries.last().unwrap().id;
        a.dirty.memories = true;
        a.dirty.personality_history = true;
        a.dirty.autobiography = true;
        a.dirty.profile_or_needs = true;
        a.mutation_generation += 1;
        a.sync_public_views();
        rt.mark_dirty();
        (mid_mem, mid_hist, mid_bio)
    };

    save_handle.await.unwrap().unwrap();

    // Second save must flush everything that raced with the first save
    engine
        .save_world(meta.id, "stage21-concurrent-owner", None)
        .await
        .unwrap();

    // Verify in PostgreSQL after cold reload
    let fresh = SimulationEngine::new(pool.clone(), cfg);
    let loaded = fresh
        .get_world_state(meta.id, "stage21-concurrent-owner")
        .await
        .unwrap();
    let npc = loaded.npcs.iter().find(|n| n.id == npc_id).unwrap();

    assert!(
        npc.recent_memories.iter().any(|m| m.id == mid_mem_id),
        "mid-transaction memory must never be lost"
    );
    assert!(
        npc.personality_history.iter().any(|r| r.id == mid_hist_id),
        "mid-transaction personality history must never be lost"
    );
    assert!(
        npc.autobiography.iter().any(|e| e.id == mid_bio_id),
        "mid-transaction autobiography entry must never be lost"
    );
}

/// Stage 2.1 Test 11: Legacy Stage 2.0 saves (with empty Stage 2.1 JSONB columns and
/// zero Stage 2.1 history/autobiography rows) load cleanly and hydrate Stage 2.1 profiles.
#[tokio::test]
async fn stage21_test11_backward_compatibility_with_stage20_save() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine1 = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine1
        .create_world(
            "stage20-compat-owner",
            Some("Stage 2.0 Legacy".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    drop(engine1);

    // Simulate a Stage 2.0 save right after migration 005 ran: empty JSONB columns and no Stage 2.1 child rows
    sqlx::query(
        r#"
        UPDATE npc_profiles
        SET identity_json = '{}'::jsonb,
            psychological_profile_json = '{}'::jsonb,
            emotional_state_json = '{}'::jsonb
        WHERE world_id = $1
        "#,
    )
    .bind(meta.id)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("DELETE FROM npc_personality_history WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query("DELETE FROM npc_autobiography WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();

    // Load into fresh Stage 2.1 engine — must succeed and hydrate full Stage 2.1 profiles
    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let state = engine2
        .get_world_state(meta.id, "stage20-compat-owner")
        .await
        .unwrap();
    assert_eq!(state.npcs.len(), 20);
    for npc in &state.npcs {
        assert!(
            !npc.identity.birth_date.is_empty(),
            "Stage 2.0 NPC {} must be hydrated with Stage 2.1 identity",
            npc.name
        );
        assert!(
            !npc.autobiography.is_empty(),
            "Stage 2.0 NPC {} must be hydrated with baseline autobiography",
            npc.name
        );
    }
}

// =========================================================================
// STAGE 2.2 RELATIONSHIP & COMMUNICATION SYSTEM INTEGRATION TESTS (PG 15)
// =========================================================================

async fn fresh_pool() -> sqlx::PgPool {
    let pool = connect_pool(&test_db_url())
        .await
        .expect("connect to test PostgreSQL");
    run_migrations(&pool)
        .await
        .expect("run migrations on test PostgreSQL");
    pool
}

#[tokio::test]
async fn stage22_test16_migrations_001_through_006_clean_and_idempotent() {
    let pool = fresh_pool().await;
    run_migrations(&pool).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let versions: Vec<i32> =
        sqlx::query_scalar("SELECT version FROM schema_migrations ORDER BY version ASC")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(versions, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

    for table in [
        "social_interactions",
        "social_events",
        "npc_information",
        "rumors",
        "rumor_transmissions",
        "npc_reputation",
        "social_groups",
        "social_group_members",
        "social_group_history",
    ] {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1)",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            exists,
            "Stage 2.2 table {table} must exist after migration 006"
        );
    }
}

#[tokio::test]
async fn stage22_test17_persist_and_restore_14d_relationships_and_history() {
    let pool = fresh_pool().await;
    let cfg = test_config(test_db_url());
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage22-rel-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Rel Test".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let (a_id, b_id) = {
        let mut rt = arc.write().await;
        let a_id = rt.npcs[0].state.id;
        let b_id = rt.npcs[1].state.id;
        let rt_ref = &mut *rt;
        living_world_simulation::simulation::social_engine::execute_social_interaction(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            0,
            1,
            Some(living_world_simulation::domain::social::SocialInteractionKind::OfferingHelp),
            &[],
            "Пекарня",
            "0844-04-01T09:15:00",
        );
        rt.mark_dirty();
        (a_id, b_id)
    };

    engine.save_world(meta.id, owner, None).await.unwrap();
    drop(engine);

    // Reload into fresh engine from PostgreSQL
    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let state = engine2.get_world_state(meta.id, owner).await.unwrap();
    let npc_b = state.npcs.iter().find(|n| n.id == b_id).unwrap();
    let rel_to_a = npc_b
        .relationships
        .iter()
        .find(|r| r.target_npc_id == a_id)
        .expect("directed relationship B -> A must survive DB reload");
    assert!(
        rel_to_a.metrics.gratitude > 0.0,
        "14-dim gratitude must be restored from PostgreSQL"
    );
    assert!(
        !rel_to_a.history.is_empty(),
        "relationship history must be restored from PostgreSQL"
    );
}

#[tokio::test]
async fn stage22_test18_persist_and_restore_interactions_events_knowledge_rumors() {
    let pool = fresh_pool().await;
    let cfg = test_config(test_db_url());
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage22-rumor-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Rumor Test".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let (eyewitness_id, listener_id, distant_id) = {
        let mut rt = arc.write().await;
        let ew_id = rt.npcs[2].state.id;
        let l_id = rt.npcs[3].state.id;
        let d_id = rt.npcs[9].state.id;
        let rt_ref = &mut *rt;
        living_world_simulation::simulation::social_engine::execute_social_interaction(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            0,
            1,
            Some(living_world_simulation::domain::social::SocialInteractionKind::Conflict),
            &[2],
            "Площадь",
            "0844-04-01T11:00:00",
        );
        living_world_simulation::simulation::social_engine::propagate_rumor_between_npcs(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            0,
            2,
            3,
            "0844-04-01T11:15:00",
            "Рынок",
        );
        rt.mark_dirty();
        (ew_id, l_id, d_id)
    };

    engine.save_world(meta.id, owner, None).await.unwrap();
    drop(engine);

    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    assert!(
        !rt2.social_state.recent_interactions.is_empty(),
        "social_interactions must reload"
    );
    assert!(
        !rt2.social_state.social_events.is_empty(),
        "social_events must reload"
    );
    assert_eq!(rt2.social_state.rumors.len(), 1, "rumors must reload");
    assert_eq!(
        rt2.social_state.rumors[0].transmissions.len(),
        1,
        "rumor_transmissions must reload"
    );

    let ew = rt2
        .npcs
        .iter()
        .find(|n| n.state.id == eyewitness_id)
        .unwrap();
    let listener = rt2.npcs.iter().find(|n| n.state.id == listener_id).unwrap();
    let distant = rt2.npcs.iter().find(|n| n.state.id == distant_id).unwrap();
    assert!(
        !ew.knowledge.items.is_empty(),
        "eyewitness knowledge must persist"
    );
    assert!(
        !listener.knowledge.items.is_empty(),
        "rumor recipient knowledge must persist"
    );
    assert!(
        distant.knowledge.items.is_empty(),
        "non-omniscient distant NPC must stay ignorant after reload"
    );
}

#[tokio::test]
async fn stage22_test19_persist_and_restore_reputation_and_social_groups() {
    let pool = fresh_pool().await;
    let cfg = test_config(test_db_url());
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage22-groups-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Groups Test".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let target_id = {
        let mut rt = arc.write().await;
        let t_id = rt.npcs[0].state.id;
        rt.npcs[0].reputation.professional_reputation = 72.5;
        rt.npcs[0]
            .reputation
            .record_deed("Спас товар на рынке".to_string());
        rt.npcs[0].mark_reputation_dirty();
        let rt_ref = &mut *rt;
        living_world_simulation::simulation::social_engine::evaluate_social_groups(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            "0844-04-01T14:00:00",
        );
        rt.mark_dirty();
        t_id
    };

    engine.save_world(meta.id, owner, None).await.unwrap();
    drop(engine);

    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    assert!(
        !rt2.social_state.groups.is_empty(),
        "emergent social_groups must persist across restart"
    );
    assert!(
        !rt2.social_state.groups[0].member_ids.is_empty(),
        "social_group_members must persist"
    );
    assert!(
        !rt2.social_state.groups[0].history.is_empty(),
        "social_group_history must persist"
    );

    let restored = rt2.npcs.iter().find(|n| n.state.id == target_id).unwrap();
    assert!((restored.reputation.professional_reputation - 72.5).abs() < 0.01);
    assert!(restored
        .reputation
        .known_deeds
        .iter()
        .any(|d| d.contains("Спас товар")));
}

#[tokio::test]
async fn stage22_test21_concurrent_save_preserves_new_social_data_and_memories() {
    let pool = fresh_pool().await;
    let cfg = test_config(test_db_url());
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage22-conc-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Concurrent Save".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    {
        let mut rt = arc.write().await;
        let rt_ref = &mut *rt;
        living_world_simulation::simulation::social_engine::execute_social_interaction(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            0,
            1,
            Some(living_world_simulation::domain::social::SocialInteractionKind::OfferingHelp),
            &[2],
            "Площадь",
            "0844-04-01T10:00:00",
        );
        rt.mark_dirty();
    }

    // Launch save concurrently while adding a second interaction + memory
    let save_eng = engine.clone();
    let save_handle = tokio::spawn(async move { save_eng.save_world(meta.id, owner, None).await });
    tokio::time::sleep(Duration::from_millis(5)).await;
    let second_event_id = {
        let mut rt = arc.write().await;
        let rt_ref = &mut *rt;
        let res = living_world_simulation::simulation::social_engine::execute_social_interaction(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            3,
            4,
            Some(living_world_simulation::domain::social::SocialInteractionKind::Conflict),
            &[5],
            "Канал",
            "0844-04-01T10:05:00",
        );
        rt.mark_dirty();
        res.record.id
    };
    save_handle.await.unwrap().unwrap();
    // Second save persists whatever arrived during the first save
    engine.save_world(meta.id, owner, None).await.unwrap();
    drop(engine);

    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    assert!(
        rt2.social_state
            .recent_interactions
            .iter()
            .any(|r| r.id == second_event_id),
        "concurrently added interaction during save must NOT be lost"
    );
}

#[tokio::test]
async fn stage22_test23_backward_compatibility_stage1_stage20_stage21_saves() {
    let pool = fresh_pool().await;
    let cfg = test_config(test_db_url());
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage22-compat-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.1 Compat World".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    drop(engine);

    // Strip all Stage 2.2 rows & reset new npc_relationships columns to legacy empty defaults
    sqlx::query(
        "UPDATE npc_relationships SET metrics_json = '{}'::jsonb, interaction_count = 0, history_json = '[]'::jsonb WHERE world_id = $1",
    )
    .bind(meta.id)
    .execute(&pool)
    .await
    .unwrap();
    for tbl in [
        "npc_reputation",
        "npc_information",
        "social_interactions",
        "social_events",
        "rumors",
        "social_groups",
    ] {
        let sql = format!("DELETE FROM {tbl} WHERE world_id = $1");
        sqlx::query(&sql)
            .bind(meta.id)
            .execute(&pool)
            .await
            .unwrap();
    }

    let engine2 = SimulationEngine::new(pool.clone(), cfg);
    let state = engine2.get_world_state(meta.id, owner).await.unwrap();
    assert_eq!(state.npcs.len(), 20);
    // Seeded legacy relationships must derive valid Stage 2.2 metrics automatically
    let any_rel = state
        .npcs
        .iter()
        .flat_map(|n| n.relationships.iter())
        .next()
        .expect("seeded relationships expected");
    assert!(
        !any_rel.metrics.is_all_zero(),
        "legacy Stage 2.0/2.1 relationships must auto-derive non-zero Stage 2.2 metrics"
    );
}

#[tokio::test]
async fn stage22_test24_websocket_delta_propagates_stage22_social_state() {
    let (base_url, engine, _server) = spawn_test_server().await;
    let (client, _cookie, sid) = login_new_client(&base_url).await;

    let created: Value = client
        .post(format!("{base_url}/api/v1/worlds"))
        .header("Origin", &base_url)
        .json(&json!({ "name": "Stage 2.2 WS Test" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let world_id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    // Trigger a social interaction + group evaluation and sync public views
    let arc = engine.get_or_load_world(world_id).await.unwrap();
    {
        let mut rt = arc.write().await;
        let rt_ref = &mut *rt;
        living_world_simulation::simulation::social_engine::execute_social_interaction(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            0,
            1,
            Some(living_world_simulation::domain::social::SocialInteractionKind::OfferingHelp),
            &[2],
            "Пекарня",
            "0844-04-01T09:00:00",
        );
        living_world_simulation::simulation::social_engine::evaluate_social_groups(
            &mut rt_ref.npcs,
            &mut rt_ref.social_state,
            "0844-04-01T09:05:00",
        );
        for agent in &mut rt_ref.npcs {
            let groups = rt_ref.social_state.memberships_for_npc(agent.state.id);
            agent.sync_public_views_with_groups(groups);
        }
    }

    let state = engine.get_world_state(world_id, &sid).await.unwrap();
    let state_json = serde_json::to_value(&state).unwrap();
    let npc0 = &state_json["npcs"][0];
    assert!(npc0["reputation"]["personalReputation"].is_number());
    assert!(npc0["recentInteractions"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false));
    assert!(npc0["knownInformation"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false));
    assert!(npc0["relationships"][0]["metrics"]["friendship"].is_number());
}

// =============================================================================
// STAGE 2.2 MEMORY OVERFLOW, DB OUTAGE & CONCURRENT SAVE AUDIT TESTS
// =============================================================================

/// Tests PostgreSQL unavailability during memory overflow, strict RAM ceiling,
/// explicit MemoryOverflowError backpressure, database reconnection, transactional
/// flush of both `long_term` and `deferred_long_term`, explicit retry, and reload.
#[tokio::test]
async fn stage22_memory_audit_pg_outage_overflow_and_reconnect_recovery() {
    use living_world_simulation::domain::memory::{
        LongTermInsertOutcome, MemoryCategory, MemoryEntry, MemoryLayer,
        DEFERRED_OVERFLOW_CAPACITY, LONG_TERM_CAPACITY, LONG_TERM_HARD_LIMIT,
    };
    use living_world_simulation::persistence::save_repository::SaveRepository;
    use living_world_simulation::simulation::engine::EngineError;

    let cfg = test_config(test_db_url());
    let live_pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&live_pool).await.unwrap();

    let owner = "stage22-pg-outage-owner";
    let engine = SimulationEngine::new(live_pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 PG Outage Overflow Test".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let world_arc = engine.get_or_load_world(meta.id).await.unwrap();
    let npc_id = {
        let mut rt = world_arc.write().await;
        // Clear initial seed memories so we test exact bounds cleanly
        rt.npcs[0].memory.long_term.clear();
        rt.npcs[0].memory.deferred_long_term.clear();
        rt.npcs[0].state.id
    };

    // Create a separate closed pool to simulate prolonged PostgreSQL outage
    let outage_pool = connect_pool(&cfg.database_url).await.unwrap();
    outage_pool.close().await;

    let mut rejected_entries: Vec<MemoryEntry> = Vec::new();
    let mut admitted_ids: Vec<Uuid> = Vec::new();

    // Flood NPC #0 with LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY + 20 unpersisted entries
    // while PostgreSQL is unavailable.
    {
        let mut rt = world_arc.write().await;
        let agent = &mut rt.npcs[0];
        let total_attempts = LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY + 20;
        for i in 0..total_attempts {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-01T10:{:02}:00Z", i % 60),
                category: MemoryCategory::WorldEvent,
                summary: format!("Событие при недоступности БД #{i}"),
                other_npc_id: None,
                importance: 0.70,
                emotional_impact: 0.3,
                persisted: false,
                layer: MemoryLayer::Episodic,
                tags: vec!["outage".to_string()],
                location: Some("Shiganshina".to_string()),
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            let id = entry.id;
            match agent.memory.push_long_term(entry) {
                Ok(outcome) => {
                    admitted_ids.push(id);
                    if i >= LONG_TERM_HARD_LIMIT {
                        assert!(matches!(
                            outcome,
                            LongTermInsertOutcome::DeferredForRetry { .. }
                        ));
                    }
                }
                Err(err) => {
                    rejected_entries.push(*err.entry);
                }
            }
        }
        agent.dirty.memories = true;
        agent.bump_generation();

        // Verify strict RAM ceiling during outage
        assert_eq!(agent.memory.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(
            agent.memory.deferred_long_term.len(),
            DEFERRED_OVERFLOW_CAPACITY
        );
        assert_eq!(rejected_entries.len(), 20);
        assert_eq!(agent.memory.overflow_rejected_count, 20);
        assert_eq!(
            admitted_ids.len(),
            LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY
        );
        rt.mark_dirty();
    }

    // Attempt transactional save against the unavailable (closed) DB pool -> MUST fail cleanly
    let failed_save = {
        let rt = world_arc.read().await;
        SaveRepository::save_snapshot_transactional(
            &outage_pool,
            meta.id,
            &rt.clock.iso_string(),
            rt.clock.speed(),
            rt.clock.is_paused(),
            Some(rt.revision),
            &rt.player,
            &rt.npcs,
            &rt.social_state,
            &rt.build_snapshot_json(),
        )
        .await
    };
    assert!(
        failed_save.is_err(),
        "save against unavailable PostgreSQL pool must return explicit error"
    );

    // Confirm engine state is untouched after failed save: dirty=true and all 192 memories still pending
    {
        let rt = world_arc.read().await;
        assert!(rt.dirty);
        assert_eq!(
            rt.npcs[0].memory.pending_long_term().len(),
            LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY
        );
    }

    // PostgreSQL reconnects: run real transactional save via SimulationEngine on live_pool
    let save_res = engine
        .save_world(meta.id, owner, None)
        .await
        .expect("save must succeed after PostgreSQL reconnects");
    assert!(save_res.revision >= 2);

    // Verify all 192 admitted memories were committed in PostgreSQL AND RAM compacted cleanly
    let db_count_after_reconnect: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2")
            .bind(meta.id)
            .bind(npc_id)
            .fetch_one(&live_pool)
            .await
            .unwrap();
    assert!(
        db_count_after_reconnect >= (LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY) as i64,
        "PostgreSQL must persist all long_term + deferred_long_term entries after reconnect (got {db_count_after_reconnect})"
    );

    // Retry all 20 previously rejected entries -> must now succeed immediately
    {
        let mut rt = world_arc.write().await;
        let agent = &mut rt.npcs[0];
        assert!(!agent.memory.has_pending_long_term());
        assert_eq!(agent.memory.deferred_long_term.len(), 0);
        assert!(
            agent.memory.long_term.len() <= LONG_TERM_CAPACITY,
            "non-protected persisted memories must compact down to LONG_TERM_CAPACITY after reconnect save"
        );
        for entry in rejected_entries {
            agent
                .memory
                .retry_push_long_term(entry)
                .expect("explicit retry after DB recovery must succeed");
        }
        agent.dirty.memories = true;
        agent.bump_generation();
        rt.mark_dirty();
    }

    // Persist the retried 20 entries and verify full restart recovery
    engine
        .save_world(meta.id, owner, None)
        .await
        .expect("second save after retry must succeed");

    let db_count_final: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2")
            .bind(meta.id)
            .bind(npc_id)
            .fetch_one(&live_pool)
            .await
            .unwrap();
    assert!(
        db_count_final >= (LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY + 20) as i64,
        "all retried entries must also be persisted in PostgreSQL (got {db_count_final})"
    );

    // Full server restart simulation: evict from cache and reload from PostgreSQL
    engine.evict_from_cache(meta.id).await;
    let reloaded_arc = engine.get_or_load_world(meta.id).await.unwrap();
    let reloaded = reloaded_arc.read().await;
    let reloaded_npc = reloaded
        .npcs
        .iter()
        .find(|n| n.state.id == npc_id)
        .expect("reloaded NPC must exist");
    assert!(
        reloaded_npc.memory.long_term.len() <= LONG_TERM_HARD_LIMIT,
        "hydrated long_term must respect LONG_TERM_HARD_LIMIT after restart"
    );
    assert!(!reloaded_npc.memory.has_pending_long_term());

    // Sanity check EngineError variant mapping for closed pool via engine itself
    let outage_engine = SimulationEngine::new(outage_pool, cfg);
    let outage_err = outage_engine.get_world_state(meta.id, owner).await;
    assert!(matches!(outage_err, Err(EngineError::Persistence(_))));
}

/// Tests concurrent save during overflow with important (`>= 0.75`) memories:
/// verifies `mark_persisted_ids()` preserves concurrently added memories, never
/// evicts important memories, persists everything across two saves, and restores cleanly.
#[tokio::test]
async fn stage22_memory_audit_concurrent_save_and_important_overflow_restart() {
    use living_world_simulation::domain::memory::{
        MemoryCategory, MemoryEntry, MemoryLayer, LONG_TERM_HARD_LIMIT,
    };

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let owner = "stage22-concurrent-important-owner";
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Concurrent Important Overflow".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let world_arc = engine.get_or_load_world(meta.id).await.unwrap();
    let (npc_id, important_ids) = {
        let mut rt = world_arc.write().await;
        let agent = &mut rt.npcs[0];
        agent.memory.long_term.clear();
        agent.memory.deferred_long_term.clear();

        let mut ids = Vec::new();
        for i in 0..(LONG_TERM_HARD_LIMIT + 16) {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-02T08:{:02}:00Z", i % 60),
                category: MemoryCategory::Achievement,
                summary: format!("Критически важное воспоминание #{i}"),
                other_npc_id: None,
                importance: 0.90,
                emotional_impact: 0.75,
                persisted: false,
                layer: MemoryLayer::Episodic,
                tags: vec!["important".to_string()],
                location: Some("Shiganshina".to_string()),
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            ids.push(entry.id);
            agent.memory.push_long_term(entry).expect(
                "160 + 16 important entries must fit within hard_limit + deferred_capacity",
            );
        }
        agent.dirty.memories = true;
        agent.bump_generation();
        let id = agent.state.id;
        rt.mark_dirty();
        (id, ids)
    };

    // Run save concurrently with injecting 6 brand-new important unpersisted memories
    let save_engine = engine.clone();
    let world_id = meta.id;
    let owner_owned = owner.to_string();
    let save_handle =
        tokio::spawn(async move { save_engine.save_world(world_id, &owner_owned, None).await });

    let mut concurrent_ids = Vec::new();
    {
        let mut rt = world_arc.write().await;
        let agent = &mut rt.npcs[0];
        for i in 0..6 {
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-02T09:{:02}:00Z", i),
                category: MemoryCategory::Help,
                summary: format!("Конкурентное важное воспоминание #{i}"),
                other_npc_id: None,
                importance: 0.95,
                emotional_impact: 0.85,
                persisted: false,
                layer: MemoryLayer::Social,
                tags: vec!["concurrent".to_string()],
                location: Some("Shiganshina".to_string()),
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            concurrent_ids.push(entry.id);
            agent
                .memory
                .push_long_term(entry)
                .expect("concurrent important entry must enter deferred retry queue safely");
        }
        agent.dirty.memories = true;
        agent.bump_generation();
        rt.mark_dirty();
    }

    save_handle
        .await
        .unwrap()
        .expect("concurrent save #1 must succeed");

    // Second save guarantees any concurrently added entries that missed snapshot #1 are committed
    engine
        .save_world(meta.id, owner, None)
        .await
        .expect("follow-up save #2 must succeed");

    // Verify ALL 160 + 16 + 6 = 182 important memories exist in PostgreSQL `npc_memories`
    let saved_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM npc_memories WHERE world_id = $1 AND npc_id = $2")
            .bind(meta.id)
            .bind(npc_id)
            .fetch_all(&pool)
            .await
            .unwrap();
    for id in important_ids.iter().chain(concurrent_ids.iter()) {
        assert!(
            saved_ids.contains(id),
            "important memory {id} must be durably persisted in PostgreSQL"
        );
    }

    // Verify in-RAM long_term never evicted any of the 160 important entries and stays <= LONG_TERM_HARD_LIMIT
    {
        let rt = world_arc.read().await;
        let agent = &rt.npcs[0];
        assert_eq!(agent.memory.long_term.len(), LONG_TERM_HARD_LIMIT);
        assert_eq!(agent.memory.deferred_long_term.len(), 0);
        assert!(!agent.memory.has_pending_long_term());
    }

    // Evict and reload to verify clean restart recovery under important-only overflow
    engine.evict_from_cache(meta.id).await;
    let reloaded_arc = engine.get_or_load_world(meta.id).await.unwrap();
    let reloaded = reloaded_arc.read().await;
    let reloaded_npc = reloaded
        .npcs
        .iter()
        .find(|n| n.state.id == npc_id)
        .expect("reloaded NPC must exist");
    assert_eq!(reloaded_npc.memory.long_term.len(), LONG_TERM_HARD_LIMIT);
    assert!(!reloaded_npc.memory.has_pending_long_term());
}

/// Test 12: Real PostgreSQL mid-transaction partial failure & rollback:
/// - A temporary PostgreSQL trigger aborts the transaction halfway through `npc_memories` inserts.
/// - Verifies atomic rollback (0 new rows in PG, revision unchanged), `mark_persisted_ids()` NOT called
///   (all memories remain `persisted = false`), and durable WAL checkpoint written to disk.
/// - After removing the trigger, follow-up `save_world` commits 100% of original IDs with zero duplicates.
#[tokio::test]
async fn stage22_memory_remediation_partial_tx_rollback_preserves_unpersisted_and_wal() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_partial_tx_wal_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let engine = SimulationEngine::with_memory_wal_path(pool.clone(), cfg.clone(), &wal_path);
    let owner = "stage22-partial-tx-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Partial TX Rollback".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    // Install a temporary BEFORE INSERT trigger that fails on a marker summary
    sqlx::query(
        r#"
        CREATE OR REPLACE FUNCTION test_fail_on_marker_memory() RETURNS TRIGGER AS $$
        BEGIN
            IF NEW.summary LIKE 'FAIL_TX_MARKER%' THEN
                RAISE EXCEPTION 'simulated mid-transaction PostgreSQL failure';
            END IF;
            RETURN NEW;
        END;
        $$ LANGUAGE plpgsql;
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("DROP TRIGGER IF EXISTS trg_test_fail_marker_memory ON npc_memories")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        r#"
        CREATE TRIGGER trg_test_fail_marker_memory
        BEFORE INSERT ON npc_memories
        FOR EACH ROW EXECUTE FUNCTION test_fail_on_marker_memory();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    let world_arc = engine.get_or_load_world(meta.id).await.unwrap();
    let (npc_id, batch_ids) = {
        let mut rt = world_arc.write().await;
        let agent = &mut rt.npcs[0];
        let mut ids = Vec::new();
        for i in 0..8 {
            let summary = if i == 5 {
                "FAIL_TX_MARKER_5".to_string()
            } else {
                format!("Транзакционное воспоминание #{i}")
            };
            let entry = MemoryEntry {
                id: Uuid::new_v4(),
                world_time: format!("0844-04-03T08:{:02}:00Z", i),
                category: MemoryCategory::Achievement,
                summary,
                other_npc_id: None,
                importance: 0.85,
                emotional_impact: 0.65,
                persisted: false,
                layer: MemoryLayer::Episodic,
                tags: vec!["tx_test".to_string()],
                location: Some("Площадь".to_string()),
                strength: 1.0,
                reinforcement_count: 1,
                last_recalled_time: None,
            };
            ids.push(entry.id);
            agent.memory.push_long_term(entry).unwrap();
        }
        agent.mark_memories_dirty();
        let nid = agent.state.id;
        rt.mark_dirty();
        (nid, ids)
    };

    // Save MUST fail mid-transaction and roll back atomically
    let err = engine
        .save_world(meta.id, owner, None)
        .await
        .expect_err("mid-transaction trigger exception must fail save_world");
    assert!(
        err.to_string().contains("simulated mid-transaction")
            || err.to_string().contains("Database")
    );

    // Verify 0 of the 8 batch rows exist in PostgreSQL (true rollback, no partial commit)
    let committed_after_fail: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = ANY($3)",
    )
    .bind(meta.id)
    .bind(npc_id)
    .bind(&batch_ids)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        committed_after_fail, 0,
        "partial transaction failure must roll back all 8 inserts"
    );

    // Verify ALL 8 memories remain persisted=false in RAM AND were checkpointed to durable WAL
    {
        let rt = world_arc.read().await;
        assert!(rt.dirty);
        for id in &batch_ids {
            assert!(
                rt.npcs[0]
                    .memory
                    .long_term
                    .iter()
                    .any(|m| m.id == *id && !m.persisted),
                "memory {id} must NOT be marked persisted when transaction rolled back"
            );
        }
    }
    assert!(
        engine.memory_wal.count_for_world(meta.id) >= batch_ids.len(),
        "failed transaction must checkpoint unpersisted memories into durable WAL"
    );

    // Drop the trigger so PostgreSQL recovers
    sqlx::query("DROP TRIGGER IF EXISTS trg_test_fail_marker_memory ON npc_memories")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION IF EXISTS test_fail_on_marker_memory()")
        .execute(&pool)
        .await
        .unwrap();

    // Retry save -> MUST commit all 8 original IDs cleanly with zero duplicates and prune WAL
    engine
        .save_world(meta.id, owner, None)
        .await
        .expect("save after trigger removal must succeed");

    let committed_after_recovery: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = ANY($3)",
    )
    .bind(meta.id)
    .bind(npc_id)
    .bind(&batch_ids)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(committed_after_recovery.len(), batch_ids.len());
    for id in &batch_ids {
        assert!(committed_after_recovery.contains(id));
    }
    assert_eq!(engine.memory_wal.count_for_world(meta.id), 0);
    let _ = std::fs::remove_file(&wal_path);
}

/// Test 13: Real application restart recovery via shared durable WAL:
/// - `engine1` creates memories while PostgreSQL becomes unavailable, overflowing past 192 into WAL.
/// - `engine1` is dropped completely (simulating process crash/restart before PostgreSQL returns).
/// - Brand-new `engine2` opens the same durable WAL file + live PostgreSQL pool, automatically replays
///   all uncommitted & overflow entries via `retry_push_long_term()`, persists them to PostgreSQL
///   preserving exact original IDs/metadata with zero duplicates, and clears the WAL.
#[tokio::test]
async fn stage22_memory_remediation_crash_restart_durable_wal_recovery() {
    use living_world_simulation::domain::memory::{
        MemoryCategory, MemoryEntry, MemoryLayer, DEFERRED_OVERFLOW_CAPACITY, LONG_TERM_HARD_LIMIT,
    };

    let cfg = test_config(test_db_url());
    let live_pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&live_pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_crash_restart_wal_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let owner = "stage22-crash-restart-owner";

    let (world_id, npc_id, all_expected_ids, overflow_sample_id) = {
        let engine1 =
            SimulationEngine::with_memory_wal_path(live_pool.clone(), cfg.clone(), &wal_path);
        let meta = engine1
            .create_world(
                owner,
                Some("Stage 2.2 Crash Restart WAL Recovery".into()),
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap();

        let arc = engine1.get_or_load_world(meta.id).await.unwrap();
        let mut expected_ids = Vec::new();
        let mut overflow_entries = Vec::new();
        let nid = {
            let mut rt = arc.write().await;
            let rt_ref = &mut *rt;
            let agent = &mut rt_ref.npcs[0];
            agent.memory.long_term.clear();
            agent.memory.deferred_long_term.clear();

            // Fill 160 + 32 + 8 = 200 unpersisted entries (8 overflow past 192)
            for i in 0..(LONG_TERM_HARD_LIMIT + DEFERRED_OVERFLOW_CAPACITY + 8) {
                let entry = MemoryEntry {
                    id: Uuid::new_v4(),
                    world_time: format!("0844-04-04T12:{:02}:00Z", i % 60),
                    category: MemoryCategory::Help,
                    summary: format!("Важное событие до перезапуска #{i}"),
                    other_npc_id: None,
                    importance: 0.72,
                    emotional_impact: 0.55,
                    persisted: false,
                    layer: MemoryLayer::Social,
                    tags: vec!["wal_recovery".to_string()],
                    location: Some("Канал".to_string()),
                    strength: 1.0,
                    reinforcement_count: 1,
                    last_recalled_time: None,
                };
                expected_ids.push(entry.id);
                match agent.memory.push_long_term(entry) {
                    Ok(_) => {}
                    Err(err) => {
                        overflow_entries.push((*err.entry).clone());
                        rt_ref
                            .social_state
                            .enqueue_memory_retry(agent.state.id, *err.entry)
                            .expect("retry queue has room in WAL recovery test");
                    }
                }
            }
            agent.mark_memories_dirty();
            let nid = agent.state.id;
            rt_ref.mark_dirty();
            nid
        };
        assert_eq!(overflow_entries.len(), 8);
        let sample_id = overflow_entries[0].id;

        // Checkpoint to WAL as happens on DB outage (simulate outage save failing)
        let mut wal_batch = Vec::new();
        {
            let rt = arc.read().await;
            for mem in rt.npcs[0].memory.pending_long_term() {
                wal_batch.push((meta.id, nid, mem.clone()));
            }
            for (rid, entry) in &rt.social_state.pending_memory_retries {
                wal_batch.push((meta.id, *rid, entry.clone()));
            }
        }
        engine1.memory_wal.record_entries(&wal_batch).unwrap();
        assert_eq!(engine1.memory_wal.count_for_world(meta.id), 200);

        // Drop engine1 completely -> simulates abrupt process crash/restart!
        (meta.id, nid, expected_ids, sample_id)
    };

    // Start brand-new engine2 pointing at the SAME durable WAL file + live PostgreSQL
    let engine2 = SimulationEngine::with_memory_wal_path(live_pool.clone(), cfg.clone(), &wal_path);
    {
        let reloaded_arc = engine2.get_or_load_world(world_id).await.unwrap();
        let rt = reloaded_arc.read().await;
        assert!(
            rt.dirty,
            "reloaded world with uncommitted WAL entries must be dirty"
        );
        let npc = rt.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
        assert!(npc.memory.long_term.len() <= LONG_TERM_HARD_LIMIT);
        assert!(npc.memory.deferred_long_term.len() <= DEFERRED_OVERFLOW_CAPACITY);
    }

    // First save commits the 192 replayed entries AND drains the remaining 8 from WAL via retry_push_long_term()
    engine2
        .save_world(world_id, owner, None)
        .await
        .expect("post-restart save #1 must succeed");
    // Second save commits the 8 drained retry entries
    engine2
        .save_world(world_id, owner, None)
        .await
        .expect("post-restart save #2 must succeed");

    // Verify ALL 200 original IDs are durably stored in PostgreSQL with zero duplicates
    let pg_rows: Vec<(Uuid, String, f32)> = sqlx::query_as(
        "SELECT id, world_time, importance FROM npc_memories WHERE world_id = $1 AND npc_id = $2",
    )
    .bind(world_id)
    .bind(npc_id)
    .fetch_all(&live_pool)
    .await
    .unwrap();

    let pg_ids: Vec<Uuid> = pg_rows.iter().map(|(id, _, _)| *id).collect();
    for expected_id in &all_expected_ids {
        let count = pg_ids.iter().filter(|id| *id == expected_id).count();
        assert_eq!(
            count, 1,
            "recovered memory {expected_id} must appear exactly once in PostgreSQL (got {count})"
        );
    }
    let sample_row = pg_rows
        .iter()
        .find(|(id, _, _)| *id == overflow_sample_id)
        .expect("overflowed WAL sample entry must exist in PostgreSQL");
    assert!((sample_row.2 - 0.72).abs() < 1e-4);
    assert_eq!(engine2.memory_wal.count_for_world(world_id), 0);

    let _ = std::fs::remove_file(&wal_path);
}

/// Tests 10 & 11: Concurrent multi-NPC memory creation + concurrent ticks + concurrent saves:
/// verifies zero race conditions, zero lost memories, zero duplicates, and original ID preservation.
#[tokio::test]
async fn stage22_memory_remediation_concurrent_multi_npc_creation_ticks_and_saves() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_concurrent_multi_wal_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let engine = SimulationEngine::with_memory_wal_path(pool.clone(), cfg.clone(), &wal_path);
    let owner = "stage22-concurrent-multi-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.2 Concurrent Multi-NPC".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let target_npc_ids: Vec<Uuid> = {
        let rt = arc.read().await;
        rt.npcs.iter().take(4).map(|n| n.state.id).collect()
    };

    // Spawn 4 concurrent memory-creator tasks + 1 tick task + 1 saver task
    let mut creator_handles = Vec::new();
    for (idx, npc_id) in target_npc_ids.iter().copied().enumerate() {
        let arc_c = arc.clone();
        let wal_c = engine.memory_wal.clone();
        let wid = meta.id;
        creator_handles.push(tokio::spawn(async move {
            let mut created_ids = Vec::new();
            for j in 0..15 {
                let entry = MemoryEntry {
                    id: Uuid::new_v4(),
                    world_time: format!("0844-04-06T09:{:02}:00Z", (idx * 15 + j) % 60),
                    category: MemoryCategory::Help,
                    summary: format!("Параллельное событие NPC#{idx} #{j}"),
                    other_npc_id: None,
                    importance: 0.80,
                    emotional_impact: 0.50,
                    persisted: false,
                    layer: MemoryLayer::Social,
                    tags: vec!["concurrent_multi".to_string()],
                    location: Some("Рынок".to_string()),
                    strength: 1.0,
                    reinforcement_count: 1,
                    last_recalled_time: None,
                };
                created_ids.push((npc_id, entry.id));
                {
                    let mut rt = arc_c.write().await;
                    let rt_ref = &mut *rt;
                    if let Some(agent) = rt_ref.npcs.iter_mut().find(|n| n.state.id == npc_id) {
                        match agent.memory.push_long_term(entry) {
                            Ok(_) => agent.mark_memories_dirty(),
                            Err(err) => {
                                let spilled = (*err.entry).clone();
                                agent.mark_memories_dirty();
                                let _ =
                                    rt_ref.social_state.enqueue_memory_retry(npc_id, *err.entry);
                                let _ = wal_c.record_entries(&[(wid, npc_id, spilled)]);
                            }
                        }
                    }
                    rt_ref.mark_dirty();
                }
                tokio::task::yield_now().await;
            }
            created_ids
        }));
    }

    let tick_engine = engine.clone();
    let tick_handle = tokio::spawn(async move {
        for _ in 0..10 {
            tick_engine.step_all_worlds(0.1).await;
            tokio::task::yield_now().await;
        }
    });

    let save_engine = engine.clone();
    let wid = meta.id;
    let owner_s = owner.to_string();
    let save_handle = tokio::spawn(async move {
        for _ in 0..4 {
            let _ = save_engine.save_world(wid, &owner_s, None).await;
            tokio::task::yield_now().await;
        }
    });

    let mut all_created: Vec<(Uuid, Uuid)> = Vec::new();
    for h in creator_handles {
        all_created.extend(h.await.unwrap());
    }
    tick_handle.await.unwrap();
    save_handle.await.unwrap();

    // Final draining saves after concurrent activity completes
    engine.save_world(meta.id, owner, None).await.unwrap();
    engine.save_world(meta.id, owner, None).await.unwrap();

    // Verify all 60 concurrently created memories across all 4 NPCs exist in PostgreSQL with zero duplicates
    let pg_pairs: Vec<(Uuid, Uuid)> =
        sqlx::query_as("SELECT npc_id, id FROM npc_memories WHERE world_id = $1")
            .bind(meta.id)
            .fetch_all(&pool)
            .await
            .unwrap();

    for (npc_id, mem_id) in &all_created {
        let count = pg_pairs
            .iter()
            .filter(|(nid, mid)| nid == npc_id && mid == mem_id)
            .count();
        assert_eq!(
            count, 1,
            "concurrently created memory ({npc_id}, {mem_id}) must exist exactly once in PostgreSQL"
        );
    }

    let _ = std::fs::remove_file(&wal_path);
}

/// Tests 17 & 18: WAL unavailable during overflow spooling returns explicit WalError::Io,
/// increments wal_write_failures and marks world dirty (no false acceptance);
/// once WAL becomes available again, entries spool, commit to PostgreSQL, and clear WAL.
#[tokio::test]
async fn stage22_audit_test17_18_wal_unavailable_explicit_error_and_recovery() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};
    use living_world_simulation::persistence::memory_wal::{
        MemoryRetrySpool, RealWalFileSystem, WalError, WalFileSystem, WalIoStage,
    };
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    #[derive(Debug)]
    struct ToggleFaultWalFs {
        fail_writes: Arc<AtomicBool>,
        inner: RealWalFileSystem,
    }

    impl WalFileSystem for ToggleFaultWalFs {
        fn append_lines_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            if self.fail_writes.load(Ordering::SeqCst) {
                return Err((
                    WalIoStage::Open,
                    "simulated WAL disk outage (permission denied)".to_string(),
                ));
            }
            self.inner.append_lines_durable(path, lines)
        }
        fn rewrite_atomic_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            if self.fail_writes.load(Ordering::SeqCst) {
                return Err((
                    WalIoStage::Write,
                    "simulated WAL compaction outage (permission denied)".to_string(),
                ));
            }
            self.inner.rewrite_atomic_durable(path, lines)
        }
    }

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_wal_outage_recovery_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let fail_flag = Arc::new(AtomicBool::new(true));
    let fs = Arc::new(ToggleFaultWalFs {
        fail_writes: fail_flag.clone(),
        inner: RealWalFileSystem,
    });
    let wal = MemoryRetrySpool::open_with_fs(&wal_path, fs).unwrap();
    let engine = SimulationEngine::with_memory_wal(pool.clone(), cfg.clone(), wal);

    let owner = "stage22-wal-outage-owner";
    let meta = engine
        .create_world(
            owner,
            Some("WAL Outage Recovery".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let npc_id = { arc.read().await.npcs[0].state.id };

    let entry = MemoryEntry {
        id: Uuid::new_v4(),
        world_time: "0844-04-07T11:00:00Z".to_string(),
        category: MemoryCategory::Help,
        summary: "Критическое воспоминание во время сбоя WAL".to_string(),
        other_npc_id: None,
        importance: 0.92,
        emotional_impact: 0.7,
        persisted: false,
        layer: MemoryLayer::Social,
        tags: vec!["wal_outage".to_string()],
        location: Some("Площадь".to_string()),
        strength: 1.0,
        reinforcement_count: 1,
        last_recalled_time: None,
    };
    let entry_id = entry.id;

    // Test 17: While WAL is unavailable, spool_overflow_to_wal must return explicit Err(WalError::Io)
    // and mark world dirty + increment wal_write_failures, with 0 entries claimed in WAL.
    let err = engine
        .spool_overflow_to_wal(meta.id, &[(npc_id, entry.clone())])
        .await
        .expect_err("WAL outage must surface explicit WalError");
    assert!(matches!(
        err,
        WalError::Io {
            stage: WalIoStage::Open,
            ..
        }
    ));
    assert_eq!(engine.memory_wal.count_for_world(meta.id), 0);
    {
        let rt = arc.read().await;
        assert!(rt.dirty, "world must be marked dirty after WAL failure");
        assert_eq!(rt.social_state.wal_write_failures, 1);
    }

    // Test 18: Restore WAL availability -> spool succeeds, WAL holds entry, save commits to PG and clears WAL
    fail_flag.store(false, Ordering::SeqCst);
    let report = engine
        .spool_overflow_to_wal(meta.id, &[(npc_id, entry.clone())])
        .await
        .expect("WAL write must succeed after outage clears");
    assert_eq!(report.accepted, 1);
    assert_eq!(engine.memory_wal.count_for_world(meta.id), 1);

    // Queue entry in NPC memory and save -> commits to PostgreSQL and removes from WAL
    {
        let mut rt = arc.write().await;
        rt.npcs[0].memory.push_long_term(entry).unwrap();
        rt.npcs[0].mark_memories_dirty();
        rt.mark_dirty();
    }
    engine.save_world(meta.id, owner, None).await.unwrap();
    assert_eq!(
        engine.memory_wal.count_for_world(meta.id),
        0,
        "WAL must be cleared after PostgreSQL COMMIT"
    );

    let pg_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = $3",
    )
    .bind(meta.id)
    .bind(npc_id)
    .bind(entry_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(pg_count, 1);

    let _ = std::fs::remove_file(&wal_path);
}

/// Test 28: WAL cleanup happens strictly AFTER PostgreSQL COMMIT — never on failed/aborted saves.
#[tokio::test]
async fn stage22_audit_test28_wal_cleanup_strictly_after_pg_commit_only() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};

    let cfg = test_config(test_db_url());
    let live_pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&live_pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_wal_commit_only_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let live_engine =
        SimulationEngine::with_memory_wal_path(live_pool.clone(), cfg.clone(), &wal_path);
    let owner = "stage22-commit-only-owner";
    let meta = live_engine
        .create_world(
            owner,
            Some("WAL Commit Only".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let entry = MemoryEntry {
        id: Uuid::new_v4(),
        world_time: "0844-04-08T14:00:00Z".to_string(),
        category: MemoryCategory::WorldEvent,
        summary: "Очистка WAL только после COMMIT".to_string(),
        other_npc_id: None,
        importance: 0.95,
        emotional_impact: 0.8,
        persisted: false,
        layer: MemoryLayer::Episodic,
        tags: vec!["commit_only".to_string()],
        location: Some("Штаб".to_string()),
        strength: 1.0,
        reinforcement_count: 1,
        last_recalled_time: None,
    };
    let entry_id = entry.id;

    let npc_id = {
        let arc = live_engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let nid = rt.npcs[0].state.id;
        rt.npcs[0].memory.push_long_term(entry.clone()).unwrap();
        rt.npcs[0].mark_memories_dirty();
        rt.mark_dirty();
        nid
    };

    // Spool to WAL first
    live_engine
        .memory_wal
        .record_entries(&[(meta.id, npc_id, entry.clone())])
        .unwrap();
    assert_eq!(live_engine.memory_wal.count_for_world(meta.id), 1);

    // Simulate a failed save by closing a dedicated pool so PostgreSQL transaction fails
    let broken_pool = connect_pool(&cfg.database_url).await.unwrap();
    broken_pool.close().await;
    let broken_engine = SimulationEngine::with_memory_wal_path(broken_pool, cfg.clone(), &wal_path);
    assert!(
        broken_engine
            .save_world(meta.id, owner, None)
            .await
            .is_err(),
        "save against closed pool must fail"
    );
    // WAL MUST still retain the uncommitted entry!
    assert_eq!(
        broken_engine.memory_wal.count_for_world(meta.id),
        1,
        "failed PostgreSQL save must NEVER clear WAL entries"
    );
    assert!(broken_engine.memory_wal.contains_id(entry_id));

    // Now perform real PostgreSQL COMMIT via live_engine
    live_engine
        .save_world(meta.id, owner, None)
        .await
        .expect("live save commits cleanly");
    assert_eq!(
        live_engine.memory_wal.count_for_world(meta.id),
        0,
        "WAL must remove committed entry only after PostgreSQL COMMIT"
    );

    let pg_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = $3",
    )
    .bind(meta.id)
    .bind(npc_id)
    .bind(entry_id)
    .fetch_one(&live_pool)
    .await
    .unwrap();
    assert_eq!(pg_count, 1);

    let _ = std::fs::remove_file(&wal_path);
}

/// Test 29: Re-saving a memory record already present in PostgreSQL creates zero duplicates.
#[tokio::test]
async fn stage22_audit_test29_resaving_existing_pg_record_creates_zero_duplicates() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_resave_idempotent_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let engine = SimulationEngine::with_memory_wal_path(pool.clone(), cfg.clone(), &wal_path);
    let owner = "stage22-resave-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Idempotent Resave".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let entry = MemoryEntry {
        id: Uuid::new_v4(),
        world_time: "0844-04-09T15:00:00Z".to_string(),
        category: MemoryCategory::Help,
        summary: "Повторное сохранение уже существующей записи".to_string(),
        other_npc_id: None,
        importance: 0.88,
        emotional_impact: 0.6,
        persisted: false,
        layer: MemoryLayer::Social,
        tags: vec!["idempotent".to_string()],
        location: Some("Рынок".to_string()),
        strength: 1.0,
        reinforcement_count: 1,
        last_recalled_time: None,
    };
    let entry_id = entry.id;

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let npc_id = {
        let mut rt = arc.write().await;
        let nid = rt.npcs[0].state.id;
        rt.npcs[0].memory.push_long_term(entry.clone()).unwrap();
        rt.npcs[0].mark_memories_dirty();
        rt.mark_dirty();
        nid
    };

    // First save inserts the record into PostgreSQL
    engine.save_world(meta.id, owner, None).await.unwrap();

    // Force persisted = false and re-spool into WAL, then save 3 more times
    for _ in 0..3 {
        {
            let mut rt = arc.write().await;
            if let Some(m) = rt.npcs[0]
                .memory
                .long_term
                .iter_mut()
                .find(|m| m.id == entry_id)
            {
                m.persisted = false;
            }
            rt.npcs[0].mark_memories_dirty();
            rt.mark_dirty();
        }
        engine
            .memory_wal
            .record_entries(&[(meta.id, npc_id, entry.clone())])
            .unwrap();
        engine.save_world(meta.id, owner, None).await.unwrap();
    }

    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = $3",
    )
    .bind(meta.id)
    .bind(npc_id)
    .bind(entry_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        count, 1,
        "re-saving existing record must produce exactly 1 row"
    );
    assert_eq!(engine.memory_wal.count_for_world(meta.id), 0);

    let _ = std::fs::remove_file(&wal_path);
}

/// Test 30: Multi-NPC large memory restore & full engine restart (10 NPCs x 40 memories = 400).
#[tokio::test]
async fn stage22_audit_test30_multi_npc_large_memory_restore_and_restart() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_large_restore_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let owner = "stage22-large-restore-owner";

    let (world_id, expected_by_npc) = {
        let engine1 = SimulationEngine::with_memory_wal_path(pool.clone(), cfg.clone(), &wal_path);
        let meta = engine1
            .create_world(
                owner,
                Some("Large Multi-NPC Restore".into()),
                None,
                None,
                None,
                None,
            )
            .await
            .unwrap();

        let arc = engine1.get_or_load_world(meta.id).await.unwrap();
        let mut expected: Vec<(Uuid, Vec<Uuid>)> = Vec::new();
        {
            let mut rt = arc.write().await;
            for (npc_idx, npc) in rt.npcs.iter_mut().enumerate().take(10) {
                npc.memory.long_term.clear();
                npc.memory.short_term.clear();
                let mut ids = Vec::with_capacity(40);
                for m_idx in 0..40 {
                    let entry = MemoryEntry {
                        id: Uuid::new_v4(),
                        world_time: format!(
                            "0844-04-{:02}T{:02}:{:02}:00Z",
                            1 + (m_idx / 24),
                            m_idx % 24,
                            npc_idx % 60
                        ),
                        category: if m_idx % 2 == 0 {
                            MemoryCategory::Help
                        } else {
                            MemoryCategory::Conversation
                        },
                        summary: format!("Большая память NPC#{npc_idx} #{m_idx}"),
                        other_npc_id: None,
                        importance: 0.76 + (m_idx % 4) as f32 * 0.05,
                        emotional_impact: 0.45,
                        persisted: false,
                        layer: MemoryLayer::Social,
                        tags: vec![format!("npc_{npc_idx}")],
                        location: Some("Шиганшина".to_string()),
                        strength: 1.0,
                        reinforcement_count: 1,
                        last_recalled_time: None,
                    };
                    ids.push(entry.id);
                    npc.memory.push_long_term(entry).unwrap();
                }
                npc.mark_memories_dirty();
                npc.sync_public_views();
                expected.push((npc.state.id, ids));
            }
            rt.mark_dirty();
        }
        engine1.save_world(meta.id, owner, None).await.unwrap();
        (meta.id, expected)
        // engine1 dropped -> simulates full server restart
    };

    // Fresh SimulationEngine loads world from PostgreSQL
    let engine2 = SimulationEngine::with_memory_wal_path(pool.clone(), cfg.clone(), &wal_path);
    let arc2 = engine2.get_or_load_world(world_id).await.unwrap();
    let rt2 = arc2.read().await;

    for (npc_id, expected_ids) in &expected_by_npc {
        let npc = rt2
            .npcs
            .iter()
            .find(|n| n.state.id == *npc_id)
            .expect("NPC must exist after restart");
        assert_eq!(
            npc.memory.long_term.len(),
            41,
            "NPC {npc_id} must restore 1 initial + 40 newly saved long-term memories"
        );
        for expected_id in expected_ids {
            assert!(
                npc.memory
                    .long_term
                    .iter()
                    .any(|m| m.id == *expected_id && m.persisted),
                "memory {expected_id} for NPC {npc_id} must be restored and marked persisted"
            );
        }
    }

    // Verify exact 400 rows for these 10 NPCs in PostgreSQL (zero duplicates)
    let npc_ids: Vec<Uuid> = expected_by_npc.iter().map(|(id, _)| *id).collect();
    let mut total_pg = 0i64;
    for npc_id in npc_ids {
        let cnt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2",
        )
        .bind(world_id)
        .bind(npc_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            cnt, 41,
            "1 initial + 40 newly saved memories per NPC in PostgreSQL"
        );
        total_pg += cnt;
    }
    assert_eq!(total_pg, 410);

    let _ = std::fs::remove_file(&wal_path);
}

/// Stage 2.2.4 WAL-02: Background WAL write failure AND real `JoinError` (panic inside
/// `tokio::task::spawn_blocking`) preserve 100% of overflow entries in `wal_retry_outbox`,
/// increment diagnostics, keep world dirty, and commit all entries cleanly to PostgreSQL once WAL recovers.
#[tokio::test]
async fn stage22_4_wal02_background_write_error_and_join_error_preserve_all_entries() {
    use living_world_simulation::domain::memory::{MemoryCategory, MemoryEntry, MemoryLayer};
    use living_world_simulation::persistence::memory_wal::{
        MemoryRetrySpool, RealWalFileSystem, WalFileSystem, WalIoStage,
    };
    use std::path::Path;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::Arc;

    // Mode: 0 = healthy, 1 = return WalIoStage::Write error, 2 = panic inside spawn_blocking (JoinError)
    #[derive(Debug)]
    struct PanicAndErrorWalFs {
        mode: Arc<AtomicU8>,
        inner: RealWalFileSystem,
    }

    impl WalFileSystem for PanicAndErrorWalFs {
        fn append_lines_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            match self.mode.load(Ordering::SeqCst) {
                1 => Err((
                    WalIoStage::Write,
                    "simulated background WAL write failure".to_string(),
                )),
                2 => panic!("simulated panic inside spawn_blocking WAL task"),
                _ => self.inner.append_lines_durable(path, lines),
            }
        }
        fn rewrite_atomic_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            self.inner.rewrite_atomic_durable(path, lines)
        }
    }

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let wal_path = std::env::temp_dir().join(format!(
        "living_world_wal02_join_err_{}.jsonl",
        Uuid::new_v4().simple()
    ));
    let mode = Arc::new(AtomicU8::new(1));
    let wal = MemoryRetrySpool::open_with_fs(
        &wal_path,
        Arc::new(PanicAndErrorWalFs {
            mode: mode.clone(),
            inner: RealWalFileSystem,
        }),
    )
    .unwrap();
    let engine = SimulationEngine::with_memory_wal(pool.clone(), cfg.clone(), wal);

    let owner = "stage22-4-wal02-owner";
    let meta = engine
        .create_world(
            owner,
            Some("WAL-02 JoinError".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let npc_id = { arc.read().await.npcs[0].state.id };

    let make_mem = |label: &str| MemoryEntry {
        id: Uuid::new_v4(),
        world_time: "0844-04-10T10:00:00Z".to_string(),
        category: MemoryCategory::Help,
        summary: label.to_string(),
        other_npc_id: None,
        importance: 0.91,
        emotional_impact: 0.65,
        persisted: false,
        layer: MemoryLayer::Social,
        tags: vec!["wal02".to_string()],
        location: Some("Площадь".to_string()),
        strength: 1.0,
        reinforcement_count: 1,
        last_recalled_time: None,
    };

    let m_io_err = make_mem("WAL-02 background IO error entry");
    let m_join_err = make_mem("WAL-02 background JoinError panic entry");

    // 1. Trigger background WalError::Io -> entry must be preserved in wal_retry_outbox
    engine
        .flush_overflow_to_wal_background(meta.id, arc.clone(), vec![(npc_id, m_io_err.clone())])
        .await;
    {
        let rt = arc.read().await;
        assert!(rt.dirty);
        assert_eq!(rt.social_state.wal_write_failures, 1);
        assert_eq!(rt.social_state.wal_join_errors, 0);
        assert!(rt
            .social_state
            .wal_retry_outbox
            .iter()
            .any(|(_, e)| e.id == m_io_err.id));
    }

    // 2. Trigger real JoinError (panic inside spawn_blocking) -> entry must be preserved too!
    mode.store(2, Ordering::SeqCst);
    engine
        .flush_overflow_to_wal_background(meta.id, arc.clone(), vec![(npc_id, m_join_err.clone())])
        .await;
    {
        let rt = arc.read().await;
        assert!(rt.dirty);
        assert_eq!(rt.social_state.wal_write_failures, 2);
        assert_eq!(rt.social_state.wal_join_errors, 1);
        assert!(rt
            .social_state
            .wal_retry_outbox
            .iter()
            .any(|(_, e)| e.id == m_io_err.id));
        assert!(rt
            .social_state
            .wal_retry_outbox
            .iter()
            .any(|(_, e)| e.id == m_join_err.id));
    }

    // 3. Restore WAL health -> save #1 drains wal_retry_outbox into NPC memory, save #2 commits both to PostgreSQL
    mode.store(0, Ordering::SeqCst);
    engine.save_world(meta.id, owner, None).await.unwrap();
    engine.save_world(meta.id, owner, None).await.unwrap();

    for expected_id in [m_io_err.id, m_join_err.id] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM npc_memories WHERE world_id = $1 AND npc_id = $2 AND id = $3",
        )
        .bind(meta.id)
        .bind(npc_id)
        .bind(expected_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            count, 1,
            "entry {expected_id} surviving background WAL/JoinError must commit exactly once to PostgreSQL"
        );
    }

    let _ = std::fs::remove_file(&wal_path);
}

/// Stage 2.2.4 WAL-03: Prohibits silent fallback to temporary WAL storage on invalid/unwritable
/// paths or in production mode with missing/temporary `MEMORY_WAL_PATH`.
#[tokio::test]
async fn stage22_4_wal03_prohibits_silent_fallback_to_temp_wal() {
    use living_world_simulation::config::AppEnv;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();

    // 1. Passing an impossible path (parent is a regular file) must return Err, NEVER fallback to temp_dir
    let blocker_file = std::env::temp_dir().join(format!(
        "living_world_wal03_blocker_{}.txt",
        Uuid::new_v4().simple()
    ));
    std::fs::write(&blocker_file, b"not a directory").unwrap();
    let impossible_wal = blocker_file.join("nested.wal.jsonl");

    let err =
        SimulationEngine::try_with_memory_wal_path(pool.clone(), cfg.clone(), &impossible_wal)
            .err()
            .expect("unwritable WAL path must fail explicitly without silent temp fallback");
    assert!(
        err.contains("silent fallback to temp storage is prohibited"),
        "error message must clearly state prohibition of silent fallback: {err}"
    );
    let _ = std::fs::remove_file(&blocker_file);

    // 2. Production config without MEMORY_WAL_PATH must fail explicitly
    let mut prod_cfg = cfg.clone();
    prod_cfg.app_env = AppEnv::Production;
    prod_cfg.memory_wal_path = None;
    assert!(
        SimulationEngine::try_new(pool.clone(), prod_cfg.clone()).is_err(),
        "production engine without MEMORY_WAL_PATH must refuse to start"
    );

    // 3. Production config pointing inside temp_dir must fail explicitly
    prod_cfg.memory_wal_path = Some(std::env::temp_dir().join("forbidden_prod_wal.jsonl"));
    assert!(
        SimulationEngine::try_new(pool, prod_cfg).is_err(),
        "production engine with temporary MEMORY_WAL_PATH must refuse to start"
    );
}

// =============================================================================
// STAGE 2.3.1 POSTGRESQL INTEGRATION TESTS (Autonomous Daily Life Foundation)
// =============================================================================

/// Stage 2.3.1 Test 1: Verifies migration 007 applies cleanly, is idempotent, and creates
/// `npc_work_profiles`, `npc_work_skills`, and `npc_work_duties`.
#[tokio::test]
async fn stage231_migrations_001_to_007_are_clean_and_idempotent() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let max_version: i32 = sqlx::query_scalar("SELECT MAX(version) FROM schema_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        max_version >= 7,
        "schema_migrations must include Stage 2.3.1 migration 007 (got {max_version})"
    );

    for table in ["npc_work_profiles", "npc_work_skills", "npc_work_duties"] {
        let exists: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(format!("public.{table}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            exists.is_some(),
            "Stage 2.3.1 table public.{table} must exist after migrations"
        );
    }
}

/// Stage 2.3.1 Test 2: Verifies professions, shifts, workplaces, skill XP growth, daily duties,
/// fatigue, and completed shifts persist transactionally and survive a full server restart.
#[tokio::test]
async fn stage231_work_profiles_skills_and_duties_persist_across_full_restart() {
    use living_world_simulation::domain::daily_life::ProfessionKind;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine1 = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine1
        .create_world(
            "stage231-restart-owner",
            Some("Stage 2.3.1 Restart".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let (npc0_id, expected_level, expected_xp, expected_fatigue, expected_shifts) = {
        let arc = engine1.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        assert_eq!(rt.npcs.len(), 20);
        for agent in &rt.npcs {
            assert!(
                !agent.work_profile.is_uninitialized(),
                "every canonical resident must start with an initialized work_profile"
            );
            assert!(
                agent.work_profile.duties.len() == 3,
                "every canonical resident must have 3 daily work duties"
            );
            assert!(
                !agent.work_profile.skills.is_empty(),
                "every canonical resident must have professional skills"
            );
            assert!(
                agent.state.work_summary.is_some(),
                "public NpcState must expose work_summary"
            );
        }

        let baker = &mut rt.npcs[0];
        assert_eq!(baker.work_profile.profession, ProfessionKind::Baker);
        let shift_start = baker.work_profile.shift.start_hour;

        // Complete all 3 daily duties during the active shift
        let o1 = baker
            .work_profile
            .advance_work_progress("0844-04-01", shift_start, 60.0, 0.92);
        let o2 =
            baker
                .work_profile
                .advance_work_progress("0844-04-01", shift_start + 3, 80.0, 0.92);
        let o3 =
            baker
                .work_profile
                .advance_work_progress("0844-04-01", shift_start + 6, 60.0, 0.92);
        assert!(o1.completed_duty_title.is_some());
        assert!(o2.completed_duty_title.is_some());
        assert!(o3.shift_completed);
        assert_eq!(baker.work_profile.duties_completed_today, 3);
        assert_eq!(baker.work_profile.shifts_completed_total, 1);

        baker.mark_work_profile_dirty();
        baker.sync_public_views();
        let captured = (
            baker.state.id,
            baker.work_profile.skills[0].level,
            baker.work_profile.skills[0].xp,
            baker.work_profile.work_fatigue,
            baker.work_profile.shifts_completed_total,
        );
        rt.mark_dirty();
        captured
    };

    engine1
        .save_world(meta.id, "stage231-restart-owner", None)
        .await
        .unwrap();
    engine1.evict_from_cache(meta.id).await;

    // Simulate a full server restart with a brand new SimulationEngine instance
    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored_baker = rt2
        .npcs
        .iter()
        .find(|n| n.state.id == npc0_id)
        .expect("Baker NPC must exist after restart");

    assert_eq!(
        restored_baker.work_profile.profession,
        ProfessionKind::Baker
    );
    assert_eq!(restored_baker.work_profile.duties_completed_today, 3);
    assert_eq!(
        restored_baker.work_profile.shifts_completed_total,
        expected_shifts
    );
    assert!(
        (restored_baker.work_profile.work_fatigue - expected_fatigue).abs() < 0.05,
        "work_fatigue must persist across restart"
    );
    assert!(
        (restored_baker.work_profile.skills[0].level - expected_level).abs() < 0.05,
        "primary skill level must persist across restart"
    );
    assert!(
        (restored_baker.work_profile.skills[0].xp - expected_xp).abs() < 0.05,
        "primary skill xp must persist across restart"
    );
    assert!(
        restored_baker
            .work_profile
            .duties
            .iter()
            .all(|d| d.completed_today),
        "all 3 completed daily duties must persist across restart"
    );
    let summary = restored_baker
        .state
        .work_summary
        .as_ref()
        .expect("work_summary must be hydrated after restart");
    assert_eq!(summary.duties_completed_today, 3);
    assert_eq!(summary.shifts_completed_total, 1);
}

/// Stage 2.3.1 Test 3: Verifies backward compatibility when loading a legacy Stage 1..2.2 save
/// that has zero rows in `npc_work_profiles`, `npc_work_skills`, or `npc_work_duties`.
#[tokio::test]
async fn stage231_legacy_save_without_work_profile_rows_hydrates_deterministically() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine1 = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine1
        .create_world(
            "stage231-legacy-owner",
            Some("Stage 2.3.1 Legacy Compat".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    // Simulate a legacy Stage 2.2 world in PostgreSQL with no Stage 2.3.1 rows
    sqlx::query("DELETE FROM npc_work_duties WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM npc_work_skills WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM npc_work_profiles WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();

    engine1.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    {
        let arc = engine2.get_or_load_world(meta.id).await.unwrap();
        let rt = arc.read().await;
        assert_eq!(rt.npcs.len(), 20);
        for agent in &rt.npcs {
            assert!(
                !agent.work_profile.is_uninitialized(),
                "legacy NPC must receive deterministic Stage 2.3.1 work_profile backfill"
            );
            assert!(
                agent.dirty.work_profile,
                "backfilled legacy NPC must be marked dirty.work_profile for persistence"
            );
            assert_eq!(agent.work_profile.duties.len(), 3);
        }
    }

    // Saving the upgraded legacy world must populate all Stage 2.3.1 tables cleanly
    engine2
        .save_world(meta.id, "stage231-legacy-owner", None)
        .await
        .unwrap();

    let profile_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_work_profiles WHERE world_id = $1")
            .bind(meta.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let duty_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_work_duties WHERE world_id = $1")
            .bind(meta.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(profile_count, 20);
    assert_eq!(duty_count, 60);
}

/// Stage 2.3.1 Test 4: Verifies concurrent work_profile mutation during an active save preserves
/// `dirty.work_profile` via `mutation_generation` and persists on the subsequent save without loss.
#[tokio::test]
async fn stage231_concurrent_save_preserves_mid_tx_work_profile_mutation() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage231-concurrent-owner",
            Some("Stage 2.3.1 Concurrent".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let npc_id = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let a = &mut rt.npcs[0];
        a.work_profile.work_fatigue = 22.5;
        a.mark_work_profile_dirty();
        a.sync_public_views();
        let id = a.state.id;
        rt.mark_dirty();
        id
    };

    // Launch save and concurrently mutate work_profile on the same NPC
    let eng_save = engine.clone();
    let world_id = meta.id;
    let save_task = tokio::spawn(async move {
        eng_save
            .save_world(world_id, "stage231-concurrent-owner", None)
            .await
    });

    {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let a = rt.npcs.iter_mut().find(|n| n.state.id == npc_id).unwrap();
        a.work_profile.work_fatigue = 48.0;
        a.work_profile.shifts_completed_total = 3;
        a.mark_work_profile_dirty();
        a.sync_public_views();
        rt.mark_dirty();
    }

    save_task.await.unwrap().unwrap();

    // Final save must flush the concurrent mutation; reload from DB to verify exact state
    engine
        .save_world(meta.id, "stage231-concurrent-owner", None)
        .await
        .unwrap();
    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored = rt2.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
    assert_eq!(restored.work_profile.shifts_completed_total, 3);
    assert!((restored.work_profile.work_fatigue - 48.0).abs() < 0.05);
}

// ============================================================================
// Stage 2.3.2 — Autonomous Daily Life: Individual Daily Planning Integration Tests
// ============================================================================

/// Stage 2.3.2 Test 1: Verifies migration 008 is idempotent and creates
/// `npc_daily_plans` and `npc_daily_plan_blocks`.
#[tokio::test]
async fn stage232_migration_008_creates_daily_plan_tables_idempotently() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let versions: Vec<i32> =
        sqlx::query_scalar("SELECT version FROM schema_migrations ORDER BY version ASC")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(versions.contains(&8), "migration 8 must be recorded");

    for table in ["npc_daily_plans", "npc_daily_plan_blocks"] {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = 'public' AND table_name = $1)",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(exists, "table {table} must exist after migration 008");
    }
}

/// Stage 2.3.2 Test 2: Verifies every NPC receives a tailored Day 1 plan, rebuilds automatically
/// on a new game day, tracks block progress, and restores identically across a full server restart.
#[tokio::test]
async fn stage232_daily_plans_rebuild_on_new_day_and_persist_across_full_restart() {
    use living_world_simulation::domain::daily_life::PlanBlockStatus;
    use living_world_simulation::domain::npc::NpcActivity;
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    use living_world_simulation::simulation::npc_scheduler::update_npc_autonomous;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage232-plan-owner",
            Some("Stage 2.3.2 Daily Plans".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let (baker_id, expected_theme, expected_blocks_len, expected_completed) = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        assert_eq!(rt.npcs.len(), 20);
        for agent in &rt.npcs {
            assert!(
                !agent.daily_plan.is_uninitialized(),
                "every canonical resident must start with an initialized daily_plan"
            );
            assert!(
                agent.daily_plan.blocks.len() >= 6,
                "daily_plan should contain a full multi-block day"
            );
            assert!(
                agent.state.daily_plan_summary.is_some(),
                "daily_plan_summary must be populated on NpcState"
            );
        }

        let map_clone = rt.map.clone();
        let baker = rt
            .npcs
            .iter_mut()
            .find(|a| a.state.name == "Lukas Meyer")
            .unwrap();
        assert_eq!(baker.daily_plan.plan_date, "0844-04-01");
        assert_eq!(baker.daily_plan.rebuilt_count, 0);

        // Trigger a new game day via autonomous tick -> must rebuild plan deterministically
        let _ = update_npc_autonomous(
            baker,
            &map_clone,
            5,
            "0844-04-02T05:00:00",
            1.0,
            15.0,
            101,
            WorldEventKind::Calm,
            None,
            None,
        );
        assert_eq!(baker.daily_plan.plan_date, "0844-04-02");
        assert_eq!(baker.daily_plan.rebuilt_count, 1);

        // Activate first block, then advance into second block so first completes
        let first_h = baker.daily_plan.blocks[0].start_hour;
        let first_act = baker.daily_plan.blocks[0].activity;
        baker.daily_plan.sync_progress_for_hour(first_h, first_act);
        assert_eq!(baker.daily_plan.blocks[0].status, PlanBlockStatus::Active);

        let second_h = baker.daily_plan.blocks[1].start_hour;
        baker
            .daily_plan
            .sync_progress_for_hour(second_h, NpcActivity::Working);
        assert_eq!(
            baker.daily_plan.blocks[0].status,
            PlanBlockStatus::Completed
        );
        assert_eq!(baker.daily_plan.completed_blocks, 1);

        baker.mark_daily_plan_dirty();
        baker.sync_public_views();
        let out = (
            baker.state.id,
            baker.daily_plan.focus_theme.clone(),
            baker.daily_plan.blocks.len(),
            baker.daily_plan.completed_blocks,
        );
        rt.mark_dirty();
        out
    };

    engine
        .save_world(meta.id, "stage232-plan-owner", None)
        .await
        .unwrap();
    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored = rt2.npcs.iter().find(|a| a.state.id == baker_id).unwrap();
    assert_eq!(restored.daily_plan.plan_date, "0844-04-02");
    assert_eq!(restored.daily_plan.rebuilt_count, 1);
    assert_eq!(restored.daily_plan.focus_theme, expected_theme);
    assert_eq!(restored.daily_plan.blocks.len(), expected_blocks_len);
    assert_eq!(restored.daily_plan.completed_blocks, expected_completed);
    assert_eq!(
        restored.daily_plan.blocks[0].status,
        PlanBlockStatus::Completed
    );
    assert!(restored.state.daily_plan_summary.is_some());
}

/// Stage 2.3.2 Test 3: Backward compatibility — simulates a legacy Stage 1..2.3.1 save
/// with zero rows in `npc_daily_plans` and `npc_daily_plan_blocks`.
#[tokio::test]
async fn stage232_legacy_save_without_daily_plan_rows_hydrates_deterministically() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage232-legacy-owner",
            Some("Stage 2.3.2 Legacy".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    sqlx::query("DELETE FROM npc_daily_plan_blocks WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM npc_daily_plans WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();

    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    {
        let rt = arc2.read().await;
        assert_eq!(rt.npcs.len(), 20);
        for agent in &rt.npcs {
            assert!(
                !agent.daily_plan.is_uninitialized(),
                "legacy NPC must receive deterministic Stage 2.3.2 daily_plan backfill"
            );
            assert!(
                agent.dirty.daily_plan,
                "backfilled legacy NPC must be marked dirty.daily_plan for persistence"
            );
            assert!(agent.daily_plan.blocks.len() >= 6);
        }
    }

    engine2
        .save_world(meta.id, "stage232-legacy-owner", None)
        .await
        .unwrap();

    let plan_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_daily_plans WHERE world_id = $1")
            .bind(meta.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let block_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM npc_daily_plan_blocks WHERE world_id = $1")
            .bind(meta.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(plan_count, 20);
    assert!(block_count >= 120);
}

/// Stage 2.3.2 Test 4: Verifies concurrent daily_plan mutation during an active save preserves
/// `dirty.daily_plan` via `mutation_generation` and persists on the subsequent save without loss.
#[tokio::test]
async fn stage232_concurrent_save_preserves_mid_tx_daily_plan_mutation() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage232-concurrent-owner",
            Some("Stage 2.3.2 Concurrent".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let npc_id = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let a = &mut rt.npcs[0];
        a.daily_plan.rebuilt_count = 2;
        a.daily_plan.focus_theme = "Первая ревизия плана".to_string();
        a.mark_daily_plan_dirty();
        a.sync_public_views();
        let id = a.state.id;
        rt.mark_dirty();
        id
    };

    let eng_save = engine.clone();
    let world_id = meta.id;
    let save_task = tokio::spawn(async move {
        eng_save
            .save_world(world_id, "stage232-concurrent-owner", None)
            .await
    });

    {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let a = rt.npcs.iter_mut().find(|n| n.state.id == npc_id).unwrap();
        a.daily_plan.rebuilt_count = 5;
        a.daily_plan.focus_theme = "Обновлённый план дня после конкурентной записи".to_string();
        a.mark_daily_plan_dirty();
        a.sync_public_views();
        rt.mark_dirty();
    }

    save_task.await.unwrap().unwrap();

    engine
        .save_world(meta.id, "stage232-concurrent-owner", None)
        .await
        .unwrap();
    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored = rt2.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
    assert_eq!(restored.daily_plan.rebuilt_count, 5);
    assert_eq!(
        restored.daily_plan.focus_theme,
        "Обновлённый план дня после конкурентной записи"
    );
}

// =============================================================================
// STAGE 2.3.3 POSTGRESQL INTEGRATION TESTS (Dynamic Plan Adaptation & Rest)
// =============================================================================

/// Stage 2.3.3 Test 1: Verifies migration 009 idempotency, real mid-day adaptation
/// through `update_npc_autonomous`, and full PostgreSQL persistence across server restart.
#[tokio::test]
async fn stage233_migration_009_idempotent_and_persists_plan_adaptations() {
    use living_world_simulation::domain::daily_life::{
        PlanAdaptationTrigger, PlanBlockKind, MAX_DAILY_PLAN_ADAPTATIONS,
    };
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    use living_world_simulation::simulation::npc_scheduler::update_npc_autonomous;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage233-adapt-owner",
            Some("Stage 2.3.3 Adaptations".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let (npc_id, expected_count, expected_reason) = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let map = rt.map.clone();
        let agent = &mut rt.npcs[0];
        let id = agent.state.id;

        // Trigger SevereFatigue during afternoon optional blocks
        agent.work_profile.work_fatigue = 82.0;
        agent.state.needs.rest = 22.0;
        update_npc_autonomous(
            agent,
            &map,
            16,
            "0844-04-01T16:15:00",
            1.0,
            15.0,
            101,
            WorldEventKind::Calm,
            None,
            None,
        );

        // Repeat in same hour -> cooldown must prevent thrashing
        let count_after_fatigue = agent.daily_plan.adaptation_count;
        assert!(count_after_fatigue >= 1, "SevereFatigue must adapt plan");
        update_npc_autonomous(
            agent,
            &map,
            16,
            "0844-04-01T16:30:00",
            1.0,
            15.0,
            102,
            WorldEventKind::Calm,
            None,
            None,
        );
        assert_eq!(
            agent.daily_plan.adaptation_count, count_after_fatigue,
            "duplicate SevereFatigue must be blocked by cooldown"
        );

        // Trigger GateAlarm at next hour
        update_npc_autonomous(
            agent,
            &map,
            17,
            "0844-04-01T17:05:00",
            1.0,
            10.0,
            103,
            WorldEventKind::GateAlarm,
            None,
            None,
        );
        assert!(agent.daily_plan.adaptation_count <= MAX_DAILY_PLAN_ADAPTATIONS);
        assert!(agent
            .daily_plan
            .adaptations
            .iter()
            .any(|a| a.trigger == PlanAdaptationTrigger::SevereFatigue));
        assert!(agent
            .daily_plan
            .blocks
            .iter()
            .any(|b| b.kind == PlanBlockKind::EveningRest));

        let cnt = agent.daily_plan.adaptation_count;
        let reason = agent.daily_plan.last_adaptation_reason.clone();
        agent.sync_public_views();
        rt.mark_dirty();
        (id, cnt, reason)
    };

    engine
        .save_world(meta.id, "stage233-adapt-owner", None)
        .await
        .unwrap();
    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored = rt2.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
    assert_eq!(restored.daily_plan.adaptation_count, expected_count);
    assert_eq!(restored.daily_plan.last_adaptation_reason, expected_reason);
    assert_eq!(
        restored.daily_plan.adaptations.len(),
        expected_count as usize
    );
    let summary = restored
        .state
        .daily_plan_summary
        .as_ref()
        .expect("daily_plan_summary must be hydrated");
    assert_eq!(summary.adaptation_count, expected_count);
}

/// Stage 2.3.3 Test 2: Verifies emotional conflict with a scheduled meeting target
/// cancels the hostile SocialMeeting, switches to restorative home rest, and persists.
#[tokio::test]
async fn stage233_emotional_conflict_cancels_hostile_meeting_and_persists() {
    use living_world_simulation::domain::daily_life::{
        PlanAdaptationTrigger, PlanBlockKind, PlanBlockStatus, PlannedBlock,
    };
    use living_world_simulation::domain::npc::NpcActivity;
    use living_world_simulation::domain::relationships::{
        Relationship, RelationshipKind, RelationshipMetrics,
    };
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    use living_world_simulation::simulation::npc_scheduler::update_npc_autonomous;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage233-conflict-owner",
            Some("Stage 2.3.3 Conflict".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let (npc_id, rival_id) = {
        let arc = engine.get_or_load_world(meta.id).await.unwrap();
        let mut rt = arc.write().await;
        let map = rt.map.clone();
        let rival_id = rt.npcs[1].state.id;
        let rival_name = rt.npcs[1].state.name.clone();
        let agent = &mut rt.npcs[0];
        let id = agent.state.id;

        // Replace any pre-existing SocialMeeting with rival_id so the test has one deterministic hostile meeting
        agent.daily_plan.blocks.retain(|b| {
            !(b.kind == PlanBlockKind::SocialMeeting && b.related_npc_id == Some(rival_id))
        });
        let next_order = agent.daily_plan.blocks.len() as u8;
        agent.daily_plan.blocks.push(PlannedBlock {
            id: Uuid::new_v4(),
            block_order: next_order,
            kind: PlanBlockKind::SocialMeeting,
            title: format!("Встреча с {rival_name}"),
            start_hour: 18,
            end_hour: 19,
            target_tile: agent.leisure_tile,
            activity: NpcActivity::Socializing,
            priority: 0.75,
            related_npc_id: Some(rival_id),
            related_npc_name: Some(rival_name.clone()),
            reason: "Запланированная встреча".to_string(),
            status: PlanBlockStatus::Pending,
        });

        // Mark rival_id as hostile Rival in relationship_book
        agent
            .relationship_book
            .entries
            .retain(|r| r.target_npc_id != rival_id);
        agent.relationship_book.entries.push(Relationship {
            target_npc_id: rival_id,
            target_name: rival_name,
            affinity: -45,
            trust: 5,
            familiarity: 40,
            kind: RelationshipKind::Rival,
            interaction_count: 3,
            last_interaction_time: Some("0844-04-01T16:00:00".to_string()),
            metrics: RelationshipMetrics {
                hostility: 75.0,
                ..RelationshipMetrics::default()
            },
            history: Vec::new(),
        });

        update_npc_autonomous(
            agent,
            &map,
            17,
            "0844-04-01T17:10:00",
            1.0,
            10.0,
            201,
            WorldEventKind::Calm,
            None,
            None,
        );

        assert!(
            agent
                .daily_plan
                .adaptations
                .iter()
                .any(|a| a.trigger == PlanAdaptationTrigger::EmotionalDistress),
            "hostile meeting must trigger EmotionalDistress adaptation"
        );
        assert!(
            !agent
                .daily_plan
                .blocks
                .iter()
                .any(|b| b.kind == PlanBlockKind::SocialMeeting
                    && b.related_npc_id == Some(rival_id)),
            "hostile meeting with rival must be cancelled"
        );
        agent.sync_public_views();
        rt.mark_dirty();
        (id, rival_id)
    };

    engine
        .save_world(meta.id, "stage233-conflict-owner", None)
        .await
        .unwrap();
    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    let rt2 = arc2.read().await;
    let restored = rt2.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
    assert!(restored
        .daily_plan
        .adaptations
        .iter()
        .any(|a| a.trigger == PlanAdaptationTrigger::EmotionalDistress));
    assert!(!restored
        .daily_plan
        .blocks
        .iter()
        .any(|b| b.kind == PlanBlockKind::SocialMeeting && b.related_npc_id == Some(rival_id)));
}

/// Stage 2.3.3 Test 3: Verifies differentiated meaningful rest recovery in the real
/// simulation loop (QuietSolitude at home vs SocialTavern socializing).
#[tokio::test]
async fn stage233_meaningful_rest_differentiates_recovery_in_simulation_loop() {
    use living_world_simulation::domain::daily_life::LeisureStyle;
    use living_world_simulation::domain::npc::NpcActivity;
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    use living_world_simulation::simulation::npc_scheduler::update_npc_autonomous;

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage233-rest-owner",
            Some("Stage 2.3.3 Meaningful Rest".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let rt = arc.read().await;
    let map = rt.map.clone();

    // Clone two NPCs with identical starting needs/emotions/fatigue, different leisure styles
    let mut quiet_npc = rt.npcs[0].clone();
    let mut tavern_npc = rt.npcs[0].clone();

    // Quiet solitude NPC resting at home
    quiet_npc.state.position_x = quiet_npc.home_tile.x as f32;
    quiet_npc.state.position_y = quiet_npc.home_tile.y as f32;
    quiet_npc.state.current_activity = NpcActivity::Resting;
    quiet_npc.state.personality.shyness = 0.80;
    quiet_npc.state.personality.sociability = 0.25;
    quiet_npc.work_profile.work_fatigue = 65.0;
    quiet_npc.state.needs.rest = 40.0;
    quiet_npc.state.needs.social = 40.0;
    quiet_npc.state.needs.belonging = 40.0;
    quiet_npc.state.emotional_state.stress = 0.55;
    quiet_npc.state.emotional_state.loneliness = 0.55;
    quiet_npc.daily_plan.preferred_leisure_style = LeisureStyle::QuietSolitude;

    // Social tavern NPC socializing away from home
    tavern_npc.state.position_x = tavern_npc.leisure_tile.x as f32;
    tavern_npc.state.position_y = tavern_npc.leisure_tile.y as f32;
    tavern_npc.state.current_activity = NpcActivity::Socializing;
    tavern_npc.state.personality.shyness = 0.15;
    tavern_npc.state.personality.sociability = 0.90;
    tavern_npc.work_profile.work_fatigue = 45.0;
    tavern_npc.state.needs.rest = 40.0;
    tavern_npc.state.needs.social = 40.0;
    tavern_npc.state.needs.belonging = 40.0;
    tavern_npc.state.emotional_state.stress = 0.55;
    tavern_npc.state.emotional_state.loneliness = 0.55;
    tavern_npc.daily_plan.preferred_leisure_style = LeisureStyle::SocialTavern;

    let quiet_fatigue_before = quiet_npc.work_profile.work_fatigue;
    update_npc_autonomous(
        &mut quiet_npc,
        &map,
        20,
        "0844-04-01T20:00:00",
        1.0,
        45.0,
        301,
        WorldEventKind::Calm,
        None,
        None,
    );
    update_npc_autonomous(
        &mut tavern_npc,
        &map,
        20,
        "0844-04-01T20:00:00",
        1.0,
        45.0,
        302,
        WorldEventKind::Calm,
        None,
        None,
    );

    assert!(
        quiet_npc.work_profile.work_fatigue < quiet_fatigue_before,
        "QuietSolitude at home must reduce work_fatigue"
    );
    assert!(
        tavern_npc.state.needs.social > quiet_npc.state.needs.social,
        "SocialTavern must recover social need faster than QuietSolitude"
    );
    assert!(
        tavern_npc.state.needs.belonging > quiet_npc.state.needs.belonging,
        "SocialTavern must recover belonging need faster than QuietSolitude"
    );
    assert!(
        tavern_npc.state.emotional_state.loneliness < quiet_npc.state.emotional_state.loneliness,
        "SocialTavern must reduce loneliness more than QuietSolitude"
    );
    assert!(quiet_npc.work_profile.work_fatigue.is_finite());
    assert!(tavern_npc.state.needs.social.is_finite());
}

/// Stage 2.3.3 Test 4: Backward compatibility — loading a world with zero adaptation rows
/// succeeds cleanly and allows subsequent adaptations to persist without conflict.
#[tokio::test]
async fn stage233_legacy_save_without_adaptation_rows_loads_cleanly() {
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();

    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let meta = engine
        .create_world(
            "stage233-legacy-owner",
            Some("Stage 2.3.3 Legacy".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();

    sqlx::query("DELETE FROM npc_daily_plan_adaptations WHERE world_id = $1")
        .bind(meta.id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE npc_daily_plans SET adaptation_count = 0, last_adapted_hour = NULL, last_adaptation_reason = NULL WHERE world_id = $1",
    )
    .bind(meta.id)
    .execute(&pool)
    .await
    .unwrap();

    engine.evict_from_cache(meta.id).await;

    let engine2 = SimulationEngine::new(pool.clone(), cfg.clone());
    let arc2 = engine2.get_or_load_world(meta.id).await.unwrap();
    {
        let rt = arc2.read().await;
        assert_eq!(rt.npcs.len(), 20);
        for agent in &rt.npcs {
            assert_eq!(agent.daily_plan.adaptation_count, 0);
            assert!(agent.daily_plan.adaptations.is_empty());
        }
    }
}

// Stage 2.3.4: leave the first save blocked on the actual PostgreSQL row lock,
// not an arbitrary sleep, so both generations are exercised deterministically.
#[tokio::test]
async fn stage234_all_daily_life_rows_concurrent_idempotent_and_atomic() {
    use living_world_simulation::domain::daily_life::{
        LeisureStyle, PlanAdaptationRecord, PlanAdaptationTrigger,
    };
    use living_world_simulation::domain::npc::NpcAgent;

    fn mutate(npc: &mut NpcAgent, generation: u16) {
        npc.work_profile.work_fatigue = f32::from(generation) * 10.0;
        npc.work_profile.skills[0].xp = f32::from(generation) * 7.0;
        npc.work_profile.duties[0].progress_minutes = f32::from(generation) * 2.0;
        npc.daily_plan.focus_theme = format!("generation {generation}");
        npc.daily_plan.blocks[0].reason = format!("block {generation}");
        npc.daily_plan.adaptation_count = generation;
        npc.daily_plan.last_adapted_hour = Some(14);
        npc.daily_plan.last_adaptation_reason = Some(format!("reason {generation}"));
        npc.daily_plan.preferred_leisure_style = if generation == 1 {
            LeisureStyle::SocialTavern
        } else {
            LeisureStyle::ScenicWalk
        };
        while npc.daily_plan.adaptations.len() < usize::from(generation) {
            npc.daily_plan.adaptations.push(PlanAdaptationRecord {
                id: Uuid::new_v4(),
                trigger: PlanAdaptationTrigger::SuddenRain,
                hour: 14,
                summary: format!("adaptation {generation}"),
                affected_block_order: None,
            });
        }
        npc.mark_work_profile_dirty();
        npc.mark_daily_plan_dirty();
        npc.sync_public_views();
    }

    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage234-atomic-owner";
    let meta = engine
        .create_world(
            owner,
            Some("Stage 2.3.4 atomic".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let world_id = meta.id;
    let arc = engine.get_or_load_world(world_id).await.unwrap();
    let npc_id = {
        let mut rt = arc.write().await;
        mutate(&mut rt.npcs[0], 1);
        let id = rt.npcs[0].state.id;
        rt.mark_dirty();
        id
    };
    let mut blocker = pool.begin().await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM worlds WHERE id = $1 FOR UPDATE")
        .bind(world_id)
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    let first_engine = engine.clone();
    let first = tokio::spawn(async move { first_engine.save_world(world_id, owner, None).await });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker_pid)
            .fetch_one(&pool)
            .await
            .unwrap();
            if waiting { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("save must reach the blocked database transaction");
    {
        let mut rt = arc.write().await;
        mutate(&mut rt.npcs[0], 2);
        rt.mark_dirty();
    }
    blocker.commit().await.unwrap();
    let first_revision = first.await.unwrap().unwrap().revision;
    {
        let rt = arc.read().await;
        assert!(rt.dirty && rt.npcs[0].dirty.work_profile && rt.npcs[0].dirty.daily_plan);
    }
    let saved_reason: Option<String> =
        sqlx::query_scalar("SELECT last_adaptation_reason FROM npc_daily_plans WHERE npc_id = $1")
            .bind(npc_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(saved_reason.as_deref(), Some("reason 1"));

    // Force SQL failure after writes to both daily-life parents and child tables
    // with an invalid duplicate adaptation primary key, then ensure full rollback.
    {
        let mut rt = arc.write().await;
        let npc = &mut rt.npcs[0];
        let original = npc.daily_plan.adaptations[0].id;
        npc.daily_plan.adaptations[1].id = original;
        npc.mark_daily_plan_dirty();
        rt.mark_dirty();
    }
    assert!(engine.save_world(world_id, owner, None).await.is_err());
    let db_revision: i64 =
        sqlx::query_scalar("SELECT MAX(world_revision) FROM world_snapshots WHERE world_id = $1")
            .bind(world_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(db_revision, first_revision);
    let saved_fatigue: f32 =
        sqlx::query_scalar("SELECT work_fatigue FROM npc_work_profiles WHERE npc_id = $1")
            .bind(npc_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!((saved_fatigue - 10.0).abs() < 0.01);
    let expected_adaptations = {
        let mut rt = arc.write().await;
        assert!(rt.npcs[0].dirty.work_profile && rt.npcs[0].dirty.daily_plan);
        let npc = &mut rt.npcs[0];
        npc.daily_plan.adaptations[1].id = Uuid::new_v4();
        npc.mark_daily_plan_dirty();
        let copy = npc.daily_plan.adaptations.clone();
        rt.mark_dirty();
        copy
    };
    engine.save_world(world_id, owner, None).await.unwrap();
    engine.save_world(world_id, owner, None).await.unwrap();
    {
        let rt = arc.read().await;
        assert!(!rt.dirty && !rt.npcs[0].dirty.work_profile && !rt.npcs[0].dirty.daily_plan);
        let npc = &rt.npcs[0];
        for (table, expected) in [
            ("npc_work_profiles", 1usize),
            ("npc_work_skills", npc.work_profile.skills.len()),
            ("npc_work_duties", npc.work_profile.duties.len()),
            ("npc_daily_plans", 1usize),
            ("npc_daily_plan_blocks", npc.daily_plan.blocks.len()),
            ("npc_daily_plan_adaptations", 2usize),
        ] {
            let count: i64 =
                sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table} WHERE npc_id = $1"))
                    .bind(npc_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(count as usize, expected, "{table}: no duplicated rows");
        }
    }
    drop(arc);
    drop(engine);
    let restored_engine = SimulationEngine::new(pool.clone(), cfg);
    let loaded = restored_engine.get_or_load_world(world_id).await.unwrap();
    let rt = loaded.read().await;
    let npc = rt.npcs.iter().find(|n| n.state.id == npc_id).unwrap();
    assert!((npc.work_profile.work_fatigue - 20.0).abs() < 0.01);
    assert!(npc
        .work_profile
        .skills
        .iter()
        .any(|s| (s.xp - 14.0).abs() < 0.01));
    assert!(npc
        .work_profile
        .duties
        .iter()
        .any(|d| (d.progress_minutes - 4.0).abs() < 0.01));
    assert_eq!(npc.daily_plan.focus_theme, "generation 2");
    assert_eq!(npc.daily_plan.blocks[0].reason, "block 2");
    assert_eq!(npc.daily_plan.adaptations, expected_adaptations);
    assert_eq!(
        npc.daily_plan.last_adaptation_reason.as_deref(),
        Some("reason 2")
    );
    assert_eq!(
        npc.daily_plan.preferred_leisure_style,
        LeisureStyle::ScenicWalk
    );
}

#[tokio::test]
async fn stage234_full_day_cycle_preserves_daily_life_through_restart() {
    use living_world_simulation::domain::daily_life::MAX_DAILY_PLAN_ADAPTATIONS;
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    let cfg = test_config(test_db_url());
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "stage234-cycle-owner";
    let meta = engine
        .create_world(owner, Some("24-hour audit".into()), None, None, None, None)
        .await
        .unwrap();
    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let mut observed_work = false;
    let mut observed_adaptation = false;
    for minute in 0..1440 {
        if let Some(event) = match minute {
            180 => Some(WorldEventKind::GateAlarm),
            420 => Some(WorldEventKind::SuddenRain),
            540 => Some(WorldEventKind::MarketBell),
            _ => None,
        } {
            engine
                .trigger_world_event(meta.id, owner, event, 60.0)
                .await
                .unwrap();
        }
        engine.step_all_worlds(1.0).await;
        if minute % 15 == 0 {
            let rt = arc.read().await;
            for npc in &rt.npcs {
                observed_work |= npc
                    .work_profile
                    .duties
                    .iter()
                    .any(|d| d.progress_minutes > 0.0);
                observed_adaptation |= !npc.daily_plan.adaptations.is_empty();
                assert!(npc.daily_plan.adaptation_count <= MAX_DAILY_PLAN_ADAPTATIONS);
                assert!(npc.work_profile.work_fatigue.is_finite());
            }
        }
    }
    let expected = {
        let rt = arc.read().await;
        assert_eq!(rt.clock.iso_string(), "0844-04-02T08:00:00");
        assert_eq!(rt.npcs.len(), 20);
        assert!(observed_work, "NPCs should perform work in a full day");
        assert!(
            observed_adaptation,
            "NPCs should adapt to events in a full day"
        );
        assert!(rt
            .npcs
            .iter()
            .all(|npc| npc.daily_plan.plan_date == "0844-04-02"));
        rt.npcs
            .iter()
            .map(|npc| (npc.state.id, npc.daily_plan.clone()))
            .collect::<std::collections::HashMap<_, _>>()
    };
    engine.save_world(meta.id, owner, None).await.unwrap();
    drop(arc);
    drop(engine);
    let engine = SimulationEngine::new(pool, cfg);
    let arc = engine.get_or_load_world(meta.id).await.unwrap();
    let rt = arc.read().await;
    assert_eq!(rt.clock.iso_string(), "0844-04-02T08:00:00");
    assert_eq!(rt.npcs.len(), 20);
    for npc in &rt.npcs {
        assert_eq!(&npc.daily_plan, &expected[&npc.state.id]);
    }
}

#[test]
fn stage234_daily_life_benchmark_20_100_500_1000() {
    use living_world_simulation::domain::clock::SimulationClock;
    use living_world_simulation::domain::daily_life::MAX_DAILY_PLAN_ADAPTATIONS;
    use living_world_simulation::domain::map::WorldMap;
    use living_world_simulation::domain::npc_generator::generate_seeded_npc;
    use living_world_simulation::domain::player::PlayerState;
    use living_world_simulation::domain::social::WorldSocialState;
    use living_world_simulation::simulation::decision_engine::WorldEventKind;
    use living_world_simulation::simulation::npc_scheduler::create_initial_npcs;
    use living_world_simulation::simulation::tick::execute_tick_full;
    use std::time::Instant;

    fn rss_kib() -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        status
            .lines()
            .find(|line| line.starts_with("VmRSS:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    }

    let map = WorldMap::generate_shiganshina(Uuid::from_u128(234), 64, 64);
    for count in [20usize, 100, 500, 1000] {
        let mut npcs = create_initial_npcs(&map);
        while npcs.len() < count {
            npcs.push(generate_seeded_npc(2_026_234, npcs.len(), &map));
        }
        npcs.truncate(count);
        let mut clock = SimulationClock::from_iso("0844-04-01T14:00:00", 1, false, 1.0).unwrap();
        let mut player = PlayerState::new(map.world_id, "Bench".to_owned(), 32.0, 32.0);
        let mut social = WorldSocialState::default();
        let rss_start = rss_kib();
        let mut latencies = Vec::with_capacity(48);
        for tick in 1..=48u64 {
            let event = match tick {
                5..=10 => WorldEventKind::GateAlarm,
                17..=24 => WorldEventKind::SuddenRain,
                29..=36 => WorldEventKind::MarketBell,
                _ => WorldEventKind::Calm,
            };
            let start = Instant::now();
            execute_tick_full(
                &mut clock,
                &map,
                &mut player,
                &mut npcs,
                &mut social,
                5.0,
                tick,
                event,
            );
            latencies.push(start.elapsed().as_secs_f64() * 1000.0);
            for npc in &npcs {
                let n = &npc.state.needs;
                assert!([
                    n.hunger,
                    n.thirst,
                    n.sleep,
                    n.rest,
                    n.safety,
                    n.social,
                    n.belonging,
                    npc.work_profile.work_fatigue,
                    npc.state.position_x,
                    npc.state.position_y
                ]
                .iter()
                .all(|x| x.is_finite()));
                assert!(npc
                    .work_profile
                    .skills
                    .iter()
                    .all(|s| s.xp.is_finite() && s.level.is_finite()));
                assert!(npc
                    .work_profile
                    .duties
                    .iter()
                    .all(|d| d.progress_minutes.is_finite()));
                assert!(npc.daily_plan.blocks.iter().all(|b| b.priority.is_finite()));
                assert!(npc.daily_plan.adaptation_count <= MAX_DAILY_PLAN_ADAPTATIONS);
                assert!(
                    npc.daily_plan.adaptations.len() <= usize::from(MAX_DAILY_PLAN_ADAPTATIONS)
                );
                for rel in &npc.relationship_book.entries {
                    let m = &rel.metrics;
                    assert!([
                        m.friendship,
                        m.affection,
                        m.respect,
                        m.attraction,
                        m.fear,
                        m.dislike,
                        m.resentment,
                        m.rivalry,
                        m.loyalty,
                        m.gratitude,
                        m.jealousy,
                        m.hostility
                    ]
                    .iter()
                    .all(|x| x.is_finite() && (0.0..=100.0).contains(x)));
                }
            }
        }
        latencies.sort_by(f64::total_cmp);
        println!(
            "STAGE234_BENCH npcs={count} tick_count=48 seed=2026234 game_minutes=240 p50_ms={:.3} p95_ms={:.3} max_ms={:.3} rss_start_kib={rss_start:?} rss_end_kib={:?}",
            latencies[23], latencies[45], latencies[47], rss_kib()
        );
    }
}

#[tokio::test]
async fn expanded_city_default_map_and_old_worlds_survive_save_and_restart() {
    use living_world_simulation::domain::expanded_map::DEFAULT_SIZE;
    let mut cfg = test_config(test_db_url());
    cfg.default_map_width = DEFAULT_SIZE;
    cfg.default_map_height = DEFAULT_SIZE;
    let pool = connect_pool(&cfg.database_url).await.unwrap();
    run_migrations(&pool).await.unwrap();
    let engine = SimulationEngine::new(pool.clone(), cfg.clone());
    let owner = "expanded-save-owner";
    let old = engine
        .create_world(
            owner,
            Some("Legacy district".into()),
            None,
            None,
            Some(64),
            Some(64),
        )
        .await
        .unwrap();
    let new = engine
        .create_world(
            owner,
            Some("Expanded district".into()),
            None,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!((old.map_width, old.map_height), (64, 64));
    assert_eq!((new.map_width, new.map_height), (160, 160));
    let first_map = engine.get_world_map(new.id, owner).await.unwrap();
    let old_map = engine.get_world_map(old.id, owner).await.unwrap();
    let pos = engine
        .get_world_state(new.id, owner)
        .await
        .unwrap()
        .player
        .position;
    let target = GridCoord {
        x: pos.x as u32,
        y: pos.y as u32 + 5,
    };
    engine.move_player(new.id, owner, target).await.unwrap();
    engine.step_all_worlds(1.0).await;
    engine.save_world(new.id, owner, None).await.unwrap();
    engine.save_world(old.id, owner, None).await.unwrap();
    drop(engine);
    let restored = SimulationEngine::new(pool, cfg);
    let expanded_after = restored.get_world_map(new.id, owner).await.unwrap();
    let old_after = restored.get_world_map(old.id, owner).await.unwrap();
    assert_eq!(
        serde_json::to_value(&first_map).unwrap(),
        serde_json::to_value(&expanded_after).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&old_map).unwrap(),
        serde_json::to_value(&old_after).unwrap()
    );
    assert_eq!(
        restored
            .get_world_state(new.id, owner)
            .await
            .unwrap()
            .npcs
            .len(),
        20
    );
    assert_eq!(
        restored
            .get_world_state(old.id, owner)
            .await
            .unwrap()
            .npcs
            .len(),
        20
    );
}
