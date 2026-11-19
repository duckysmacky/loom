use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use super::error::ApiError;
use super::extract::{ApiJson, ApiPath};
use super::validate_color;
use crate::middleware::auth_user::AuthUser;
use crate::models::node::{NodeKind, NodeStatus, UpdateNodeRequest};
use crate::models::planner::{
    CreatePlannerRowRequest, CreatePlannerSectionRequest, CreateTaskRequest, PlannerResponse,
    PlannerRowResponse, PlannerSectionResponse, SetNowRequest, TaskResponse, TaskStatus,
    UpdatePlannerRowRequest, UpdatePlannerSectionRequest, UpdateTaskRequest,
};
use crate::models::settings::Settings;
use crate::repo::planner::{self, TaskFields};
use crate::repo::{nodes, pokes, settings, staleness};
use crate::state::AppState;

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESCRIPTION_CHARS: usize = 10_000;
const MAX_DURATION: i32 = 1_000;
pub(crate) const MAX_UNIT: i32 = 10_000;

const AUTO_STATUS_LOCKED: &str =
    "a placed task's status follows the Now line while auto status is on";

/// What a planner write did to tasks, fed to the node automations.
#[derive(Default)]
pub(crate) struct PlannerChanges {
    /// Nodes to re-evaluate: a task changed status, moved away or was deleted.
    nodes: Vec<Uuid>,
    /// Nodes that just had a task completed.
    completed: Vec<Uuid>,
}

impl PlannerChanges {
    fn status_changed(&mut self, node_id: Uuid, status: TaskStatus) {
        self.nodes.push(node_id);
        if status == TaskStatus::Completed {
            self.completed.push(node_id);
        }
    }
}

/// Runs after every planner write: lines placed tasks up with the Now line
/// (auto status), then lets task state drive the affected nodes' status and
/// pokes, per the account's planner settings.
pub(crate) async fn after_planner_change(
    state: &AppState,
    user_id: Uuid,
    mut changes: PlannerChanges,
) -> Result<(), ApiError> {
    let settings = settings::get(user_id, &state.pool).await?;
    if settings.planner_auto_status {
        for (node_id, status) in planner::sync_auto_statuses(user_id, &state.pool).await? {
            changes.status_changed(node_id, status);
        }
    }
    if changes.nodes.is_empty() {
        return Ok(());
    }
    changes.completed.sort();
    changes.completed.dedup();
    if settings.planner_poke_on_complete {
        for node_id in &changes.completed {
            pokes::create_poke(user_id, &state.pool, *node_id, None).await?;
        }
    }
    changes.nodes.sort();
    changes.nodes.dedup();
    for summary in planner::node_task_summaries(user_id, &state.pool, &changes.nodes).await? {
        let Some(status) = automated_status(&summary, &settings) else {
            continue;
        };
        if summary.status != Some(status) {
            let request = UpdateNodeRequest {
                status: Some(status),
                ..Default::default()
            };
            nodes::update_node(user_id, &state.pool, summary.node_id, &request, &settings).await?;
        }
    }
    staleness::sweep(user_id, &state.pool, &settings).await?;
    Ok(())
}

/// The status a node's tasks call for, if the matching automation is on.
fn automated_status(summary: &planner::NodeTaskSummary, settings: &Settings) -> Option<NodeStatus> {
    if summary.in_progress > 0 {
        settings
            .planner_activate_nodes
            .then_some(NodeStatus::Active)
    } else if summary.total > 0 && summary.completed == summary.total {
        settings.planner_complete_nodes.then_some(NodeStatus::Done)
    } else if summary.total > 0 && summary.status == Some(NodeStatus::Active) {
        // Nothing in progress, something still ahead.
        settings.planner_pause_nodes.then_some(NodeStatus::Paused)
    } else {
        None
    }
}

/// Re-reads a task after the automations (auto status may have changed it).
async fn reread(state: &AppState, user_id: Uuid, task_id: Uuid) -> Result<TaskResponse, ApiError> {
    planner::get_task(user_id, &state.pool, task_id)
        .await?
        .ok_or(ApiError::NotFound)
}

fn clean_title(title: &str) -> Result<&str, ApiError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(ApiError::InvalidInput("title must not be empty"));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::InvalidInput("title is too long"));
    }
    Ok(title)
}

