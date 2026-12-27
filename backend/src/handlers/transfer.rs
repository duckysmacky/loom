use std::collections::{HashMap, HashSet};

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::{Json, extract::State, http::StatusCode};
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::canvas::{check_position, check_size};
use super::error::ApiError;
use super::extract::ApiQuery;
use super::nodes::{MAX_PROGRESS_UNIT_LEN, ONLY_STUDY_PROGRESS};
use super::planner::{MAX_DESCRIPTION_CHARS, MAX_DURATION, MAX_UNIT, clean_title};
use super::validate_color;
use crate::middleware::auth_user::AuthUser;
use crate::models::edge::EdgeKind;
use crate::models::node::NodeKind;
use crate::models::settings::Settings;
use crate::models::transfer::{
    EXPORT_FORMAT, EXPORT_VERSION, ExportFile, ExportHeader, ExportLayout, ExportPlanner,
    ExportQuery, ImportPreview, ImportQuery, ImportResult,
};
use crate::repo::{planner, settings, staleness, transfer};
use crate::state::AppState;

/// Matches `client_max_body_size` in `frontend/nginx.conf` and
/// `MAX_IMPORT_BYTES` in the settings' Data tab.
pub const MAX_IMPORT_BYTES: usize = 20 * 1024 * 1024;

pub async fn export(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiQuery(include): ApiQuery<ExportQuery>,
) -> Result<Json<ExportFile>, ApiError> {
    Ok(Json(transfer::export(user_id, &state.pool, include).await?))
}

pub async fn preview(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<ImportPreview>, ApiError> {
    let file = read_file(body)?;
    Ok(Json(transfer::preview(user_id, &state.pool, &file).await?))
}

pub async fn import(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiQuery(query): ApiQuery<ImportQuery>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<ImportResult>, ApiError> {
    let file = read_file(body)?;
    let result = transfer::import(user_id, &state.pool, file, query.on_clash)
        .await
        .map_err(map_import_error)?
        .ok_or(ApiError::Conflict(
            "some items already exist: set on_clash to skip or override",
        ))?;

    // Bring derived task statuses and staleness in line, but without the
    // automations: an import must not pause, finish or poke anything.
    let settings = settings::get(user_id, &state.pool).await?;
    if settings.planner_auto_status {
        planner::sync_auto_statuses(user_id, &state.pool).await?;
    }
    let without_pausing = Settings {
        stale_auto_pause: false,
        ..settings
    };
    staleness::sweep(user_id, &state.pool, &without_pausing).await?;
    Ok(Json(result))
}

/// The database's own constraints are the last check on a file's contents.
fn map_import_error(error: sqlx::Error) -> ApiError {
    let invalid_data = error
        .as_database_error()
        .and_then(|error| error.code())
        .is_some_and(|code| code.starts_with("22") || code.starts_with("23"));
    if invalid_data {
        ApiError::InvalidInput("the file holds data Loom can't store")
    } else {
        error.into()
    }
}

fn read_file(body: Result<Bytes, BytesRejection>) -> Result<ExportFile, ApiError> {
    let body = body.map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError::TooLarge("the file is larger than 20 MB")
        } else {
            ApiError::BadRequest(rejection.to_string())
        }
    })?;
    let header = serde_json::from_slice::<ExportHeader>(&body)
        .ok()
        .filter(|header| header.format == EXPORT_FORMAT)
        .ok_or(ApiError::InvalidInput("this is not a Loom export file"))?;
    if header.version > EXPORT_VERSION {
        return Err(ApiError::InvalidInput(
            "the file was made by a newer Loom: update this one first",
        ));
    }
    let file = serde_json::from_slice(&body)
        .map_err(|error| ApiError::BadRequest(format!("the file is damaged: {error}")))?;
    validate(&file)?;
    Ok(file)
}

/// Far above any real list, far below where `MAX(position) + 1` overflows.
const MAX_POSITION: i32 = 1_000_000;

fn check_order(position: i32) -> Result<(), ApiError> {
    if !(0..=MAX_POSITION).contains(&position) {
        return Err(ApiError::InvalidInput("position is out of range"));
    }
    Ok(())
}

/// Allows for the exporting host's clock running ahead.
const FUTURE_GRACE: Duration = Duration::days(1);

