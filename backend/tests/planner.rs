use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use loom::app::build_router;
use loom::state::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const TEST_JWT_SECRET: &str = "test-only-secret";

const TEST_PEER: std::net::SocketAddr = std::net::SocketAddr::new(
    std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
    12345,
);

fn app(pool: PgPool) -> axum::Router {
    build_router(AppState::new(pool, TEST_JWT_SECRET))
}

async fn call(
    app: &axum::Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .extension(ConnectInfo(TEST_PEER))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn signup(app: &axum::Router, email: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/signup")
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(TEST_PEER))
        .body(Body::from(
            json!({"email": email, "password": "password123"}).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["access_token"].as_str().unwrap().to_owned()
}

async fn create_node(app: &axum::Router, token: &str, kind: &str, title: &str) -> String {
    let (status, body) = call(
        app,
        token,
        "POST",
        "/api/nodes",
        json!({"kind": kind, "title": title}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

async fn create_row(app: &axum::Router, token: &str, title: &str) -> String {
    let (status, body) = call(
        app,
        token,
        "POST",
        "/api/planner/rows",
        json!({"title": title}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_owned()
}

async fn create_task(app: &axum::Router, token: &str, node_id: &str, body: Value) -> Value {
    let (status, task) = call(
        app,
        token,
        "POST",
        &format!("/api/nodes/{node_id}/tasks"),
        body,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{task}");
    task
}

async fn planner(app: &axum::Router, token: &str) -> Value {
    let (status, body) = call(app, token, "GET", "/api/planner", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    body
}

#[sqlx::test]
async fn tasks_are_created_placed_and_listed(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "tasks@example.com").await;
    let project = create_node(&app, &token, "project", "A").await;
    let study = create_node(&app, &token, "study", "D").await;
    let row = create_row(&app, &token, "Row 1").await;

    let task = create_task(
        &app,
        &token,
        &project,
        json!({"title": " Release v2.2 ", "duration": 4, "row_id": row, "start_unit": 0,
               "color": "#a3c9ff", "description": "ship it"}),
    )
    .await;
    assert_eq!(task["title"], "Release v2.2");
    // Placed at unit 0, under the Now line from the start.
    assert_eq!(task["status"], "in_progress");
    assert_eq!(task["duration"], 4);
    create_task(&app, &token, &study, json!({"title": "Learn D"})).await;

    let body = planner(&app, &token).await;
    assert_eq!(body["now_unit"], 0);
    assert_eq!(body["rows"][0]["title"], "Row 1");
    let tasks = body["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0]["row_id"], row.as_str());
    assert!(tasks[1]["row_id"].is_null() && tasks[1]["start_unit"].is_null());

    let (status, listed) = call(
        &app,
        &token,
        "GET",
        &format!("/api/nodes/{project}/tasks"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // Node reads carry the task counts.
    let (_, node) = call(
        &app,
        &token,
        "GET",
        &format!("/api/nodes/{project}"),
        Value::Null,
    )
    .await;
    assert_eq!(node["task_progress"], json!({"done": 0, "total": 1}));
}

#[sqlx::test]
async fn tasks_only_belong_to_projects_and_studies(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "kinds@example.com").await;
    let idea = create_node(&app, &token, "idea", "idea").await;
    let path = create_node(&app, &token, "path", "path").await;
    for node in [&idea, &path] {
        let (status, _) = call(
            &app,
            &token,
            "POST",
            &format!("/api/nodes/{node}/tasks"),
            json!({"title": "t"}),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // Moving a task onto an idea is rejected too.
    let project = create_node(&app, &token, "project", "p").await;
    let task = create_task(&app, &token, &project, json!({"title": "t"})).await;
    let (status, _) = call(
        &app,
        &token,
        "PATCH",
        &format!("/api/tasks/{}", task["id"].as_str().unwrap()),
        json!({"node_id": idea}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Demoting the project to an idea drops its tasks.
    let (status, _) = call(
        &app,
        &token,
        "PATCH",
        &format!("/api/nodes/{project}"),
        json!({"kind": "idea"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        planner(&app, &token).await["tasks"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
async fn task_input_is_validated(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "validate@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let uri = format!("/api/nodes/{project}/tasks");
    for body in [
        json!({"title": "  "}),
        json!({"title": "t", "duration": 0}),
        json!({"title": "t", "color": "red"}),
        json!({"title": "t", "row_id": row}),
        json!({"title": "t", "start_unit": 2}),
        json!({"title": "t", "row_id": row, "start_unit": -1}),
    ] {
        let (status, _) = call(&app, &token, "POST", &uri, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    for body in [json!({"title": ""}), json!({"title": "   "})] {
        let (status, _) = call(&app, &token, "POST", "/api/planner/rows", body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = call(&app, &token, "POST", "/api/planner/sections", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

#[sqlx::test]
async fn tasks_in_a_row_cannot_overlap(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "overlap@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let other_row = create_row(&app, &token, "Row 2").await;
    let first = create_task(
        &app,
        &token,
        &project,
        json!({"title": "a", "row_id": row, "start_unit": 0, "duration": 4}),
    )
    .await;
    let uri = format!("/api/nodes/{project}/tasks");

    let (status, _) = call(
        &app,
        &token,
        "POST",
        &uri,
        json!({"title": "b", "row_id": row, "start_unit": 3, "duration": 2}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Back to back is fine, and so is the same span in another row.
    let second = create_task(
        &app,
        &token,
        &project,
        json!({"title": "b", "row_id": row, "start_unit": 4, "duration": 2}),
    )
    .await;
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "c", "row_id": other_row, "start_unit": 0, "duration": 4}),
    )
    .await;

    // Growing the first task into the second is rejected; moving it isn't
    // checked against itself.
    let first_uri = format!("/api/tasks/{}", first["id"].as_str().unwrap());
    let (status, _) = call(&app, &token, "PATCH", &first_uri, json!({"duration": 5})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = call(
        &app,
        &token,
        "PATCH",
        &first_uri,
        json!({"start_unit": 0, "duration": 3}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(second["start_unit"], 4);
}

#[sqlx::test]
async fn deleting_rows_and_sections_keeps_tasks_and_rows(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "delete@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let root_row = create_row(&app, &token, "Root").await;
    let (_, section) = call(
        &app,
        &token,
        "POST",
        "/api/planner/sections",
        json!({"title": "Section 1"}),
    )
    .await;
    let section_id = section["id"].as_str().unwrap();
    let (status, inner) = call(
        &app,
        &token,
        "POST",
        "/api/planner/rows",
        json!({"title": "Inner", "section_id": section_id}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let inner_id = inner["id"].as_str().unwrap();
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "t", "row_id": inner_id, "start_unit": 2}),
    )
    .await;

    let (status, _) = call(
        &app,
        &token,
        "DELETE",
        &format!("/api/planner/sections/{section_id}"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let body = planner(&app, &token).await;
    let rows = body["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], root_row.as_str());
    assert_eq!(rows[1]["id"], inner_id);
    assert!(rows[1]["section_id"].is_null());
    assert_eq!(body["tasks"][0]["row_id"], inner_id);

    let (status, _) = call(
        &app,
        &token,
        "DELETE",
        &format!("/api/planner/rows/{inner_id}"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let body = planner(&app, &token).await;
    assert_eq!(body["rows"].as_array().unwrap().len(), 1);
    assert!(body["tasks"][0]["row_id"].is_null());
    assert!(body["tasks"][0]["start_unit"].is_null());
}

#[sqlx::test]
async fn rows_reorder_and_move_between_sections(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "order@example.com").await;
    let first = create_row(&app, &token, "Row 1").await;
    let second = create_row(&app, &token, "Row 2").await;
    let (_, section) = call(
        &app,
        &token,
        "POST",
        "/api/planner/sections",
        json!({"title": "Section 1"}),
    )
    .await;
    let section_id = section["id"].as_str().unwrap();

    let (status, _) = call(
        &app,
        &token,
        "PATCH",
        &format!("/api/planner/rows/{second}"),
        json!({"position": 0}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body = planner(&app, &token).await;
    assert_eq!(body["rows"][0]["id"], second.as_str());

    let (status, moved) = call(
        &app,
        &token,
        "PATCH",
        &format!("/api/planner/rows/{first}"),
        json!({"section_id": section_id, "title": "Renamed"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["section_id"], section_id);
    assert_eq!(moved["title"], "Renamed");

    let (status, back) = call(
        &app,
        &token,
        "PATCH",
        &format!("/api/planner/rows/{first}"),
        json!({"section_id": null}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(back["section_id"].is_null());
}

#[sqlx::test]
async fn planner_data_is_scoped_to_its_owner(pool: PgPool) {
    let app = app(pool);
    let owner = signup(&app, "owner@example.com").await;
    let intruder = signup(&app, "intruder@example.com").await;
    let project = create_node(&app, &owner, "project", "p").await;
    let row = create_row(&app, &owner, "Row 1").await;
    let (_, section) = call(
        &app,
        &owner,
        "POST",
        "/api/planner/sections",
        json!({"title": "Section 1"}),
    )
    .await;
    let section_id = section["id"].as_str().unwrap().to_owned();
    let task = create_task(
        &app,
        &owner,
        &project,
        json!({"title": "secret", "row_id": row, "start_unit": 0}),
    )
    .await;
    let task_id = task["id"].as_str().unwrap();

    let body = planner(&app, &intruder).await;
    assert!(body["tasks"].as_array().unwrap().is_empty());
    assert!(body["rows"].as_array().unwrap().is_empty());
    assert!(body["sections"].as_array().unwrap().is_empty());

    let intruder_project = create_node(&app, &intruder, "project", "mine").await;
    let intruder_row = create_row(&app, &intruder, "Mine").await;
    let attempts = [
        ("GET", format!("/api/nodes/{project}/tasks"), Value::Null),
        (
            "POST",
            format!("/api/nodes/{project}/tasks"),
            json!({"title": "x"}),
        ),
        (
            "PATCH",
            format!("/api/tasks/{task_id}"),
            json!({"title": "x"}),
        ),
        ("DELETE", format!("/api/tasks/{task_id}"), Value::Null),
        (
            "PATCH",
            format!("/api/planner/rows/{row}"),
            json!({"title": "x"}),
        ),
        ("DELETE", format!("/api/planner/rows/{row}"), Value::Null),
        (
            "PATCH",
            format!("/api/planner/sections/{section_id}"),
            json!({"title": "x"}),
        ),
        (
            "DELETE",
            format!("/api/planner/sections/{section_id}"),
            Value::Null,
        ),
        // Their own task can't go into the owner's row, nor their row into the owner's section.
        (
            "POST",
            format!("/api/nodes/{intruder_project}/tasks"),
            json!({"title": "x", "row_id": row, "start_unit": 5}),
        ),
        (
            "PATCH",
            format!("/api/planner/rows/{intruder_row}"),
            json!({"section_id": section_id}),
        ),
        (
            "POST",
            "/api/planner/rows".to_owned(),
            json!({"title": "x", "section_id": section_id}),
        ),
    ];
    for (method, uri, body) in attempts {
        let (status, _) = call(&app, &intruder, method, &uri, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
    // And moving the owner's task onto the intruder's node is a 404 from their side.
    let (status, _) = call(
        &app,
        &owner,
        "PATCH",
        &format!("/api/tasks/{task_id}"),
        json!({"node_id": intruder_project}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let body = planner(&app, &owner).await;
    assert_eq!(body["tasks"][0]["title"], "secret");
    assert_eq!(body["rows"][0]["title"], "Row 1");
    assert_eq!(body["sections"][0]["title"], "Section 1");
}

async fn node_status(app: &axum::Router, token: &str, node_id: &str) -> Value {
    let (status, node) = call(
        app,
        token,
        "GET",
        &format!("/api/nodes/{node_id}"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    node["status"].clone()
}

async fn set_now(app: &axum::Router, token: &str, now_unit: i32) -> Value {
    let (status, body) = call(
        app,
        token,
        "PUT",
        "/api/planner/now",
        json!({"now_unit": now_unit}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn patch_settings(app: &axum::Router, token: &str, changes: Value) {
    let (status, body) = call(app, token, "PATCH", "/api/settings", changes).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

async fn count(app: &axum::Router, token: &str, uri: &str) -> usize {
    let (status, body) = call(app, token, "GET", uri, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    body.as_array().unwrap().len()
}

#[sqlx::test]
async fn now_line_sets_task_statuses(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "now@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let first = create_task(
        &app,
        &token,
        &project,
        json!({"title": "a", "row_id": row, "start_unit": 0, "duration": 5}),
    )
    .await;
    // Unit 0 sits under the line from the start.
    assert_eq!(first["status"], "in_progress");
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "b", "row_id": row, "start_unit": 5, "duration": 2}),
    )
    .await;

    let statuses = |body: &Value| -> Vec<String> {
        body["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|task| task["status"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        statuses(&set_now(&app, &token, 4).await),
        ["in_progress", "not_started"]
    );
    assert_eq!(
        statuses(&set_now(&app, &token, 5).await),
        ["completed", "in_progress"]
    );
    assert_eq!(
        statuses(&set_now(&app, &token, 9).await),
        ["completed", "completed"]
    );

    let (status, _) = call(
        &app,
        &token,
        "PUT",
        "/api/planner/now",
        json!({"now_unit": -1}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A placed task's status is the line's while auto status is on...
    let uri = format!("/api/tasks/{}", first["id"].as_str().unwrap());
    let (status, _) = call(
        &app,
        &token,
        "PATCH",
        &uri,
        json!({"status": "not_started"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // ...an unplaced one's stays the user's...
    let (status, body) = call(
        &app,
        &token,
        "PATCH",
        &uri,
        json!({"row_id": null, "start_unit": null, "status": "not_started"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "not_started");
    // ...and with auto status off, a placed one's is the user's too.
    patch_settings(&app, &token, json!({"planner_auto_status": false})).await;
    let (status, body) = call(
        &app,
        &token,
        "PATCH",
        &uri,
        json!({"row_id": row, "start_unit": 0, "status": "not_started"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "not_started");
    // Turning it back on lines the task up again.
    patch_settings(&app, &token, json!({"planner_auto_status": true})).await;
    assert_eq!(statuses(&planner(&app, &token).await)[0], "completed");
}

#[sqlx::test]
async fn task_progress_drives_the_node(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "drive@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "later", "row_id": row, "start_unit": 2, "duration": 2}),
    )
    .await;
    assert_eq!(node_status(&app, &token, &project).await, "queued");

    set_now(&app, &token, 2).await;
    assert_eq!(node_status(&app, &token, &project).await, "active");
    assert_eq!(
        count(&app, &token, &format!("/api/nodes/{project}/periods")).await,
        1
    );
    assert_eq!(
        count(&app, &token, &format!("/api/nodes/{project}/pokes")).await,
        0
    );

    set_now(&app, &token, 4).await;
    assert_eq!(node_status(&app, &token, &project).await, "done");
    assert_eq!(
        count(&app, &token, &format!("/api/nodes/{project}/pokes")).await,
        1
    );

    // Moving the line back reopens it.
    set_now(&app, &token, 3).await;
    assert_eq!(node_status(&app, &token, &project).await, "active");

    // Pausing is opt-in.
    set_now(&app, &token, 0).await;
    assert_eq!(node_status(&app, &token, &project).await, "active");
    patch_settings(&app, &token, json!({"planner_pause_nodes": true})).await;
    set_now(&app, &token, 3).await;
    set_now(&app, &token, 0).await;
    assert_eq!(node_status(&app, &token, &project).await, "paused");
}

#[sqlx::test]
async fn node_automations_can_be_turned_off(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "off@example.com").await;
    patch_settings(
        &app,
        &token,
        json!({"planner_activate_nodes": false, "planner_complete_nodes": false,
               "planner_poke_on_complete": false}),
    )
    .await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "t", "row_id": row, "start_unit": 0, "duration": 1}),
    )
    .await;
    assert_eq!(node_status(&app, &token, &project).await, "queued");
    set_now(&app, &token, 1).await;
    assert_eq!(node_status(&app, &token, &project).await, "queued");
    assert_eq!(
        count(&app, &token, &format!("/api/nodes/{project}/pokes")).await,
        0
    );
}

#[sqlx::test]
async fn deleting_the_last_open_task_completes_the_node(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "last@example.com").await;
    patch_settings(&app, &token, json!({"planner_auto_status": false})).await;
    let study = create_node(&app, &token, "study", "s").await;
    create_task(
        &app,
        &token,
        &study,
        json!({"title": "done", "status": "completed"}),
    )
    .await;
    assert_eq!(node_status(&app, &token, &study).await, "done");
    let open = create_task(&app, &token, &study, json!({"title": "open"})).await;
    // A new not-started task doesn't reopen anything by itself.
    assert_eq!(node_status(&app, &token, &study).await, "done");
    let uri = format!("/api/tasks/{}", open["id"].as_str().unwrap());
    let (status, _) = call(
        &app,
        &token,
        "PATCH",
        &uri,
        json!({"status": "in_progress"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(node_status(&app, &token, &study).await, "active");
    let (status, _) = call(&app, &token, "DELETE", &uri, Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(node_status(&app, &token, &study).await, "done");
}

#[sqlx::test]
async fn dashboard_lists_active_tasks(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "dash@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let current = create_task(
        &app,
        &token,
        &project,
        json!({"title": "now", "row_id": row, "start_unit": 0, "duration": 3}),
    )
    .await;
    create_task(
        &app,
        &token,
        &project,
        json!({"title": "later", "row_id": row, "start_unit": 3}),
    )
    .await;
    set_now(&app, &token, 1).await;

    let (status, body) = call(&app, &token, "GET", "/api/dashboard", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["planner_now_unit"], 1);
    let active = body["active_tasks"].as_array().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0]["id"], current["id"]);

    // Another account sees none of them.
    let other = signup(&app, "dash-other@example.com").await;
    let (_, body) = call(&app, &other, "GET", "/api/dashboard", Value::Null).await;
    assert!(body["active_tasks"].as_array().unwrap().is_empty());
}

/// `(title, row_id, start_unit, status, color)` of every task, sorted by title.
async fn task_state(app: &axum::Router, token: &str) -> Vec<[Value; 5]> {
    let body = planner(app, token).await;
    let mut tasks: Vec<_> = body["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| {
            ["title", "row_id", "start_unit", "status", "color"].map(|key| task[key].clone())
        })
        .collect();
    tasks.sort_by_key(|task| task[0].as_str().unwrap().to_owned());
    tasks
}

#[sqlx::test]
async fn tasks_move_as_a_group(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "group@example.com").await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let mut ids = Vec::new();
    for (title, start) in [("a", 0), ("b", 2), ("c", 8)] {
        let body = json!({"title": title, "row_id": row, "start_unit": start, "duration": 2});
        ids.push(create_task(&app, &token, &project, body).await["id"].clone());
    }

    // "a" lands on the spot "b" leaves in the same request.
    let (status, body) = call(
        &app,
        &token,
        "PATCH",
        "/api/tasks",
        json!({"tasks": [
            {"id": ids[0], "start_unit": 2},
            {"id": ids[1], "start_unit": 4},
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body[0]["start_unit"], 2);
    assert_eq!(body[1]["start_unit"], 4);

    let before = task_state(&app, &token).await;
    let missing = "00000000-0000-0000-0000-000000000000";
    let rejected = [
        // "b" would run into "c", which stays put.
        (
            json!([{"id": ids[0], "start_unit": 5}, {"id": ids[1], "start_unit": 7}]),
            StatusCode::BAD_REQUEST,
        ),
        // The two would overlap each other.
        (
            json!([{"id": ids[0], "start_unit": 20}, {"id": ids[1], "start_unit": 21}]),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!([{"id": ids[0], "start_unit": 20}, {"id": ids[0], "start_unit": 30}]),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!([{"id": ids[0], "start_unit": 20}, {"id": missing, "start_unit": 30}]),
            StatusCode::NOT_FOUND,
        ),
        // Auto status is on, so a placed task's status isn't hand-editable.
        (
            json!([{"id": ids[0], "color": "#a3c9ff"}, {"id": ids[2], "status": "in_progress"}]),
            StatusCode::BAD_REQUEST,
        ),
    ];
    for (tasks, expected) in rejected {
        let body = json!({ "tasks": tasks });
        let (status, _) = call(&app, &token, "PATCH", "/api/tasks", body.clone()).await;
        assert_eq!(status, expected, "{body}");
        assert_eq!(task_state(&app, &token).await, before, "{body}");
    }

    let (status, _) = call(
        &app,
        &token,
        "POST",
        "/api/tasks/delete",
        json!({"task_ids": [ids[0], missing]}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(task_state(&app, &token).await, before);
}

#[sqlx::test]
async fn group_changes_run_the_automations_once(pool: PgPool) {
    let app = app(pool);
    let token = signup(&app, "once@example.com").await;
    patch_settings(&app, &token, json!({"planner_auto_status": false})).await;
    let project = create_node(&app, &token, "project", "p").await;
    let row = create_row(&app, &token, "Row 1").await;
    let mut ids = Vec::new();
    for start in 0..4 {
        let body = json!({"title": format!("t{start}"), "row_id": row, "start_unit": start});
        ids.push(create_task(&app, &token, &project, body).await["id"].clone());
    }

    let (status, body) = call(
        &app,
        &token,
        "PATCH",
        "/api/tasks",
        json!({"tasks": [
            {"id": ids[0], "status": "completed", "color": "#a3c9ff"},
            {"id": ids[1], "status": "completed", "color": "#a3c9ff"},
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body[1]["color"], "#a3c9ff");
    assert_eq!(
        count(&app, &token, &format!("/api/nodes/{project}/pokes")).await,
        1
    );
    assert_ne!(node_status(&app, &token, &project).await, "done");

    // Only completed tasks are left once the open ones are gone.
    let (status, _) = call(
        &app,
        &token,
        "POST",
        "/api/tasks/delete",
        json!({"task_ids": [ids[2], ids[3]]}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(task_state(&app, &token).await.len(), 2);
    assert_eq!(node_status(&app, &token, &project).await, "done");
}

#[sqlx::test]
async fn group_changes_are_scoped_to_their_owner(pool: PgPool) {
    let app = app(pool);
    let owner = signup(&app, "owner@example.com").await;
    let intruder = signup(&app, "intruder@example.com").await;
    let project = create_node(&app, &owner, "project", "p").await;
    let row = create_row(&app, &owner, "Row 1").await;
    let body = json!({"title": "secret", "row_id": row, "start_unit": 0});
    let secret = create_task(&app, &owner, &project, body).await["id"].clone();
    let intruder_project = create_node(&app, &intruder, "project", "mine").await;
    let own = create_task(&app, &intruder, &intruder_project, json!({"title": "own"})).await["id"]
        .clone();
    let owner_before = task_state(&app, &owner).await;
    let intruder_before = task_state(&app, &intruder).await;

    // Their own task listed first must not slip through with the foreign one.
    let attempts = [
        (
            "PATCH",
            "/api/tasks",
            json!({"tasks": [{"id": own, "title": "x"}, {"id": secret, "title": "x"}]}),
        ),
        (
            "PATCH",
            "/api/tasks",
            json!({"tasks": [{"id": own, "row_id": row, "start_unit": 5}]}),
        ),
        (
            "PATCH",
            "/api/tasks",
            json!({"tasks": [{"id": own, "node_id": project}]}),
        ),
        (
            "POST",
            "/api/tasks/delete",
            json!({"task_ids": [own, secret]}),
        ),
    ];
    for (method, uri, body) in attempts {
        let (status, _) = call(&app, &intruder, method, uri, body.clone()).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri} {body}");
        assert_eq!(task_state(&app, &owner).await, owner_before);
        assert_eq!(task_state(&app, &intruder).await, intruder_before);
    }
}
