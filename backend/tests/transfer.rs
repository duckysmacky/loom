//! Export and import of an account's data: what a file holds, how it merges
//! into an account that has some of it already, and what gets refused.

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use loom::app::build_router;
use loom::state::AppState;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const TEST_PEER: std::net::SocketAddr = std::net::SocketAddr::new(
    std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
    12345,
);

fn app(pool: PgPool) -> axum::Router {
    build_router(AppState::new(pool, "test-only-secret"))
}

async fn send_raw(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: impl Into<Body>,
    token: &str,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .extension(ConnectInfo(TEST_PEER))
        .body(body.into())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Value,
    token: &str,
) -> (StatusCode, Value) {
    send_raw(app, method, uri, body.to_string(), token).await
}

/// Sends a request that must succeed.
async fn ok(app: &axum::Router, method: &str, uri: &str, body: Value, token: &str) -> Value {
    let (status, response) = send(app, method, uri, body, token).await;
    assert!(status.is_success(), "{method} {uri}: {status} {response}");
    response
}

async fn signup(app: &axum::Router, email: &str) -> String {
    let body = json!({"email": email, "password": "password123"});
    let response = ok(app, "POST", "/api/auth/signup", body, "").await;
    response["access_token"].as_str().unwrap().to_owned()
}

async fn create(app: &axum::Router, token: &str, uri: &str, body: Value) -> String {
    let response = ok(app, "POST", uri, body, token).await;
    response["id"].as_str().unwrap().to_owned()
}

async fn export(app: &axum::Router, token: &str) -> Value {
    ok(app, "GET", "/api/export", Value::Null, token).await
}

fn find<'a>(list: &'a Value, key: &str, value: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|item| item[key] == value)
        .unwrap_or_else(|| panic!("no {value} in {list}"))
}

/// An account with at least one of everything that is exported.
async fn seed(app: &axum::Router, token: &str) {
    let path = create(
        app,
        token,
        "/api/nodes",
        json!({"kind": "path", "title": "Rust path"}),
    )
    .await;
    let project = create(
        app,
        token,
        "/api/nodes",
        json!({"kind": "project", "title": "Build Loom", "status": "active",
               "color": "#a3c9ff", "notes": "**hi**"}),
    )
    .await;
    let study = create(
        app,
        token,
        "/api/nodes",
        json!({"kind": "study", "title": "Rust book", "progress_current": 3,
               "progress_total": 20, "progress_unit": "chapters"}),
    )
    .await;
    create(
        app,
        token,
        "/api/nodes",
        json!({"kind": "idea", "title": "Someday", "archived": true}),
    )
    .await;
    for (from, to, kind) in [(&study, &path, "part_of"), (&project, &study, "requires")] {
        let edge = json!({"from_node_id": from, "to_node_id": to, "kind": kind});
        create(app, token, "/api/edges", edge).await;
    }
    for title in ["Design", "Code"] {
        let uri = format!("/api/nodes/{project}/checklist");
        create(app, token, &uri, json!({"title": title})).await;
    }
    let topic = create(app, token, "/api/topics", json!({"name": "rust"})).await;
    let uri = format!("/api/nodes/{study}/topics");
    ok(app, "POST", &uri, json!({"topic_id": topic}), token).await;
    let uri = format!("/api/nodes/{study}/pokes");
    create(
        app,
        token,
        &uri,
        json!({"poked_at": "2026-01-02T03:04:05Z"}),
    )
    .await;

    for (node, x) in [(&path, 10.5), (&study, 60.0)] {
        let uri = format!("/api/nodes/{node}");
        let position = json!({"canvas_x": x, "canvas_y": 80.0});
        ok(app, "PATCH", &uri, position, token).await;
    }
    let order = json!({"node_ids": [study, project]});
    ok(app, "PUT", "/api/nodes/order", order, token).await;
    let note = create(
        app,
        token,
        "/api/canvas/notes",
        json!({"body": "Remember", "canvas_x": 20.0, "canvas_y": 90.0, "path_id": path}),
    )
    .await;
    let arrow = json!({"from_note_id": note, "to_node_id": project, "to_side": "top"});
    create(app, token, "/api/canvas/arrows", arrow).await;

    let section = json!({"title": "Autumn"});
    let section = create(app, token, "/api/planner/sections", section).await;
    let row = json!({"title": "Evenings", "section_id": section});
    let row = create(app, token, "/api/planner/rows", row).await;
    let uri = format!("/api/nodes/{project}/tasks");
    let placed = json!({"title": "Spec", "row_id": row, "start_unit": 2, "duration": 3});
    create(app, token, &uri, placed).await;
    create(app, token, &uri, json!({"title": "Later"})).await;
    ok(
        app,
        "PUT",
        "/api/planner/now",
        json!({"now_unit": 4}),
        token,
    )
    .await;
}

