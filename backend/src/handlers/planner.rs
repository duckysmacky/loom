use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use super::error::ApiError;
use super::extract::{ApiJson, ApiPath};
use super::validate_color;
use crate::middleware::auth_user::AuthUser;
use crate::models::node::NodeKind;
use crate::models::planner::{
    CreatePlannerRowRequest, CreatePlannerSectionRequest, CreateTaskRequest, PlannerResponse,
    PlannerRowResponse, PlannerSectionResponse, TaskResponse, TaskStatus, UpdatePlannerRowRequest,
    UpdatePlannerSectionRequest, UpdateTaskRequest,
};
use crate::repo::nodes;
use crate::repo::planner::{self, TaskFields};
use crate::state::AppState;

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESCRIPTION_CHARS: usize = 10_000;
const MAX_DURATION: i32 = 1_000;
pub(crate) const MAX_UNIT: i32 = 10_000;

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
    validate_task(&state, user_id, &fields, None).await?;
    let task = planner::create_task(user_id, &state.pool, &fields)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(task)))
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
    validate_task(&state, user_id, &fields, Some(task_id)).await?;
    let task = planner::update_task(user_id, &state.pool, task_id, &fields)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(task))
}

pub async fn delete_task(
    State(state): State<AppState>,
    AuthUser { user_id }: AuthUser,
    ApiPath(task_id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    if planner::delete_task(user_id, &state.pool, task_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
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