/// Staleness counts forward from these dates.
fn check_past(date: DateTime<Utc>) -> Result<(), ApiError> {
    if date > Utc::now() + FUTURE_GRACE {
        return Err(ApiError::InvalidInput(
            "creation and poke dates must not be in the future",
        ));
    }
    Ok(())
}

const DANGLING: ApiError =
    ApiError::InvalidInput("the file is damaged: it refers to an item it doesn't contain");

fn check_title(title: &str) -> Result<(), ApiError> {
    if title.trim().is_empty() {
        return Err(ApiError::InvalidInput("title must not be empty"));
    }
    Ok(())
}

fn unique_ids(ids: impl Iterator<Item = Uuid>) -> Result<HashSet<Uuid>, ApiError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ApiError::InvalidInput(
                "the file is damaged: it holds the same item twice",
            ));
        }
    }
    Ok(seen)
}

/// Everything the database doesn't enforce by itself. The file may come from
/// anywhere, and the repo relies on these checks.
fn validate(file: &ExportFile) -> Result<(), ApiError> {
    unique_ids(file.nodes.iter().map(|node| node.id))?;
    let kinds: HashMap<Uuid, NodeKind> =
        file.nodes.iter().map(|node| (node.id, node.kind)).collect();
    let kind_of = |node_id: &Uuid| kinds.get(node_id).copied().ok_or(DANGLING);

    for node in &file.nodes {
        check_title(&node.title)?;
        check_past(node.created_at)?;
        node.color.as_deref().map_or(Ok(()), validate_color)?;
        let has_progress = node.progress_current.is_some()
            || node.progress_total.is_some()
            || node.progress_unit.is_some();
        if has_progress && node.kind != NodeKind::Study {
            return Err(ONLY_STUDY_PROGRESS);
        }
        if node
            .progress_unit
            .as_ref()
            .is_some_and(|unit| unit.chars().count() > MAX_PROGRESS_UNIT_LEN)
        {
            return Err(ApiError::InvalidInput(
                "progress_unit must be at most 40 characters",
            ));
        }
    }

    for edge in &file.edges {
        kind_of(&edge.from_node_id)?;
        if kind_of(&edge.to_node_id)? != NodeKind::Path && edge.kind == EdgeKind::PartOf {
            return Err(ApiError::InvalidInput("only paths can contain nodes"));
        }
    }
    for kind in [EdgeKind::Requires, EdgeKind::PartOf, EdgeKind::Precedes] {
        let links: Vec<(Uuid, Uuid)> = file
            .edges
            .iter()
            .filter(|edge| edge.kind == kind)
            .map(|edge| (edge.from_node_id, edge.to_node_id))
            .collect();
        if has_cycle(&links) {
            return Err(ApiError::InvalidInput(
                "the file's connections form a cycle",
            ));
        }
    }

    for item in &file.checklist {
        check_title(&item.title)?;
        check_order(item.position)?;
        if kind_of(&item.node_id)? != NodeKind::Project {
            return Err(ApiError::InvalidInput("only projects have a checklist"));
        }
    }

    if let Some(topics) = &file.topics {
        let ids = unique_ids(topics.items.iter().map(|topic| topic.id))?;
        let mut names = HashSet::new();
        for topic in &topics.items {
            check_title(&topic.name)?;
            topic.color.as_deref().map_or(Ok(()), validate_color)?;
            if !names.insert(topic.name.as_str()) {
                return Err(ApiError::InvalidInput("topic names must be unique"));
            }
        }
        for link in &topics.links {
            kind_of(&link.node_id)?;
            if !ids.contains(&link.topic_id) {
                return Err(DANGLING);
            }
        }
    }

    for poke in file.pokes.iter().flatten() {
        check_past(poke.poked_at)?;
    }
    let poked = file.pokes.iter().flatten().map(|poke| poke.node_id);
    let periods = file.periods.iter().flatten().map(|period| period.node_id);
    for node_id in poked.chain(periods) {
        if kind_of(&node_id)? == NodeKind::Path {
            return Err(ApiError::InvalidInput(
                "a path's pokes and active periods come from the nodes inside it",
            ));
        }
    }

    if let Some(layout) = &file.layout {
        validate_layout(layout, &kinds)?;
    }
    if let Some(planner) = &file.planner {
        validate_planner(planner, &kinds)?;
    }
    Ok(())
}