/// A task needs an owned project or study as its node.
async fn check_task_node(state: &AppState, user_id: Uuid, node_id: Uuid) -> Result<(), ApiError> {
    let node = nodes::get_node(user_id, &state.pool, node_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if !matches!(node.kind, NodeKind::Project | NodeKind::Study) {
        return Err(ApiError::InvalidInput(
            "only projects and studies have tasks",
        ));
    }
    Ok(())
}

/// Shared checks for a task's final field values (create or merged update).
async fn validate_task(
    state: &AppState,
    user_id: Uuid,
    fields: &TaskFields<'_>,
    task_id: Option<Uuid>,
) -> Result<(), ApiError> {
    if fields.description.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(ApiError::InvalidInput("description is too long"));
    }
    if let Some(color) = fields.color {
        validate_color(color)?;
    }
    if !(1..=MAX_DURATION).contains(&fields.duration) {
        return Err(ApiError::InvalidInput(
            "duration must be between 1 and 1000 units",
        ));
    }
    match (fields.row_id, fields.start_unit) {
        (None, None) => {}
        (Some(row_id), Some(start)) => {
            if !(0..=MAX_UNIT).contains(&start) {
                return Err(ApiError::InvalidInput(
                    "start_unit must be between 0 and 10000",
                ));
            }
            if !planner::row_owned(user_id, &state.pool, row_id).await? {
                return Err(ApiError::NotFound);
            }
            if planner::row_has_overlap(&state.pool, row_id, start, fields.duration, task_id)
                .await?
            {
                return Err(ApiError::InvalidInput(
                    "task overlaps another task in this row",
                ));
            }
        }
        _ => {
            return Err(ApiError::InvalidInput(
                "row_id and start_unit must be set together",
            ));
        }
    }
    Ok(())
}

pub async fn get(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
) -> Result<Json<PlannerResponse>, ApiError> {
    Ok(Json(planner::get_planner(user_id, &state.pool).await?))
}

pub async fn list_for_node(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(node_id): ApiPath<Uuid>,
) -> Result<Json<Vec<TaskResponse>>, ApiError> {
    let tasks = planner::list_tasks_for_node(user_id, &state.pool, node_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(tasks))
}

pub async fn create_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(node_id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<CreateTaskRequest>,
) -> Result<(StatusCode, Json<TaskResponse>), ApiError> {
    check_task_node(&state, user_id, node_id).await?;
    let fields = TaskFields {
        node_id,
        title: clean_title(&request.title)?,
        description: request.description.as_deref().unwrap_or("").trim(),
        color: request.color.as_deref(),
        status: request.status.unwrap_or(TaskStatus::NotStarted),
        duration: request.duration.unwrap_or(1),
        row_id: request.row_id,
        start_unit: request.start_unit,
    };
    let settings = settings::get(user_id, &state.pool).await?;
    if settings.planner_auto_status && fields.row_id.is_some() && request.status.is_some() {
        return Err(ApiError::InvalidInput(AUTO_STATUS_LOCKED));
    }
    validate_task(&state, user_id, &fields, None).await?;
    let task = planner::create_task(user_id, &state.pool, &fields)
        .await?
        .ok_or(ApiError::NotFound)?;
    let mut changes = PlannerChanges::default();
    if task.status != TaskStatus::NotStarted {
        changes.status_changed(task.node_id, task.status);
    }
    after_planner_change(&state, user_id, changes).await?;
    Ok((
        StatusCode::CREATED,
        Json(reread(&state, user_id, task.id).await?),
    ))
}

