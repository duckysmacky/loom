use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::deserialize_some;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS, JsonSchema)]
#[ts(export)]
#[sqlx(type_name = "task_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    NotStarted,
    InProgress,
    Completed,
}

/// A slice of work on a project or study, optionally placed on the planner:
/// `row_id` and `start_unit` are both set (placed) or both null (unplaced).
/// It spans units `start_unit .. start_unit + duration`.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TaskResponse {
    pub id: Uuid,
    pub node_id: Uuid,
    pub row_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub color: Option<String>,
    pub status: TaskStatus,
    pub start_unit: Option<i32>,
    pub duration: i32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct PlannerSectionResponse {
    pub id: Uuid,
    pub title: String,
    pub position: i32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct PlannerRowResponse {
    pub id: Uuid,
    pub section_id: Option<Uuid>,
    pub title: String,
    pub position: i32,
}

/// The whole planner in one response: the Now line, every section and row
/// (by position) and every task, placed or not.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct PlannerResponse {
    pub now_unit: i32,
    pub sections: Vec<PlannerSectionResponse>,
    pub rows: Vec<PlannerRowResponse>,
    pub tasks: Vec<TaskResponse>,
}

#[derive(Debug, Default, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct CreateTaskRequest {
    pub title: String,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub description: Option<String>,
    /// Hex accent like `#a3c9ff`; without one the task shows its node's.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub color: Option<String>,
    /// Length in planner units (default 1).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub duration: Option<i32>,
    /// Row to place the task in; needs `start_unit` too. Omit both to leave it unplaced.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub row_id: Option<Uuid>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub start_unit: Option<i32>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub status: Option<TaskStatus>,
}

/// Partial update. `row_id`/`start_unit`/`color` distinguish omitted from
/// `null`: send both `row_id` and `start_unit` as null to unplace a task.
#[derive(Debug, Default, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct UpdateTaskRequest {
    /// Move the task to another project or study.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub node_id: Option<Uuid>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    #[ts(optional = nullable)]
    pub color: Option<Option<String>>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub status: Option<TaskStatus>,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub duration: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_some")]
    #[ts(optional = nullable)]
    pub row_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    #[ts(optional = nullable)]
    pub start_unit: Option<Option<i32>>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct TaskChange {
    pub id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateTaskRequest,
}

/// Updates several tasks at once: all of them, or none if any is rejected.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct UpdateTasksRequest {
    pub tasks: Vec<TaskChange>,
}

/// Deletes several tasks at once: all of them, or none if any is missing.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct DeleteTasksRequest {
    pub task_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct CreatePlannerSectionRequest {
    pub title: String,
}

#[derive(Debug, Default, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct UpdatePlannerSectionRequest {
    #[serde(default)]
    #[ts(optional = nullable)]
    pub title: Option<String>,
    /// New index among the sections (0 = first).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub position: Option<i32>,
}

#[derive(Debug, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct CreatePlannerRowRequest {
    pub title: String,
    /// Section to add the row to; omit for a root-level row.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub section_id: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct UpdatePlannerRowRequest {
    #[serde(default)]
    #[ts(optional = nullable)]
    pub title: Option<String>,
    /// Move to a section, or `null` for root level.
    #[serde(default, deserialize_with = "deserialize_some")]
    #[ts(optional = nullable)]
    pub section_id: Option<Option<Uuid>>,
    /// New index among the rows (0 = first).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub position: Option<i32>,
}

#[derive(Debug, Deserialize, TS, JsonSchema)]
#[ts(export)]
pub struct SetNowRequest {
    pub now_unit: i32,
}