fn validate_layout(layout: &ExportLayout, kinds: &HashMap<Uuid, NodeKind>) -> Result<(), ApiError> {
    for placement in &layout.nodes {
        if !kinds.contains_key(&placement.node_id) {
            return Err(DANGLING);
        }
        placement.sort_order.map_or(Ok(()), check_order)?;
    }
    let note_ids = unique_ids(layout.notes.iter().map(|note| note.id))?;
    for note in &layout.notes {
        check_position(&[Some(note.canvas_x), Some(note.canvas_y)])?;
        check_size(Some(note.canvas_width), Some(note.canvas_height))?;
        if let Some(path_id) = &note.path_id
            && *kinds.get(path_id).ok_or(DANGLING)? != NodeKind::Path
        {
            return Err(ApiError::InvalidInput("notes can only sit inside a path"));
        }
    }
    for arrow in &layout.arrows {
        let nodes = arrow.from_node_id.iter().chain(&arrow.to_node_id);
        let notes = arrow.from_note_id.iter().chain(&arrow.to_note_id);
        if nodes.into_iter().any(|id| !kinds.contains_key(id))
            || notes.into_iter().any(|id| !note_ids.contains(id))
        {
            return Err(DANGLING);
        }
    }
    Ok(())
}

fn validate_planner(
    planner: &ExportPlanner,
    kinds: &HashMap<Uuid, NodeKind>,
) -> Result<(), ApiError> {
    let units = 0..=MAX_UNIT;
    if !units.contains(&planner.now_unit) {
        return Err(ApiError::InvalidInput(
            "now_unit must be between 0 and 10000",
        ));
    }
    let section_ids = unique_ids(planner.sections.iter().map(|section| section.id))?;
    for section in &planner.sections {
        clean_title(&section.title)?;
        check_order(section.position)?;
    }
    let row_ids = unique_ids(planner.rows.iter().map(|row| row.id))?;
    for row in &planner.rows {
        clean_title(&row.title)?;
        check_order(row.position)?;
        if row.section_id.is_some_and(|id| !section_ids.contains(&id)) {
            return Err(DANGLING);
        }
    }

    for task in &planner.tasks {
        clean_title(&task.title)?;
        task.color.as_deref().map_or(Ok(()), validate_color)?;
        if task.description.chars().count() > MAX_DESCRIPTION_CHARS {
            return Err(ApiError::InvalidInput("description is too long"));
        }
        if !(1..=MAX_DURATION).contains(&task.duration) {
            return Err(ApiError::InvalidInput(
                "duration must be between 1 and 1000 units",
            ));
        }
        let kind = kinds.get(&task.node_id).ok_or(DANGLING)?;
        if !matches!(kind, NodeKind::Project | NodeKind::Study) {
            return Err(ApiError::InvalidInput(
                "only projects and studies have tasks",
            ));
        }
        match (task.row_id, task.start_unit) {
            (None, None) => {}
            (Some(row_id), Some(start)) => {
                if !row_ids.contains(&row_id) {
                    return Err(DANGLING);
                }
                if !units.contains(&start) {
                    return Err(ApiError::InvalidInput(
                        "start_unit must be between 0 and 10000",
                    ));
                }
            }
            _ => {
                return Err(ApiError::InvalidInput(
                    "row_id and start_unit must be set together",
                ));
            }
        }
    }
    Ok(())
}

/// Peels off nodes nothing points at until none are left; what remains sits
/// on (or behind) a cycle. Iterative, so a long chain can't exhaust the stack.
fn has_cycle(links: &[(Uuid, Uuid)]) -> bool {
    let mut targets: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    let mut incoming: HashMap<Uuid, usize> = HashMap::new();
    for &(from, to) in links {
        targets.entry(from).or_default().push(to);
        incoming.entry(from).or_default();
        *incoming.entry(to).or_default() += 1;
    }
    let mut free: Vec<Uuid> = incoming
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut peeled = 0;
    while let Some(node_id) = free.pop() {
        peeled += 1;
        for target in targets.get(&node_id).into_iter().flatten() {
            let count = incoming.get_mut(target).expect("every target is counted");
            *count -= 1;
            if *count == 0 {
                free.push(*target);
            }
        }
    }
    peeled < incoming.len()
}
