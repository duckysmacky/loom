use std::collections::HashSet;

use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use super::error::ApiError;
use super::extract::{ApiJson, ApiPath};
use super::validate_color;
use crate::middleware::auth_user::AuthUser;
use crate::models::node::{NodeKind, NodeStatus, UpdateNodeRequest};
use crate::models::planner::{
    CreatePlannerRowRequest, CreatePlannerSectionRequest, CreateTaskRequest, DeleteTasksRequest,
    PlannerResponse, PlannerRowResponse, PlannerSectionResponse, SetNowRequest, TaskChange,
    TaskResponse, TaskStatus, UpdatePlannerRowRequest, UpdatePlannerSectionRequest,
    UpdateTaskRequest, UpdateTasksRequest,
};
use crate::models::settings::Settings;
use crate::repo::planner::{self, TaskFields, UpdateTasksOutcome};
use crate::repo::{nodes, pokes, settings, staleness};
use crate::state::AppState;

const MAX_TITLE_CHARS: usize = 200;
pub(crate) const MAX_DESCRIPTION_CHARS: usize = 10_000;
pub(crate) const MAX_DURATION: i32 = 1_000;
pub(crate) const MAX_UNIT: i32 = 10_000;

const AUTO_STATUS_LOCKED: &str =
    "a placed task's status follows the Now line while auto status is on";

const TASKS_OVERLAP: &str = "task overlaps another task in this row";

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

pub(crate) fn clean_title(title: &str) -> Result<&str, ApiError> {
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
/// Overlaps are left to the caller: they depend on what else is being written.
async fn validate_task(
    state: &AppState,
    user_id: Uuid,
    fields: &TaskFields<'_>,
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
    validate_task(&state, user_id, &fields).await?;
    if let (Some(row_id), Some(start)) = (fields.row_id, fields.start_unit)
        && planner::row_has_overlap(&state.pool, row_id, start, fields.duration, None).await?
    {
        return Err(ApiError::InvalidInput(TASKS_OVERLAP));
    }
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

/// Merges each change into its task and saves them all, or none if any is
/// rejected. The automations run once, on the final state.
async fn apply_task_changes(
    state: &AppState,
    user_id: Uuid,
    requests: &[TaskChange],
) -> Result<Vec<TaskResponse>, ApiError> {
    let mut seen = HashSet::new();
    if !requests.iter().all(|request| seen.insert(request.id)) {
        return Err(ApiError::InvalidInput("a task is listed more than once"));
    }
    let mut current = Vec::with_capacity(requests.len());
    for request in requests {
        current.push(
            planner::get_task(user_id, &state.pool, request.id)
                .await?
                .ok_or(ApiError::NotFound)?,
        );
    }

    let settings = settings::get(user_id, &state.pool).await?;
    let mut updates = Vec::with_capacity(requests.len());
    for (TaskChange { id, changes }, task) in requests.iter().zip(&current) {
        if let Some(node_id) = changes.node_id
            && node_id != task.node_id
        {
            check_task_node(state, user_id, node_id).await?;
        }
        let fields = TaskFields {
            node_id: changes.node_id.unwrap_or(task.node_id),
            title: match &changes.title {
                Some(title) => clean_title(title)?,
                None => &task.title,
            },
            description: changes
                .description
                .as_deref()
                .map_or(task.description.as_str(), str::trim),
            color: match &changes.color {
                Some(color) => color.as_deref(),
                None => task.color.as_deref(),
            },
            status: changes.status.unwrap_or(task.status),
            duration: changes.duration.unwrap_or(task.duration),
            row_id: changes.row_id.unwrap_or(task.row_id),
            start_unit: changes.start_unit.unwrap_or(task.start_unit),
        };
        if settings.planner_auto_status && fields.row_id.is_some() && fields.status != task.status {
            return Err(ApiError::InvalidInput(AUTO_STATUS_LOCKED));
        }
        validate_task(state, user_id, &fields).await?;
        updates.push((*id, fields));
    }

    let updated = match planner::update_tasks(user_id, &state.pool, &updates).await? {
        UpdateTasksOutcome::Updated(tasks) => tasks,
        UpdateTasksOutcome::NotFound => return Err(ApiError::NotFound),
        UpdateTasksOutcome::Overlap => return Err(ApiError::InvalidInput(TASKS_OVERLAP)),
    };
    let mut changes = PlannerChanges::default();
    for (task, before) in updated.iter().zip(&current) {
        if task.status != before.status {
            changes.status_changed(task.node_id, task.status);
        }
        if task.node_id != before.node_id {
            changes.nodes.extend([before.node_id, task.node_id]);
        }
    }
    after_planner_change(state, user_id, changes).await?;

    let mut tasks = Vec::with_capacity(updated.len());
    for task in &updated {
        tasks.push(reread(state, user_id, task.id).await?);
    }
    Ok(tasks)
}

pub async fn update_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(changes): ApiJson<UpdateTaskRequest>,
) -> Result<Json<TaskResponse>, ApiError> {
    let mut tasks = apply_task_changes(&state, user_id, &[TaskChange { id, changes }]).await?;
    tasks.pop().map(Json).ok_or(ApiError::NotFound)
}

pub async fn update_tasks(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiJson(request): ApiJson<UpdateTasksRequest>,
) -> Result<Json<Vec<TaskResponse>>, ApiError> {
    Ok(Json(
        apply_task_changes(&state, user_id, &request.tasks).await?,
    ))
}

async fn remove_tasks(
    state: &AppState,
    user_id: Uuid,
    task_ids: &[Uuid],
) -> Result<StatusCode, ApiError> {
    // The tasks left may now all be completed (or none in progress).
    let mut changes = PlannerChanges::default();
    for task_id in task_ids {
        let task = planner::get_task(user_id, &state.pool, *task_id)
            .await?
            .ok_or(ApiError::NotFound)?;
        changes.nodes.push(task.node_id);
    }
    if !planner::delete_tasks(user_id, &state.pool, task_ids).await? {
        return Err(ApiError::NotFound);
    }
    after_planner_change(state, user_id, changes).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(task_id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    remove_tasks(&state, user_id, &[task_id]).await
}

pub async fn delete_tasks(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiJson(request): ApiJson<DeleteTasksRequest>,
) -> Result<StatusCode, ApiError> {
    remove_tasks(&state, user_id, &request.task_ids).await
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