/// An export with every id replaced by the title of what it names, and
/// lists sorted, so exports of different accounts compare equal.
fn normalized(export: &Value) -> Value {
    let mut text = export.to_string();
    for (pointer, name) in [
        ("/nodes", "title"),
        ("/topics/items", "name"),
        ("/layout/notes", "body"),
        ("/planner/sections", "title"),
        ("/planner/rows", "title"),
    ] {
        for item in export.pointer(pointer).unwrap().as_array().unwrap() {
            let (id, name) = (item["id"].as_str().unwrap(), item[name].as_str().unwrap());
            text = text.replace(id, name);
        }
    }
    let mut value: Value = serde_json::from_str(&text).unwrap();
    value["exported_at"] = Value::Null;
    sort_lists(&mut value);
    value
}

fn sort_lists(value: &mut Value) {
    match value {
        Value::Array(items) => {
            items.iter_mut().for_each(sort_lists);
            items.sort_by_key(Value::to_string);
        }
        Value::Object(map) => map.values_mut().for_each(sort_lists),
        _ => {}
    }
}

#[sqlx::test]
async fn round_trips_between_accounts_on_one_host(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let bob = signup(&app, "bob@example.com").await;
    seed(&app, &alice).await;
    let file = export(&app, &alice).await;
    for section in ["nodes", "edges", "checklist", "pokes", "periods"] {
        assert!(!file[section].as_array().unwrap().is_empty(), "{section}");
    }

    let result = ok(&app, "POST", "/api/import", file.clone(), &bob).await;
    assert_eq!(result["nodes_added"], 4);
    assert_eq!(result["tasks_unplaced"], 0);

    let copy = export(&app, &bob).await;
    assert_eq!(normalized(&copy), normalized(&file));
    assert_eq!(
        normalized(&export(&app, &alice).await),
        normalized(&file),
        "the source account is untouched"
    );

    // The ids belong to alice, yet bob's second import finds his copies.
    let (status, _) = send(&app, "POST", "/api/import", file.clone(), &bob).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let uri = "/api/import?on_clash=override";
    let result = ok(&app, "POST", uri, file.clone(), &bob).await;
    assert_eq!(result["nodes_added"], 0);
    assert_eq!(result["nodes_replaced"], 4);
    assert_eq!(normalized(&export(&app, &bob).await), normalized(&file));
}

#[sqlx::test]
async fn keeps_ids_on_another_host(pool: PgPool) {
    let app = app(pool.clone());
    let alice = signup(&app, "alice@example.com").await;
    seed(&app, &alice).await;
    let file = export(&app, &alice).await;
    sqlx::query!("DELETE FROM users")
        .execute(&pool)
        .await
        .unwrap();

    let bob = signup(&app, "bob@example.com").await;
    ok(&app, "POST", "/api/import", file.clone(), &bob).await;
    let mut copy = export(&app, &bob).await;
    copy["exported_at"] = file["exported_at"].clone();
    assert_eq!(copy, file);
}