pub async fn update_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(task_id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<UpdateTaskRequest>,
) -> Result<Json<TaskResponse>, ApiError> {
    let current = planner::get_task(user_id, &state.pool, task_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if let Some(node_id) = request.node_id
        && node_id != current.node_id
    {
        check_task_node(&state, user_id, node_id).await?;
    }
    let fields = TaskFields {
        node_id: request.node_id.unwrap_or(current.node_id),
        title: match &request.title {
            Some(title) => clean_title(title)?,
            None => &current.title,
        },
        description: request
            .description
            .as_deref()
            .map_or(current.description.as_str(), str::trim),
        color: match &request.color {
            Some(color) => color.as_deref(),
            None => current.color.as_deref(),
        },
        status: request.status.unwrap_or(current.status),
        duration: request.duration.unwrap_or(current.duration),
        row_id: request.row_id.unwrap_or(current.row_id),
        start_unit: request.start_unit.unwrap_or(current.start_unit),
    };
    let settings = settings::get(user_id, &state.pool).await?;
    if settings.planner_auto_status
        && fields.row_id.is_some()
        && request
            .status
            .is_some_and(|status| status != current.status)
    {
        return Err(ApiError::InvalidInput(AUTO_STATUS_LOCKED));
    }
    validate_task(&state, user_id, &fields, Some(task_id)).await?;
    let task = planner::update_task(user_id, &state.pool, task_id, &fields)
        .await?
        .ok_or(ApiError::NotFound)?;
    let mut changes = PlannerChanges::default();
    if task.status != current.status {
        changes.status_changed(task.node_id, task.status);
    }
    if task.node_id != current.node_id {
        changes.nodes.extend([current.node_id, task.node_id]);
    }
    after_planner_change(&state, user_id, changes).await?;
    Ok(Json(reread(&state, user_id, task_id).await?))
}

pub async fn delete_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(task_id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let task = planner::get_task(user_id, &state.pool, task_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if !planner::delete_task(user_id, &state.pool, task_id).await? {
        return Err(ApiError::NotFound);
    }
    // The tasks left may now all be completed (or none in progress).
    let changes = PlannerChanges {
        nodes: vec![task.node_id],
        completed: Vec::new(),
    };
    after_planner_change(&state, user_id, changes).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_now(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiJson(request): ApiJson<SetNowRequest>,
) -> Result<Json<PlannerResponse>, ApiError> {
    if !(0..=MAX_UNIT).contains(&request.now_unit) {
        return Err(ApiError::InvalidInput(
            "now_unit must be between 0 and 10000",
        ));
    }
    planner::set_now_unit(user_id, &state.pool, request.now_unit).await?;
    after_planner_change(&state, user_id, PlannerChanges::default()).await?;
    Ok(Json(planner::get_planner(user_id, &state.pool).await?))
}

pub async fn create_section(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiJson(request): ApiJson<CreatePlannerSectionRequest>,
) -> Result<(StatusCode, Json<PlannerSectionResponse>), ApiError> {
    let title = clean_title(&request.title)?;
    let section = planner::create_section(user_id, &state.pool, title).await?;
    Ok((StatusCode::CREATED, Json(section)))
}

pub async fn update_section(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(section_id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<UpdatePlannerSectionRequest>,
) -> Result<Json<PlannerSectionResponse>, ApiError> {
    let title = request.title.as_deref().map(clean_title).transpose()?;
    let section =
        planner::update_section(user_id, &state.pool, section_id, title, request.position)
            .await?
            .ok_or(ApiError::NotFound)?;
    Ok(Json(section))
}

pub async fn delete_section(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(section_id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    if planner::delete_section(user_id, &state.pool, section_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

async fn check_section(
    state: &AppState,
    user_id: Uuid,
    section_id: Option<Uuid>,
) -> Result<(), ApiError> {
    if let Some(section_id) = section_id
        && !planner::section_owned(user_id, &state.pool, section_id).await?
    {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

pub async fn create_row(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiJson(request): ApiJson<CreatePlannerRowRequest>,
) -> Result<(StatusCode, Json<PlannerRowResponse>), ApiError> {
    let title = clean_title(&request.title)?;
    check_section(&state, user_id, request.section_id).await?;
    let row = planner::create_row(user_id, &state.pool, title, request.section_id).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn update_row(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(row_id): ApiPath<Uuid>,
    ApiJson(request): ApiJson<UpdatePlannerRowRequest>,
) -> Result<Json<PlannerRowResponse>, ApiError> {
    let title = request.title.as_deref().map(clean_title).transpose()?;
    check_section(&state, user_id, request.section_id.flatten()).await?;
    let row = planner::update_row(
        user_id,
        &state.pool,
        row_id,
        title,
        request.section_id,
        request.position,
    )
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row))
}

pub async fn delete_row(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(row_id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    planner::delete_row(user_id, &state.pool, row_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(StatusCode::NO_CONTENT)
}
