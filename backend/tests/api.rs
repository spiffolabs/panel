use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use futures::StreamExt;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

fn request(
    _router: axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn setup_login_server_backup_download() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = spiffo_api::config::Config::for_test(dir.path());
    let state = spiffo_api::init_state(cfg).await.expect("init state");
    let router = spiffo_api::build_router(state.clone());

    // Public health
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/health",
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let health = body_json(response).await;
    assert_eq!(health["status"], "ok");
    assert_eq!(health["runtime"], "mock");

    // Setup status must ask for setup on a fresh database.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/auth/setup-status",
            None,
            None,
        ))
        .await
        .unwrap();
    let status = body_json(response).await;
    assert_eq!(status["needsSetup"], true);

    // Protected route rejects anonymous access with the standard envelope.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/servers",
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let error = body_json(response).await;
    assert_eq!(error["error"]["code"], "UNAUTHORIZED");

    // Short passwords must be rejected.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(json!({"username":"admin","password":"short"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    // Setup.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(
                json!({"username":"admin","password":"correct-horse-42","panelName":"Test Panel"}),
            ),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let setup = body_json(response).await;
    let _token = setup["token"].as_str().expect("token").to_string();
    assert_eq!(setup["user"]["role"], "admin");

    // Setup cannot run twice.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(json!({"username":"other","password":"correct-horse-42"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);

    // Login.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"username":"admin","password":"correct-horse-42"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let login = body_json(response).await;
    let token = login["token"].as_str().expect("login token").to_string();

    // Unknown routes and malformed JSON use the documented error envelope.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/does-not-exist",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let error = body_json(response).await;
    assert_eq!(error["error"]["code"], "NOT_FOUND");

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{not json"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let error = body_json(response).await;
    assert_eq!(error["error"]["code"], "INVALID_JSON");

    // Me + seeded server.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/auth/me",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/servers",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let servers = body_json(response).await;
    let items = servers["items"].as_array().expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["slug"], "riverside-requiem");
    assert_eq!(items[0]["status"], "running");
    assert_eq!(items[0]["game"]["serverName"], "servertest");
    assert_eq!(items[0]["game"]["modsCount"], 3);
    let server_id = items[0]["id"].as_str().unwrap().to_string();

    // Detail includes stats and health checks.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let detail = body_json(response).await;
    assert_eq!(detail["server"]["name"], "Riverside Requiem");
    let health = detail["health"].as_array().unwrap();
    assert!(health
        .iter()
        .any(|h| h["key"] == "container" && h["status"] == "pass"));
    assert_eq!(detail["stats"]["playersOnline"], 5);

    // Players (seeded).
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/players?perPage=5"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let players = body_json(response).await;
    assert_eq!(players["total"], 10);
    assert_eq!(players["items"].as_array().unwrap().len(), 5);

    // Mods (seeded).
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/mods"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let mods = body_json(response).await;
    assert_eq!(mods["items"].as_array().unwrap().len(), 3);
    assert_eq!(mods["steamConfigured"], false);

    // Config read + partial update + raw read.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/config"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let config = body_json(response).await;
    assert_eq!(config["ini"]["values"]["MaxPlayers"], 24);
    assert_eq!(config["sandbox"]["values"]["Zombies"], 4);

    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/config"),
            Some(&token),
            Some(json!({"ini":{"MaxPlayers":16},"sandbox":{"Zombies":3}})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let update = body_json(response).await;
    assert_eq!(update["ini"]["values"]["MaxPlayers"], 16);
    assert_eq!(update["sandbox"]["values"]["Zombies"], 3);
    assert_eq!(update["restartRequired"], true);

    // Logs exist and are paginated.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/logs?limit=10"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let logs = body_json(response).await;
    assert!(logs["items"].as_array().unwrap().len() >= 5);
    assert!(logs["nextCursor"].is_string());

    // Source-filtered history only returns lines from the requested source.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/logs?limit=100&sources=server"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let filtered = body_json(response).await;
    let filtered_items = filtered["items"].as_array().unwrap();
    assert!(!filtered_items.is_empty());
    assert!(filtered_items.iter().all(|line| line["source"] == "server"));
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/logs?sources=bogus"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    // Dashboard + system + audit + settings.
    for path in [
        "/api/v1/dashboard".to_string(),
        "/api/v1/system".to_string(),
        "/api/v1/settings".to_string(),
        "/api/v1/audit".to_string(),
    ] {
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                &path,
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{path}");
    }

    // Create a backup (202) and wait for completion.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/backups"),
            Some(&token),
            Some(json!({"label":"Integration test backup"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let created = body_json(response).await;
    assert_eq!(created["backup"]["status"], "running");
    let backup_id = created["backup"]["id"].as_str().unwrap().to_string();

    let mut completed = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                &format!("/api/v1/servers/{server_id}/backups"),
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        let backups = body_json(response).await;
        if let Some(item) = backups["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == backup_id)
        {
            if item["status"] == "completed" {
                assert!(item["sizeBytes"].as_i64().unwrap() > 0);
                assert!(item["checksum"].as_str().unwrap().len() == 64);
                completed = true;
                break;
            }
            if item["status"] == "failed" {
                panic!("backup failed: {item}");
            }
        }
    }
    assert!(completed, "backup did not complete in time");

    // Download has content-disposition and real archive bytes.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/backups/{backup_id}/download"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("attachment"));
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(bytes.len() > 1024);
    let magic = &bytes[..4];
    assert_eq!(magic, &[0x28, 0xB5, 0x2F, 0xFD], "zstd magic");

    state.db.close().await;
}

#[tokio::test]
async fn functional_regressions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = spiffo_api::config::Config::for_test(dir.path());
    let state = spiffo_api::init_state(cfg).await.expect("init state");
    let router = spiffo_api::build_router(state.clone());

    let setup = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(
                json!({"username":"admin","password":"regression-pass-1","panelName":"Test Panel"}),
            ),
        ))
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::OK);
    let token = body_json(setup).await["token"]
        .as_str()
        .unwrap()
        .to_string();
    let server_id = "11111111-1111-4111-8111-111111111111".to_string();

    // Global SSE emits named event frames carrying the envelope.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/events",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut events = response.into_body().into_data_stream();
    state.emit("server.updated", json!({"id":"sse-probe"}));
    let mut frame = String::new();
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(2), events.next()).await {
            Ok(Some(Ok(chunk))) => {
                frame.push_str(&String::from_utf8_lossy(&chunk));
                if frame.contains("event: server.updated") && frame.contains("data:") {
                    break;
                }
            }
            other => panic!("named SSE frame not received: {other:?}"),
        }
    }
    assert!(frame.contains("event: server.updated"), "{frame}");
    assert!(frame.contains("\"type\":\"server.updated\""), "{frame}");
    drop(events);

    assert!(spiffo_api::db::cleanup_retention(&state.db).await.is_ok());
    let migration_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM _migrations WHERE version = '0001_init'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    let unique_port_indexes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' \
         AND name IN ('idx_servers_port_unique','idx_servers_udp_port_unique','idx_servers_rcon_port_unique')",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(migration_count, 1);
    assert_eq!(unique_port_indexes, 3);

    // Repeated setup is cheap: no Argon2 hash may run after the first admin.
    let hash_before = spiffo_api::auth::password_hash_calls();
    let repeated = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(json!({"username":"intruder","password":"another-password"})),
        ))
        .await
        .unwrap();
    assert_eq!(repeated.status(), StatusCode::CONFLICT);
    assert_eq!(spiffo_api::auth::password_hash_calls(), hash_before);

    // saveFirst=true saves over RCON; saveFirst=false does not.
    state.logs.clear(&server_id);
    let (created, guard) = spiffo_api::backups::create_backup(
        &state,
        &server_id,
        spiffo_api::backups::CreateBackupBody {
            label: Some("no-save probe".to_string()),
            save_first: Some(false),
            compression: Some("zstd".to_string()),
        },
    )
    .await
    .unwrap();
    let no_save = spiffo_api::backups::run_backup(&state, &created.backup.id)
        .await
        .unwrap();
    drop(guard);
    assert_eq!(no_save.status, "completed");
    let (lines, _) = state.logs.history(&server_id, 500, None, &[], &[], None);
    assert!(
        !lines
            .iter()
            .any(|line| line.message.contains("World saved")),
        "saveFirst=false unexpectedly saved"
    );

    state.logs.clear(&server_id);
    let (created, guard) = spiffo_api::backups::create_backup(
        &state,
        &server_id,
        spiffo_api::backups::CreateBackupBody {
            label: Some("save probe".to_string()),
            save_first: Some(true),
            compression: Some("zstd".to_string()),
        },
    )
    .await
    .unwrap();
    let saved = spiffo_api::backups::run_backup(&state, &created.backup.id)
        .await
        .unwrap();
    drop(guard);
    assert_eq!(saved.status, "completed");
    let (lines, _) = state.logs.history(&server_id, 500, None, &[], &[], None);
    assert!(
        lines
            .iter()
            .any(|line| line.message.contains("World saved")),
        "saveFirst=true did not save"
    );

    // Seed created a real backup and health reports it as passing.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let detail = body_json(response).await;
    let backups_health = detail["health"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["key"] == "backups")
        .unwrap();
    assert_eq!(backups_health["status"], "pass", "{detail}");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/backups"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let seeded_backups = body_json(response).await;
    let initial_backup_id = seeded_backups["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["label"] == "Initial demo backup" && item["status"] == "completed")
        .expect("seeded backup")["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Long-lived JWTs are rejected in query strings, including on SSE routes.
    for path in [
        format!("/api/v1/servers?token={token}"),
        format!("/api/v1/events?token={token}"),
    ] {
        let response = router
            .clone()
            .oneshot(request(router.clone(), Method::GET, &path, None, None))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
    // SSE uses a short-lived one-time ticket obtained with an authenticated call.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/sse-ticket",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let ticket_body = body_json(response).await;
    let ticket = ticket_body["ticket"].as_str().expect("ticket").to_string();
    assert!(!ticket.is_empty());
    assert!(
        ticket_body["expiresIn"]
            .as_i64()
            .is_some_and(|ttl| (1..=60).contains(&ttl)),
        "{ticket_body}"
    );
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/events?ticket={ticket}"),
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    drop(response);
    // Tickets are single-use and do not work on ordinary API routes.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/events?ticket={ticket}"),
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // Description patches rewrite PublicDescription and require a restart.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            Some(json!({"description":"Patched public description"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/config"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let config = body_json(response).await;
    assert_eq!(
        config["ini"]["values"]["PublicDescription"],
        "Patched public description"
    );
    assert_eq!(config["restartRequired"], true);

    // Editing PublicDescription through the config API updates the server summary.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/config"),
            Some(&token),
            Some(json!({"ini":{"PublicDescription":"Config-side description"}})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let detail = body_json(response).await;
    assert_eq!(
        detail["server"]["description"], "Config-side description",
        "{detail}"
    );

    // Newlines/control chars are rejected in values and keys.
    for body in [
        json!({"ini":{"PublicName":"bad\nvalue"}}),
        json!({"sandbox":{"ServerWelcomeMessage":"line1\nline2"}}),
        json!({"ini":{"Bad\nKey":"value"}}),
    ] {
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::PUT,
                &format!("/api/v1/servers/{server_id}/config"),
                Some(&token),
                Some(body),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/config/raw"),
            Some(&token),
            Some(json!({"file":"ini","content":"PublicName=bad\u{0001}value\n"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    // Internal mod IDs come from the mock workshop volume and from hints.
    let workshop_root = state
        .cfg
        .server_dir("riverside-requiem")
        .join("workshop/content/108600");
    std::fs::create_dir_all(workshop_root.join("2999999991/mods/TestMod")).unwrap();
    std::fs::write(
        workshop_root.join("2999999991/mods/TestMod/mod.info"),
        "name=Scanned Mod\nid=ScannedMod\n",
    )
    .unwrap();
    for (id, title) in [
        ("2999999991", "Scanned Workshop Mod"),
        ("2999999992", "Hinted Workshop Mod"),
    ] {
        let item = spiffo_api::models::WorkshopItemDto {
            id: id.to_string(),
            title: title.to_string(),
            description: String::new(),
            preview_url: None,
            creator: String::new(),
            subscriptions: 0,
            file_size: 100,
            updated_at: spiffo_api::util::now_iso(),
            tags: vec![],
        };
        sqlx::query(
            "INSERT OR REPLACE INTO mods_cache (workshop_id, json, fetched_at) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(serde_json::to_string(&item).unwrap())
        .bind(spiffo_api::util::now_iso())
        .execute(&state.db)
        .await
        .unwrap();
    }
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/mods"),
            Some(&token),
            Some(json!({
                "workshopIds":["2999999991","2999999992"],
                "items":[{"workshopId":"2999999992","modId":"HintedMod"}]
            })),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let added = body_json(response).await;
    assert_eq!(added["added"], 2);
    let mods = added["items"].as_array().unwrap();
    assert_eq!(
        mods.iter()
            .find(|m| m["workshopId"] == "2999999991")
            .unwrap()["modId"],
        "ScannedMod"
    );
    assert_eq!(
        mods.iter()
            .find(|m| m["workshopId"] == "2999999992")
            .unwrap()["modId"],
        "HintedMod"
    );
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/config/raw?file=ini"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let raw = body_json(response).await["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(raw.contains("ScannedMod"));
    assert!(raw.contains("HintedMod"));

    // Disabling a mod persists in the DB and removes it from the INI Mods line.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}/mods/2999999991"),
            Some(&token),
            Some(json!({"enabled":false})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let toggled = body_json(response).await;
    let scanned = toggled["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["workshopId"] == "2999999991")
        .unwrap();
    assert_eq!(scanned["enabled"], false);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/mods"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let listed = body_json(response).await;
    assert_eq!(
        listed["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["workshopId"] == "2999999991")
            .unwrap()["enabled"],
        false,
        "disabled mod was lost after reload"
    );
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/config/raw?file=ini"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let raw = body_json(response).await["content"]
        .as_str()
        .unwrap()
        .to_string();
    let mods_line = raw
        .lines()
        .find(|line| line.trim_start().starts_with("Mods="))
        .unwrap_or_default();
    assert!(!mods_line.contains("ScannedMod"), "{mods_line}");
    // Saving Mods through the config API reconciles the DB enable state.
    let active = format!(
        "{};ScannedMod",
        mods_line.trim_start().trim_start_matches("Mods=")
    );
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/config"),
            Some(&token),
            Some(json!({"ini":{"Mods": active}})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/mods"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let restored = body_json(response).await;
    assert_eq!(
        restored["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["workshopId"] == "2999999991")
            .unwrap()["enabled"],
        true,
        "config Mods save did not re-enable the mod"
    );

    // Ban preserves and restores the previous access level.
    let moderator = "76561198023456789";
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/players/{moderator}/action"),
            Some(&token),
            Some(json!({"action":"ban","reason":"regression"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["player"]["accessLevel"], "banned");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/players/{moderator}/action"),
            Some(&token),
            Some(json!({"action":"unban"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["player"]["accessLevel"],
        "moderator"
    );

    // Whitelist uses adduser/removeuser and stays consistent with the DB.
    let unwhitelisted = "76561198098765432";
    for (action, expected) in [("whitelist_add", true), ("whitelist_remove", false)] {
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::POST,
                &format!("/api/v1/servers/{server_id}/players/{unwhitelisted}/action"),
                Some(&token),
                Some(json!({"action":action})),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            body_json(response).await["player"]["whitelisted"],
            expected,
            "{action}"
        );
    }

    // Failed player actions are audited, not just successful ones.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/players/{moderator}/action"),
            Some(&token),
            Some(json!({"action":"not-a-real-action"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/audit?perPage=10",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let audit = body_json(response).await;
    assert!(audit["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| { item["action"] == "player.action" && item["status"] == "failure" }));

    // Settings validation happens before any write.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            "/api/v1/settings",
            Some(&token),
            Some(json!({
                "panelName":"Should Not Apply",
                "backupDefaults":{"retentionDays":0,"maxCount":10,"compression":"zstd","intervalHours":24}
            })),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/settings",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(body_json(response).await["panelName"], "Test Panel");

    // 405 and 413 use the JSON envelope.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/health",
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "METHOD_NOT_ALLOWED"
    );
    let oversized = "x".repeat(2 * 1024 * 1024 + 32);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, oversized.len().to_string())
                .body(Body::from(oversized))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "PAYLOAD_TOO_LARGE"
    );
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("x".repeat(2 * 1024 * 1024 + 32)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "PAYLOAD_TOO_LARGE"
    );

    // Per-server operation lock rejects overlapping backup/restore/actions.
    let guard = state.operations.try_acquire(&server_id, "test").unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/backups"),
            Some(&token),
            Some(json!({"label":"blocked"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/backups/{initial_backup_id}/restore"),
            Some(&token),
            Some(json!({"createSafetyBackup":true})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    drop(guard);

    // Restore the seeded backup end-to-end, then quit/start.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/backups/{initial_backup_id}/restore"),
            Some(&token),
            Some(json!({"createSafetyBackup":true})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let mut restored = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                &format!("/api/v1/servers/{server_id}/logs?limit=80"),
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        let logs = body_json(response).await;
        if logs["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| line["message"] == "Server restarted after restore")
        {
            restored = true;
            break;
        }
    }
    assert!(restored, "restore did not complete");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/restore/status"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let status = body_json(response).await;
    assert_eq!(status["job"]["status"], "completed", "{status}");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/actions"),
            Some(&token),
            Some(json!({"action":"quit"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["server"]["status"], "stopped");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/actions"),
            Some(&token),
            Some(json!({"action":"start"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["server"]["status"], "running");

    // A stale DB "running" status must be re-inspected; start then actually
    // starts the runtime instead of returning a false success.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/actions"),
            Some(&token),
            Some(json!({"action":"quit"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    sqlx::query("UPDATE servers SET status = 'running' WHERE id = ?")
        .bind(&server_id)
        .execute(&state.db)
        .await
        .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/actions"),
            Some(&token),
            Some(json!({"action":"start"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["server"]["status"], "running");
    assert!(
        state.mock.as_ref().unwrap().is_running(&server_id),
        "start must really start the mock runtime"
    );

    // A corrupt archive is staged/validated before the running world is
    // touched: restore must leave the server running and unchanged.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/backups"),
            Some(&token),
            Some(json!({"label":"Corrupt restore probe"})),
        ))
        .await
        .unwrap();
    let corrupt = body_json(response).await;
    let corrupt_id = corrupt["backup"]["id"].as_str().unwrap().to_string();
    let corrupt_file = corrupt["backup"]["fileName"].as_str().unwrap().to_string();
    let mut corrupt_ready = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                &format!("/api/v1/servers/{server_id}/backups"),
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        let list = body_json(response).await;
        if let Some(item) = list["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == corrupt_id)
        {
            if item["status"] == "completed" {
                corrupt_ready = true;
                break;
            }
        }
    }
    assert!(corrupt_ready, "corrupt probe backup was not created");
    let path = state.cfg.backups_dir().join(&corrupt_file);
    std::fs::write(&path, b"this is not a valid zstd tar archive").unwrap();
    let checksum = spiffo_api::util::sha256_file(&path).unwrap();
    sqlx::query("UPDATE backups SET checksum = ? WHERE id = ?")
        .bind(checksum)
        .bind(&corrupt_id)
        .execute(&state.db)
        .await
        .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/backups/{corrupt_id}/restore"),
            Some(&token),
            Some(json!({"createSafetyBackup":true})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(body_json(response).await["server"]["status"], "running");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::DELETE,
            &format!("/api/v1/backups/{corrupt_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    // A source archive that passes validation but fails during extraction must
    // roll back to the safety backup and never report success.
    let rollback_id = uuid::Uuid::new_v4().to_string();
    let rollback_name = format!("spiffo-rollback-probe-{}.tar.zst", &rollback_id[..8]);
    let rollback_tar = dir.path().join("rollback-probe.tar");
    {
        let file = std::fs::File::create(&rollback_tar).unwrap();
        let mut builder = tar::Builder::new(file);
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "Zomboid/Server/conflict", &b"x"[..])
            .unwrap();
        let mut dir_header = tar::Header::new_gnu();
        dir_header.set_entry_type(tar::EntryType::Directory);
        dir_header.set_size(0);
        dir_header.set_mode(0o755);
        dir_header.set_cksum();
        builder
            .append_data(&mut dir_header, "Zomboid/Server/conflict", std::io::empty())
            .unwrap();
        builder.finish().unwrap();
    }
    let rollback_path = state.cfg.backups_dir().join(&rollback_name);
    spiffo_api::archive::compress_file(&rollback_tar, &rollback_path, "zstd").unwrap();
    let rollback_checksum = spiffo_api::util::sha256_file(&rollback_path).unwrap();
    let rollback_size = std::fs::metadata(&rollback_path).unwrap().len() as i64;
    sqlx::query(
        "INSERT INTO backups (id, server_id, label, file_name, size_bytes, compression, status, \
         includes_world, checksum, created_at, completed_at) \
         VALUES (?, ?, 'Rollback probe', ?, ?, 'zstd', 'completed', 1, ?, ?, ?)",
    )
    .bind(&rollback_id)
    .bind(&server_id)
    .bind(&rollback_name)
    .bind(rollback_size)
    .bind(&rollback_checksum)
    .bind(spiffo_api::util::now_iso())
    .bind(spiffo_api::util::now_iso())
    .execute(&state.db)
    .await
    .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/backups/{rollback_id}/restore"),
            Some(&token),
            Some(json!({"createSafetyBackup":true})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let mut rolled_back = false;
    for _ in 0..150 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                "/api/v1/audit?perPage=30",
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        let audit = body_json(response).await;
        if audit["items"].as_array().unwrap().iter().any(|item| {
            item["action"] == "backup.restore"
                && item["status"] == "failure"
                && item["details"]
                    .as_str()
                    .is_some_and(|details| details.contains("rolled back"))
        }) {
            rolled_back = true;
            break;
        }
    }
    assert!(rolled_back, "restore failure was not rolled back");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}/restore/status"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    let status = body_json(response).await;
    assert_eq!(status["job"]["status"], "failed", "{status}");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(body_json(response).await["server"]["status"], "running");
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::DELETE,
            &format!("/api/v1/backups/{rollback_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    // Retention may prune ordinary backups but never safety/rollback copies.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/backups/settings"),
            Some(&token),
            Some(json!({"retentionDays":1,"maxCount":1,"compression":"zstd"})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            &format!("/api/v1/servers/{server_id}/backups"),
            Some(&token),
            Some(json!({"label":"Retention keeper"})),
        ))
        .await
        .unwrap();
    let retention_id = body_json(response).await["backup"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut retention_done = false;
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::GET,
                &format!("/api/v1/servers/{server_id}/backups"),
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        let backups = body_json(response).await;
        let items = backups["items"].as_array().unwrap();
        let done = items
            .iter()
            .any(|item| item["id"] == retention_id && item["status"] == "completed");
        if done {
            assert!(items.iter().any(|item| {
                item["status"] == "completed"
                    && item["label"]
                        .as_str()
                        .is_some_and(|label| label.starts_with("Safety backup before restore"))
            }));
            retention_done = true;
            break;
        }
    }
    assert!(retention_done, "retention probe backup did not complete");

    // autoRestart.saveFirst=false must skip the RCON save step.
    state.logs.clear(&server_id);
    let response =
        spiffo_api::servers::automated_restart(&state, &server_id, false, "regression-test")
            .await
            .expect("automated restart without save");
    assert_eq!(response.server.status, "running");
    let (lines, _) = state.logs.history(&server_id, 200, None, &[], &[], None);
    assert!(
        !lines
            .iter()
            .any(|line| line.message.contains("World saved")),
        "saveFirst=false must not save"
    );

    // Concurrent creations must never share host ports.
    let create_one = |name: &str| {
        request(
            router.clone(),
            Method::POST,
            "/api/v1/servers",
            Some(&token),
            Some(json!({"name":name})),
        )
    };
    let (a, b) = tokio::join!(
        router.clone().oneshot(create_one("Concurrent A")),
        router.clone().oneshot(create_one("Concurrent B")),
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a.status(), StatusCode::CREATED);
    assert_eq!(b.status(), StatusCode::CREATED);
    let a = body_json(a).await;
    let b = body_json(b).await;
    let mut ports = std::collections::HashSet::new();
    for server in [&a, &b] {
        for key in ["port", "udpPort", "rconPort"] {
            assert!(
                ports.insert(server["game"][key].as_i64().unwrap()),
                "duplicate port allocation"
            );
        }
    }
    let id_a = a["id"].as_str().unwrap().to_string();
    let id_b = b["id"].as_str().unwrap().to_string();
    for id in [id_a, id_b] {
        let response = router
            .clone()
            .oneshot(request(
                router.clone(),
                Method::DELETE,
                &format!("/api/v1/servers/{id}"),
                Some(&token),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    // Deleting a running backup is rejected.
    let running_id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO backups (id, server_id, label, file_name, compression, status, includes_world, created_at) \
         VALUES (?, ?, 'running', 'not-real.tar.zst', 'zstd', 'running', 1, ?)",
    )
    .bind(&running_id)
    .bind(&server_id)
    .bind(spiffo_api::util::now_iso())
    .execute(&state.db)
    .await
    .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::DELETE,
            &format!("/api/v1/backups/{running_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    sqlx::query("DELETE FROM backups WHERE id = ?")
        .bind(&running_id)
        .execute(&state.db)
        .await
        .unwrap();

    // Upper-bound custom port must not derive UDP port 65536.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/servers",
            Some(&token),
            Some(json!({"name":"Edge Port","slug":"edge-port","ports":{"port":65535}})),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let edge = body_json(response).await;
    assert_eq!(edge["game"]["port"], 65535);
    let edge_udp = edge["game"]["udpPort"].as_i64().unwrap();
    let edge_rcon = edge["game"]["rconPort"].as_i64().unwrap();
    assert!(
        (1024..=65535).contains(&edge_udp),
        "invalid udp port {edge_udp}"
    );
    assert!(
        (1024..=65535).contains(&edge_rcon),
        "invalid rcon port {edge_rcon}"
    );

    state.db.close().await;
}

#[tokio::test]
async fn auth_security_regressions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = spiffo_api::config::Config::for_test(dir.path());
    let state = spiffo_api::init_state(cfg).await.expect("init state");
    let router = spiffo_api::build_router(state.clone());
    let setup = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(json!({"username":"admin","password":"security-pass-1"})),
        ))
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::OK);
    let token = body_json(setup).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    // Header rotation cannot bypass the throttle when the peer is untrusted.
    for attempt in 0..6 {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(
                        header::HeaderName::from_static("x-real-ip"),
                        format!("198.51.100.{attempt}"),
                    )
                    .header(
                        header::HeaderName::from_static("x-forwarded-for"),
                        format!("203.0.113.{attempt}"),
                    )
                    .body(Body::from(
                        json!({"username":"admin","password":"wrong"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        if attempt < 4 {
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
            assert!(response.headers().contains_key(header::RETRY_AFTER));
        }
    }

    // Existing SSE streams terminate when the token version is rotated.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/events",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut open_stream = response.into_body().into_data_stream();

    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/sse-ticket",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let stale_ticket = body_json(response).await["ticket"]
        .as_str()
        .unwrap()
        .to_string();

    // Logout invalidates the already-issued token and outstanding stream tickets.
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/logout",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    state.emit("alert", json!({"id":"logout-probe","severity":"info"}));
    let closed = tokio::time::timeout(std::time::Duration::from_secs(2), open_stream.next()).await;
    assert!(
        matches!(closed, Ok(None)),
        "SSE stream survived logout: {closed:?}"
    );
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            "/api/v1/auth/me",
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/events?ticket={stale_ticket}"),
            None,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    state.db.close().await;
}

#[tokio::test]
async fn docker_unreachable_detail_returns_503_envelope() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cfg = spiffo_api::config::Config::for_test(dir.path());
    cfg.runtime = spiffo_api::config::RuntimeKind::Docker;
    cfg.docker_host = format!("unix:///tmp/spiffo-no-socket-{}.sock", uuid::Uuid::new_v4());
    cfg.demo_seed = false;
    let state = spiffo_api::init_state(cfg).await.expect("init state");
    let router = spiffo_api::build_router(state.clone());
    let setup = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::POST,
            "/api/v1/auth/setup",
            None,
            Some(json!({"username":"admin","password":"docker-503-pass"})),
        ))
        .await
        .unwrap();
    let token = body_json(setup).await["token"]
        .as_str()
        .unwrap()
        .to_string();
    let server_id = uuid::Uuid::new_v4().to_string();
    let now = spiffo_api::util::now_iso();
    sqlx::query(
        "INSERT INTO servers (id,name,slug,container_name,image,status,health,server_name,\
         public_name,port,udp_port,rcon_port,rcon_password,admin_password,created_at,updated_at,runtime) \
         VALUES (?, 'Docker Down', 'docker-down', 'spiffo-test-docker-down', 'alpine:3.22', \
         'running', 'healthy', 'dockerdown', 'Docker Down', 19991, 19992, 19993, 'rcon', 'admin', ?, ?, 'docker')",
    )
    .bind(&server_id)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::GET,
            &format!("/api/v1/servers/{server_id}"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "RUNTIME_UNAVAILABLE"
    );

    // Failed runtime removal must not delete recovery data.
    let backup_id = uuid::Uuid::new_v4().to_string();
    let backup_name = format!("spiffo-keep-{}.tar.zst", &backup_id[..8]);
    std::fs::write(state.cfg.backups_dir().join(&backup_name), b"keep me").unwrap();
    sqlx::query(
        "INSERT INTO backups (id, server_id, label, file_name, compression, status, \
         includes_world, size_bytes, created_at, completed_at) \
         VALUES (?, ?, 'keep', ?, 'zstd', 'completed', 1, 7, ?, ?)",
    )
    .bind(&backup_id)
    .bind(&server_id)
    .bind(&backup_name)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .unwrap();
    let response = router
        .clone()
        .oneshot(request(
            router.clone(),
            Method::DELETE,
            &format!("/api/v1/servers/{server_id}?force=true"),
            Some(&token),
            None,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let backups: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM backups WHERE server_id = ?")
        .bind(&server_id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(backups, 1, "failed removal deleted backup rows");
    assert!(
        state.cfg.backups_dir().join(&backup_name).exists(),
        "failed removal deleted backup files"
    );
    state.db.close().await;
}

#[tokio::test]
async fn seed_is_idempotent_and_cleans_interrupted_backups() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = spiffo_api::config::Config::for_test(dir.path());
    let state = spiffo_api::init_state(cfg.clone())
        .await
        .expect("first init");
    let servers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM servers")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let initial_backups: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM backups WHERE label = 'Initial demo backup'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(servers, 1);
    assert_eq!(initial_backups, 1);

    let stale_id = uuid::Uuid::new_v4().to_string();
    let stale_name = format!("spiffo-stale-{}.tar.zst", &stale_id[..8]);
    std::fs::write(state.cfg.backups_dir().join(&stale_name), b"partial").unwrap();
    sqlx::query(
        "INSERT INTO backups (id, server_id, label, file_name, compression, status, includes_world, created_at) \
         VALUES (?, '11111111-1111-4111-8111-111111111111', 'stale', ?, 'zstd', 'running', 1, ?)",
    )
    .bind(&stale_id)
    .bind(&stale_name)
    .bind(spiffo_api::util::now_iso())
    .execute(&state.db)
    .await
    .unwrap();
    state.db.close().await;
    drop(state);

    let state = spiffo_api::init_state(cfg).await.expect("second init");
    let servers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM servers")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let initial_backups: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM backups WHERE label = 'Initial demo backup'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    let stale_status: String = sqlx::query_scalar("SELECT status FROM backups WHERE id = ?")
        .bind(&stale_id)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(servers, 1);
    assert_eq!(initial_backups, 1);
    assert_eq!(stale_status, "failed");
    assert!(!state.cfg.backups_dir().join(&stale_name).exists());
    state.db.close().await;
}

#[tokio::test]
async fn concurrent_setup_creates_exactly_one_admin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cfg = spiffo_api::config::Config::for_test(dir.path());
    let state = spiffo_api::init_state(cfg).await.expect("init state");
    let router = spiffo_api::build_router(state.clone());
    let a = router.clone().oneshot(request(
        router.clone(),
        Method::POST,
        "/api/v1/auth/setup",
        None,
        Some(json!({"username":"admin-one","password":"race-password-1"})),
    ));
    let b = router.clone().oneshot(request(
        router.clone(),
        Method::POST,
        "/api/v1/auth/setup",
        None,
        Some(json!({"username":"admin-two","password":"race-password-2"})),
    ));
    let (a, b) = tokio::join!(a, b);
    let statuses = [a.unwrap().status(), b.unwrap().status()];
    assert!(statuses.contains(&StatusCode::OK));
    assert!(statuses.contains(&StatusCode::CONFLICT));
    let users: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(users, 1);
    state.db.close().await;
}