#[sqlx::test]
async fn clashes_are_previewed_then_skipped_or_overridden(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    seed(&app, &alice).await;
    let file = export(&app, &alice).await;

    // Since the export: a project changed, the idea was deleted, one is new.
    let project = find(&file["nodes"], "title", "Build Loom")["id"]
        .as_str()
        .unwrap();
    let project_uri = format!("/api/nodes/{project}");
    let changes = json!({"title": "Ship Loom", "status": "done"});
    ok(&app, "PATCH", &project_uri, changes, &alice).await;
    let idea = find(&file["nodes"], "title", "Someday")["id"]
        .as_str()
        .unwrap();
    ok(
        &app,
        "DELETE",
        &format!("/api/nodes/{idea}"),
        Value::Null,
        &alice,
    )
    .await;
    let new = json!({"kind": "project", "title": "Brand new"});
    create(&app, &alice, "/api/nodes", new).await;
    let before = export(&app, &alice).await;

    let preview = ok(&app, "POST", "/api/import/preview", file.clone(), &alice).await;
    assert_eq!(preview["nodes"], 4);
    assert_eq!(preview["clashing_nodes"].as_array().unwrap().len(), 3);
    assert_eq!(preview["clashing_topics"], json!(["rust"]));
    assert_eq!(preview["other_clashes"], 3);

    let (status, _) = send(&app, "POST", "/api/import", file.clone(), &alice).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(normalized(&export(&app, &alice).await), normalized(&before));

    let uri = "/api/import?on_clash=skip";
    let result = ok(&app, "POST", uri, file.clone(), &alice).await;
    assert_eq!(result["nodes_added"], 1);
    assert_eq!(result["nodes_kept"], 3);
    let skipped = export(&app, &alice).await;
    assert_eq!(skipped["nodes"].as_array().unwrap().len(), 5);
    assert_eq!(find(&skipped["nodes"], "id", project)["status"], "done");
    for section in ["edges", "checklist", "pokes", "periods", "planner"] {
        assert_eq!(skipped[section], before[section], "{section}");
    }

    let uri = "/api/import?on_clash=override";
    ok(&app, "POST", uri, file.clone(), &alice).await;
    let overridden = export(&app, &alice).await;
    assert_eq!(overridden["nodes"].as_array().unwrap().len(), 5);
    find(&overridden["nodes"], "title", "Brand new");
    assert_eq!(
        find(&overridden["nodes"], "id", project),
        find(&file["nodes"], "id", project)
    );
    for section in [
        "edges",
        "checklist",
        "topics",
        "pokes",
        "periods",
        "planner",
    ] {
        assert_eq!(overridden[section], file[section], "{section}");
    }
}

#[sqlx::test]
async fn titles_match_only_when_unambiguous(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let bob = signup(&app, "bob@example.com").await;
    for title in ["Garden", "Twin", "Twin"] {
        create(
            &app,
            &alice,
            "/api/nodes",
            json!({"kind": "project", "title": title}),
        )
        .await;
    }
    for title in [" garden", "Twin"] {
        create(
            &app,
            &bob,
            "/api/nodes",
            json!({"kind": "project", "title": title}),
        )
        .await;
    }
    create(
        &app,
        &bob,
        "/api/nodes",
        json!({"kind": "study", "title": "Garden"}),
    )
    .await;

    let file = export(&app, &alice).await;
    let preview = ok(&app, "POST", "/api/import/preview", file.clone(), &bob).await;
    assert_eq!(
        preview["clashing_nodes"],
        json!([{"kind": "project", "title": "Garden"}])
    );
    let uri = "/api/import?on_clash=override";
    let result = ok(&app, "POST", uri, file, &bob).await;
    assert_eq!(result["nodes_added"], 2);
    assert_eq!(result["nodes_replaced"], 1);
}

#[sqlx::test]
async fn parts_left_out_of_the_file_survive_an_override(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    seed(&app, &alice).await;
    let full = export(&app, &alice).await;

    let uri = "/api/export?topics=false&pokes=false&periods=false&layout=false&planner=false";
    let slim = ok(&app, "GET", uri, Value::Null, &alice).await;
    for section in ["topics", "pokes", "periods", "layout", "planner"] {
        assert!(slim.get(section).is_none(), "{section} was not asked for");
    }
    ok(
        &app,
        "POST",
        "/api/import?on_clash=override",
        slim.clone(),
        &alice,
    )
    .await;
    assert_eq!(normalized(&export(&app, &alice).await), normalized(&full));

    // A node the file finishes doesn't keep its period running.
    let mut finished = slim;
    for node in finished["nodes"].as_array_mut().unwrap() {
        if node["title"] == "Build Loom" {
            node["status"] = json!("done");
        }
    }
    ok(
        &app,
        "POST",
        "/api/import?on_clash=override",
        finished,
        &alice,
    )
    .await;
    let after = export(&app, &alice).await;
    assert!(!after["periods"][0]["ended_at"].is_null());
}

