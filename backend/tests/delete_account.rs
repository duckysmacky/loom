use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use loom::app::build_router;
use loom::state::AppState;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use tower::ServiceExt;

const TEST_PEER: std::net::SocketAddr = std::net::SocketAddr::new(
    std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
    12345,
);

fn app(pool: PgPool) -> axum::Router {
    build_router(AppState::new(pool, "test-only-secret"))
}

async fn send(app: &axum::Router, req: Request<Body>) -> (StatusCode, Value, Option<String>) {
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .map(|value| value.to_str().unwrap().to_owned());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body, cookie)
}

fn req(method: &str, uri: &str, body: Value, token: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(TEST_PEER));
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

fn login_request(email: &str) -> Request<Body> {
    req(
        "POST",
        "/api/auth/login",
        json!({"email": email, "password": "password123"}),
        None,
    )
}

fn refresh_request(cookie: &str) -> Request<Body> {
    let mut request = req("POST", "/api/auth/refresh", Value::Null, None);
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    request
}

fn delete_request(password: &str, token: Option<&str>) -> Request<Body> {
    req(
        "POST",
        "/api/auth/delete-account",
        json!({"current_password": password}),
        token,
    )
}

/// Signs up and returns (access token, refresh cookie pair).
async fn signup(app: &axum::Router, email: &str) -> (String, String) {
    let (status, body, cookie) = send(
        app,
        req(
            "POST",
            "/api/auth/signup",
            json!({"email": email, "password": "password123"}),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let cookie = cookie.unwrap().split(';').next().unwrap().to_owned();
    (body["access_token"].as_str().unwrap().to_owned(), cookie)
}

async fn create_node(app: &axum::Router, token: &str) -> StatusCode {
    let body = json!({"kind": "project", "title": "Loom"});
    send(app, req("POST", "/api/nodes", body, Some(token)))
        .await
        .0
}

/// One row in every user-owned table `signup` doesn't fill itself.
const SEED: &str = "
    WITH owner AS (SELECT id FROM users WHERE email = $1),
    project AS (
        INSERT INTO nodes (user_id, kind, status, focus, title)
        SELECT id, 'project', 'active', 'primary', 'project' FROM owner RETURNING id
    ),
    path AS (
        INSERT INTO nodes (user_id, kind, status, focus, title)
        SELECT id, 'path', 'queued', 'primary', 'path' FROM owner RETURNING id
    ),
    edge AS (
        INSERT INTO edges (from_node_id, to_node_id, kind)
        SELECT project.id, path.id, 'part_of' FROM project, path
    ),
    topic AS (
        INSERT INTO topics (user_id, name) SELECT id, 'topic' FROM owner RETURNING id
    ),
    node_topic AS (
        INSERT INTO node_topics (node_id, topic_id) SELECT project.id, topic.id FROM project, topic
    ),
    poke AS (INSERT INTO pokes (node_id) SELECT id FROM project),
    item AS (
        INSERT INTO checklist_items (node_id, title, position) SELECT id, 'item', 0 FROM project
    ),
    period AS (
        INSERT INTO active_periods (node_id, started_at, focus)
        SELECT id, now(), 'primary' FROM project
    ),
    note AS (
        INSERT INTO canvas_notes
            (user_id, canvas_x, canvas_y, canvas_width, canvas_height, path_id)
        SELECT owner.id, 0, 0, 100, 100, path.id FROM owner, path RETURNING id
    ),
    arrow AS (
        INSERT INTO canvas_arrows (user_id, from_note_id, to_node_id)
        SELECT owner.id, note.id, project.id FROM owner, note, project
    ),
    section AS (
        INSERT INTO planner_sections (user_id, title, position)
        SELECT id, 'section', 0 FROM owner RETURNING id
    ),
    planner_row AS (
        INSERT INTO planner_rows (user_id, section_id, title, position)
        SELECT owner.id, section.id, 'row', 0 FROM owner, section RETURNING id
    ),
    task AS (
        INSERT INTO tasks (node_id, row_id, title, start_unit)
        SELECT project.id, planner_row.id, 'task', 0 FROM project, planner_row
    ),
    client AS (
        INSERT INTO oauth_clients (client_id, client_name, redirect_uris)
        VALUES ($1, 'client', '{}') RETURNING client_id
    ),
    code AS (
        INSERT INTO oauth_codes
            (code_hash, client_id, user_id, redirect_uri, code_challenge, expires_at)
        SELECT $1, client_id, owner.id, '', '', now() + interval '1 hour' FROM client, owner
    )
    INSERT INTO access_tokens (user_id, kind, name, client_id, token_hash)
    SELECT id, 'personal', 'token', NULL, $1 || '-personal' FROM owner
    UNION ALL
    SELECT owner.id, 'access', NULL, client_id, $1 || '-access' FROM owner, client
";

async fn row_counts(pool: &PgPool) -> Vec<(String, i64)> {
    // `oauth_clients` are app registrations shared by every account.
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables
         WHERE schemaname = 'public' AND tablename NOT IN ('_sqlx_migrations', 'oauth_clients')
         ORDER BY tablename",
    )
    .fetch_all(pool)
    .await
    .unwrap();

    let mut counts = Vec::new();
    for table in tables {
        let query = AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
        let count = sqlx::query_scalar(query).fetch_one(pool).await.unwrap();
        counts.push((table, count));
    }
    counts
}

#[sqlx::test]
async fn deletes_every_row_of_the_user_and_none_of_anyone_else(pool: PgPool) {
    let app = app(pool.clone());
    let (token, _) = signup(&app, "leaving@example.com").await;
    let (other_token, _) = signup(&app, "staying@example.com").await;
    for email in ["leaving@example.com", "staying@example.com"] {
        sqlx::query(SEED).bind(email).execute(&pool).await.unwrap();
    }

    let before = row_counts(&pool).await;
    for (table, count) in &before {
        assert!(*count > 0, "{table} is not covered by SEED");
    }

    let (status, ..) = send(&app, delete_request("password123", Some(&token))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Both users were seeded alike, so exactly half of every table is left.
    let expected: Vec<_> = before
        .into_iter()
        .map(|(table, count)| (table, count / 2))
        .collect();
    assert_eq!(row_counts(&pool).await, expected);

    let (status, nodes, _) = send(
        &app,
        req("GET", "/api/nodes", Value::Null, Some(&other_token)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(nodes.as_array().unwrap().len(), 2);
}

#[sqlx::test]
async fn wrong_password_is_400_and_deletes_nothing(pool: PgPool) {
    let app = app(pool);
    let (token, cookie) = signup(&app, "wrong@example.com").await;
    assert_eq!(create_node(&app, &token).await, StatusCode::CREATED);

    let (status, body, set_cookie) =
        send(&app, delete_request("not-my-password", Some(&token))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "current password is incorrect");
    assert!(set_cookie.is_none());

    let (status, nodes, _) = send(&app, req("GET", "/api/nodes", Value::Null, Some(&token))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(nodes.as_array().unwrap().len(), 1);
    let (status, ..) = send(&app, refresh_request(&cookie)).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn requires_a_bearer_token(pool: PgPool) {
    let app = app(pool);
    let (_, cookie) = signup(&app, "nobearer@example.com").await;

    let mut request = delete_request("password123", None);
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    let (status, ..) = send(&app, request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, ..) = send(&app, login_request("nobearer@example.com")).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn every_old_credential_stops_working(pool: PgPool) {
    let app = app(pool);
    let (jwt, cookie) = signup(&app, "gone@example.com").await;
    let (status, created, _) = send(
        &app,
        req("POST", "/api/tokens", json!({"name": "script"}), Some(&jwt)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let personal = created["raw_token"].as_str().unwrap();
    let (status, ..) = send(&app, req("GET", "/api/nodes", Value::Null, Some(personal))).await;
    assert_eq!(status, StatusCode::OK);

    let mut request = delete_request("password123", Some(&jwt));
    request
        .headers_mut()
        .insert(header::COOKIE, cookie.parse().unwrap());
    let (status, _, set_cookie) = send(&app, request).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let set_cookie = set_cookie.unwrap();
    assert!(set_cookie.starts_with("refresh_token=;"), "{set_cookie}");
    assert!(set_cookie.contains("Max-Age=0"), "{set_cookie}");

    for token in [jwt.as_str(), personal] {
        for uri in ["/api/nodes", "/api/settings", "/api/auth/me"] {
            let (status, ..) = send(&app, req("GET", uri, Value::Null, Some(token))).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        }
        assert_eq!(create_node(&app, token).await, StatusCode::UNAUTHORIZED);
    }

    let (status, ..) = send(&app, refresh_request(&cookie)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, ..) = send(&app, login_request("gone@example.com")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn signing_up_again_starts_empty_and_does_not_revive_the_old_session(pool: PgPool) {
    let app = app(pool);
    let (old_token, _) = signup(&app, "again@example.com").await;
    assert_eq!(create_node(&app, &old_token).await, StatusCode::CREATED);
    let (status, ..) = send(&app, delete_request("password123", Some(&old_token))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (new_token, _) = signup(&app, "again@example.com").await;
    let list = |token| req("GET", "/api/nodes", Value::Null, Some(token));
    let (status, nodes, _) = send(&app, list(&new_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(nodes.as_array().unwrap().is_empty());
    let (status, ..) = send(&app, list(&old_token)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