#[sqlx::test]
async fn a_changed_kind_drops_what_it_cannot_hold(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let file_path = json!({"kind": "project", "title": "Was a project"});
    let id = create(&app, &alice, "/api/nodes", file_path).await;
    let file = export(&app, &alice).await;

    let uri = format!("/api/nodes/{id}");
    ok(&app, "PATCH", &uri, json!({"kind": "path"}), &alice).await;
    let child = json!({"kind": "study", "title": "Child"});
    let child = create(&app, &alice, "/api/nodes", child).await;
    let edge = json!({"from_node_id": child, "to_node_id": id, "kind": "part_of"});
    create(&app, &alice, "/api/edges", edge).await;

    ok(&app, "POST", "/api/import?on_clash=override", file, &alice).await;
    let after = export(&app, &alice).await;
    assert_eq!(find(&after["nodes"], "id", &id)["kind"], "project");
    assert_eq!(after["edges"], json!([]));
}

#[sqlx::test]
async fn a_taken_planner_slot_leaves_the_task_unplaced(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    seed(&app, &alice).await;
    let file = export(&app, &alice).await;

    let project = find(&file["nodes"], "title", "Build Loom")["id"]
        .as_str()
        .unwrap();
    ok(
        &app,
        "DELETE",
        &format!("/api/nodes/{project}"),
        Value::Null,
        &alice,
    )
    .await;
    let other = json!({"kind": "project", "title": "Other"});
    let other = create(&app, &alice, "/api/nodes", other).await;
    let row = &file["planner"]["rows"][0]["id"];
    let uri = format!("/api/nodes/{other}/tasks");
    let task = json!({"title": "Squatter", "row_id": row, "start_unit": 4});
    create(&app, &alice, &uri, task).await;

    let result = ok(&app, "POST", "/api/import?on_clash=skip", file, &alice).await;
    assert_eq!(result["tasks_unplaced"], 1);
    let tasks = &export(&app, &alice).await["planner"]["tasks"];
    assert!(find(tasks, "title", "Spec")["row_id"].is_null());
    assert_eq!(find(tasks, "title", "Squatter")["start_unit"], 4);
}

#[sqlx::test]
async fn importing_never_pauses_old_nodes(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let bob = signup(&app, "bob@example.com").await;
    seed(&app, &alice).await;
    ok(
        &app,
        "PATCH",
        "/api/settings",
        json!({"stale_auto_pause": true}),
        &bob,
    )
    .await;

    let mut file = export(&app, &alice).await;
    for node in file["nodes"].as_array_mut().unwrap() {
        node["created_at"] = json!("2020-01-01T00:00:00Z");
    }
    ok(&app, "POST", "/api/import", file, &bob).await;
    let nodes = ok(&app, "GET", "/api/nodes", Value::Null, &bob).await;
    let project = find(&nodes, "title", "Build Loom");
    assert_eq!(project["status"], "active");
    assert!(!project["stale_since"].is_null());
}

#[sqlx::test]
async fn bad_files_are_refused_and_nothing_is_written(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let bob = signup(&app, "bob@example.com").await;
    seed(&app, &alice).await;
    let file = export(&app, &alice).await;
    let missing = json!("00000000-0000-4000-8000-000000000000");
    let reversed = |kind: &str| {
        let edge = find(&file["edges"], "kind", "requires");
        json!({"from_node_id": edge["to_node_id"], "to_node_id": edge["from_node_id"],
               "kind": kind, "created_at": edge["created_at"]})
    };

    // Each case breaks one spot of a good file. The last few get past the
    // checks and fail in the database, with earlier sections already written.
    let cases: Vec<(&str, Value)> = vec![
        ("/format", json!("something-else")),
        ("/version", json!(2)),
        ("/nodes", Value::Null),
        ("/nodes/0/title", json!("  ")),
        ("/nodes/0/color", json!("red;}")),
        ("/nodes/0/progress_unit", json!("pages")),
        ("/nodes/0/created_at", json!("+250000-01-01T00:00:00Z")),
        ("/nodes/1/id", file["nodes"][0]["id"].clone()),
        ("/edges/0/to_node_id", missing.clone()),
        ("/edges/0", reversed("requires")),
        ("/edges/0", reversed("part_of")),
        ("/checklist/0/node_id", missing.clone()),
        ("/checklist/0/position", json!(i32::MAX)),
        ("/topics/links/0/topic_id", missing.clone()),
        ("/pokes/0/node_id", missing.clone()),
        ("/pokes/0/poked_at", json!("2999-01-01T00:00:00Z")),
        ("/layout/nodes/0/node_id", missing.clone()),
        ("/layout/notes/0/canvas_width", json!(1.0)),
        ("/layout/arrows/0/from_note_id", missing.clone()),
        ("/planner/now_unit", json!(-1)),
        ("/planner/rows/0/section_id", missing.clone()),
        ("/planner/tasks/0/duration", json!(i32::MAX)),
        ("/planner/tasks/0/node_id", missing),
        ("/nodes/0/title", json!("nul \u{0} byte")),
        ("/periods/0/ended_at", json!("1999-01-01T00:00:00Z")),
        ("/layout/nodes/0/canvas_x", Value::Null),
        ("/layout/arrows/0/from_note_id", Value::Null),
    ];
    for (pointer, value) in cases {
        let mut broken = file.clone();
        *broken.pointer_mut(pointer).unwrap() = value.clone();
        let (status, body) = send(&app, "POST", "/api/import", broken, &bob).await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "{pointer} = {value}: {body}"
        );
    }
    for garbage in ["", "not json", "[]", "{}"] {
        let (status, _) = send_raw(&app, "POST", "/api/import", garbage, &bob).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{garbage}");
    }
    let huge = vec![b' '; 20 * 1024 * 1024 + 1];
    for uri in ["/api/import", "/api/import/preview"] {
        let (status, _) = send_raw(&app, "POST", uri, huge.clone(), &bob).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    }

    let after = export(&app, &bob).await;
    assert_eq!(after["nodes"], json!([]));
    assert_eq!(after["topics"]["items"], json!([]));
    assert_eq!(after["layout"]["notes"], json!([]));
}

#[sqlx::test]
async fn files_over_the_default_body_limit_are_accepted(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let notes = "x".repeat(3 * 1024 * 1024);
    let node = json!({"kind": "project", "title": "Big"});
    create(&app, &alice, "/api/nodes", node).await;
    let mut file = export(&app, &alice).await;
    file["nodes"][0]["notes"] = json!(notes);
    ok(&app, "POST", "/api/import?on_clash=override", file, &alice).await;
}

#[sqlx::test]
async fn exports_hold_no_account_data_and_respect_token_scopes(pool: PgPool) {
    let app = app(pool);
    let alice = signup(&app, "alice@example.com").await;
    let bob = signup(&app, "bob@example.com").await;
    seed(&app, &alice).await;
    ok(
        &app,
        "PATCH",
        "/api/settings",
        json!({"stale_days": 77}),
        &alice,
    )
    .await;

    let mut tokens = Vec::new();
    for scope in ["read", "read_write"] {
        let body = json!({"name": "backup", "scope": scope});
        let created = ok(&app, "POST", "/api/tokens", body, &alice).await;
        tokens.push(created["raw_token"].as_str().unwrap().to_owned());
    }

    let file = export(&app, &tokens[0]).await;
    let text = file.to_string();
    for secret in [
        "alice@", "password", "user_id", "token", "settings", "stale",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
    assert_eq!(export(&app, &bob).await["nodes"], json!([]));

    let uri = "/api/import?on_clash=skip";
    let (status, _) = send(&app, "POST", uri, file.clone(), &tokens[0]).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    ok(&app, "POST", uri, file.clone(), &tokens[1]).await;
    for (method, uri) in [("GET", "/api/export"), ("POST", "/api/import")] {
        let (status, _) = send(&app, method, uri, file.clone(), "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
    }
}
