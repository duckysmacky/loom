use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::node::NodeStatus;
use crate::models::planner::{
    PlannerResponse, PlannerRowResponse, PlannerSectionResponse, TaskResponse, TaskStatus,
};

/// Every field of a task row, already validated by the handler.
pub struct TaskFields<'a> {
    pub node_id: Uuid,
    pub title: &'a str,
    pub description: &'a str,
    pub color: Option<&'a str>,
    pub status: TaskStatus,
    pub duration: i32,
    pub row_id: Option<Uuid>,
    pub start_unit: Option<i32>,
}

pub async fn get_planner(user_id: Uuid, pool: &PgPool) -> Result<PlannerResponse, sqlx::Error> {
    let now_unit = get_now_unit(user_id, pool).await?;
    let sections = sqlx::query_as!(
        PlannerSectionResponse,
        r#"
        SELECT id, title, position FROM planner_sections
        WHERE user_id = $1 ORDER BY position, created_at
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await?;
    let rows = sqlx::query_as!(
        PlannerRowResponse,
        r#"
        SELECT id, section_id, title, position FROM planner_rows
        WHERE user_id = $1 ORDER BY position, created_at
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await?;
    let tasks = sqlx::query_as!(
        TaskResponse,
        r#"
        SELECT t.id, t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration
        FROM tasks t
        JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1
        ORDER BY t.start_unit NULLS LAST, t.created_at
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(PlannerResponse {
        now_unit,
        sections,
        rows,
        tasks,
    })
}

/// `None` means `node_id` isn't owned by `user_id`.
pub async fn list_tasks_for_node(
    user_id: Uuid,
    pool: &PgPool,
    node_id: Uuid,
) -> Result<Option<Vec<TaskResponse>>, sqlx::Error> {
    let owned = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM nodes WHERE id = $2 AND user_id = $1) AS "owned!""#,
        user_id,
        node_id,
    )
    .fetch_one(pool)
    .await?;
    if !owned {
        return Ok(None);
    }
    let tasks = sqlx::query_as!(
        TaskResponse,
        r#"
        SELECT t.id, t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration
        FROM tasks t
        JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1 AND t.node_id = $2
        ORDER BY t.start_unit NULLS LAST, t.created_at
        "#,
        user_id,
        node_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(Some(tasks))
}

pub async fn get_task(
    user_id: Uuid,
    pool: &PgPool,
    task_id: Uuid,
) -> Result<Option<TaskResponse>, sqlx::Error> {
    sqlx::query_as!(
        TaskResponse,
        r#"
        SELECT t.id, t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration
        FROM tasks t
        JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1 AND t.id = $2
        "#,
        user_id,
        task_id,
    )
    .fetch_optional(pool)
    .await
}

/// `None` means the node isn't owned by `user_id`.
pub async fn create_task(
    user_id: Uuid,
    pool: &PgPool,
    fields: &TaskFields<'_>,
) -> Result<Option<TaskResponse>, sqlx::Error> {
    sqlx::query_as!(
        TaskResponse,
        r#"
        INSERT INTO tasks (node_id, title, description, color, status, duration, row_id, start_unit)
        SELECT n.id, $3, $4, $5, $6, $7, $8, $9
        FROM nodes n
        WHERE n.id = $2 AND n.user_id = $1
        RETURNING id, node_id, row_id, title, description, color,
            status AS "status: TaskStatus", start_unit, duration
        "#,
        user_id,
        fields.node_id,
        fields.title,
        fields.description,
        fields.color,
        fields.status as TaskStatus,
        fields.duration,
        fields.row_id,
        fields.start_unit,
    )
    .fetch_optional(pool)
    .await
}

/// Overwrites every field. The handler checks the new node is owned; the
/// join here re-checks the task's current owner.
async fn update_task(
    user_id: Uuid,
    executor: impl PgExecutor<'_>,
    task_id: Uuid,
    fields: &TaskFields<'_>,
) -> Result<Option<TaskResponse>, sqlx::Error> {
    sqlx::query_as!(
        TaskResponse,
        r#"
        UPDATE tasks t SET
            node_id = $3, title = $4, description = $5, color = $6, status = $7,
            duration = $8, row_id = $9, start_unit = $10, updated_at = now()
        FROM nodes n
        WHERE t.id = $2 AND n.id = t.node_id AND n.user_id = $1
        RETURNING t.id, t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration
        "#,
        user_id,
        task_id,
        fields.node_id,
        fields.title,
        fields.description,
        fields.color,
        fields.status as TaskStatus,
        fields.duration,
        fields.row_id,
        fields.start_unit,
    )
    .fetch_optional(executor)
    .await
}

pub enum UpdateTasksOutcome {
    Updated(Vec<TaskResponse>),
    /// A task isn't owned by `user_id`.
    NotFound,
    Overlap,
}

/// Overwrites every field of each task, all or nothing. Overlaps are checked
/// once all are written, so tasks can move into each other's old spots.
pub async fn update_tasks(
    user_id: Uuid,
    pool: &PgPool,
    updates: &[(Uuid, TaskFields<'_>)],
) -> Result<UpdateTasksOutcome, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut tasks = Vec::with_capacity(updates.len());
    for (task_id, fields) in updates {
        let Some(task) = update_task(user_id, &mut *tx, *task_id, fields).await? else {
            return Ok(UpdateTasksOutcome::NotFound);
        };
        tasks.push(task);
    }
    for task in &tasks {
        if let (Some(row_id), Some(start)) = (task.row_id, task.start_unit)
            && row_has_overlap(&mut *tx, row_id, start, task.duration, Some(task.id)).await?
        {
            return Ok(UpdateTasksOutcome::Overlap);
        }
    }
    tx.commit().await?;
    Ok(UpdateTasksOutcome::Updated(tasks))
}

/// Deletes the tasks, all or nothing: `false` means one wasn't found.
pub async fn delete_tasks(
    user_id: Uuid,
    pool: &PgPool,
    task_ids: &[Uuid],
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    for task_id in task_ids {
        if !delete_task(user_id, &mut *tx, *task_id).await? {
            return Ok(false);
        }
    }
    tx.commit().await?;
    Ok(true)
}

async fn delete_task(
    user_id: Uuid,
    executor: impl PgExecutor<'_>,
    task_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query!(
        "DELETE FROM tasks t USING nodes n WHERE t.id = $2 AND n.id = t.node_id AND n.user_id = $1",
        user_id,
        task_id,
    )
    .execute(executor)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Drops every task on a node (used when it stops being a project or study).
pub async fn delete_all_for_node(
    user_id: Uuid,
    connection: &mut PgConnection,
    node_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM tasks t USING nodes n WHERE t.node_id = $2 AND n.id = t.node_id AND n.user_id = $1",
        user_id,
        node_id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Whether another task in the row shares a unit with `start .. start + duration`.
/// shortcut: concurrent writers can still slip past it; fine for one user, add a
/// row lock or exclusion constraint if concurrent writers ever matter.
pub async fn row_has_overlap(
    executor: impl PgExecutor<'_>,
    row_id: Uuid,
    start: i32,
    duration: i32,
    ignore_task: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM tasks
            WHERE row_id = $1 AND start_unit < $2::int + $3::int AND start_unit + duration > $2::int
                AND id IS DISTINCT FROM $4::uuid
        ) AS "overlap!"
        "#,
        row_id,
        start,
        duration,
        ignore_task,
    )
    .fetch_one(executor)
    .await
}

pub async fn row_owned(user_id: Uuid, pool: &PgPool, row_id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM planner_rows WHERE id = $2 AND user_id = $1) AS "owned!""#,
        user_id,
        row_id,
    )
    .fetch_one(pool)
    .await
}

pub async fn section_owned(
    user_id: Uuid,
    pool: &PgPool,
    section_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM planner_sections WHERE id = $2 AND user_id = $1) AS "owned!""#,
        user_id,
        section_id,
    )
    .fetch_one(pool)
    .await
}

/// Appends a section after the existing ones.
pub async fn create_section(
    user_id: Uuid,
    pool: &PgPool,
    title: &str,
) -> Result<PlannerSectionResponse, sqlx::Error> {
    sqlx::query_as!(
        PlannerSectionResponse,
        r#"
        INSERT INTO planner_sections (user_id, title, position)
        VALUES ($1, $2,
            COALESCE((SELECT MAX(position) + 1 FROM planner_sections WHERE user_id = $1), 0))
        RETURNING id, title, position
        "#,
        user_id,
        title,
    )
    .fetch_one(pool)
    .await
}

/// Renames and/or moves a section to index `position` among the sections.
pub async fn update_section(
    user_id: Uuid,
    pool: &PgPool,
    section_id: Uuid,
    title: Option<&str>,
    position: Option<i32>,
) -> Result<Option<PlannerSectionResponse>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let updated = sqlx::query_scalar!(
        "UPDATE planner_sections SET title = COALESCE($3, title) WHERE id = $2 AND user_id = $1 RETURNING id",
        user_id,
        section_id,
        title,
    )
    .fetch_optional(&mut *tx)
    .await?;
    if updated.is_none() {
        return Ok(None);
    }
    if let Some(position) = position {
        let mut order = sqlx::query_scalar!(
            "SELECT id FROM planner_sections WHERE user_id = $1 AND id <> $2 ORDER BY position, created_at",
            user_id,
            section_id,
        )
        .fetch_all(&mut *tx)
        .await?;
        order.insert(clamp_index(position, order.len()), section_id);
        sqlx::query!(
            r#"
            UPDATE planner_sections s SET position = o.index - 1
            FROM unnest($2::uuid[]) WITH ORDINALITY AS o(id, index)
            WHERE s.id = o.id AND s.user_id = $1
            "#,
            user_id,
            &order,
        )
        .execute(&mut *tx)
        .await?;
    }
    let section = sqlx::query_as!(
        PlannerSectionResponse,
        "SELECT id, title, position FROM planner_sections WHERE id = $1",
        section_id,
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(section))
}

/// Its rows move to root level (FK `ON DELETE SET NULL`), after the root rows.
pub async fn delete_section(
    user_id: Uuid,
    pool: &PgPool,
    section_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query!(
        r#"
        UPDATE planner_rows r SET position = r.position
            + COALESCE((SELECT MAX(position) + 1 FROM planner_rows
                        WHERE user_id = $1 AND section_id IS NULL), 0)
        WHERE r.user_id = $1 AND r.section_id = $2
        "#,
        user_id,
        section_id,
    )
    .execute(&mut *tx)
    .await?;
    let result = sqlx::query!(
        "DELETE FROM planner_sections WHERE id = $2 AND user_id = $1",
        user_id,
        section_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result.rows_affected() == 1)
}

/// Appends a row at the end of its section (or of the root rows). The handler
/// checks `section_id` is owned.
pub async fn create_row(
    user_id: Uuid,
    pool: &PgPool,
    title: &str,
    section_id: Option<Uuid>,
) -> Result<PlannerRowResponse, sqlx::Error> {
    sqlx::query_as!(
        PlannerRowResponse,
        r#"
        INSERT INTO planner_rows (user_id, section_id, title, position)
        VALUES ($1, $2, $3,
            COALESCE((SELECT MAX(position) + 1 FROM planner_rows
                      WHERE user_id = $1 AND section_id IS NOT DISTINCT FROM $2), 0))
        RETURNING id, section_id, title, position
        "#,
        user_id,
        section_id,
        title,
    )
    .fetch_one(pool)
    .await
}

/// Renames a row and/or moves it into a section (`Some(None)` = root level)
/// at index `position` there (default: last). The handler checks the section.
pub async fn update_row(
    user_id: Uuid,
    pool: &PgPool,
    row_id: Uuid,
    title: Option<&str>,
    section_id: Option<Option<Uuid>>,
    position: Option<i32>,
) -> Result<Option<PlannerRowResponse>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let current = sqlx::query_scalar!(
        "UPDATE planner_rows SET title = COALESCE($3, title) WHERE id = $2 AND user_id = $1 RETURNING section_id",
        user_id,
        row_id,
        title,
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(current_section) = current else {
        return Ok(None);
    };
    let moved = section_id.is_some_and(|section| section != current_section);
    if moved || position.is_some() {
        let section = section_id.unwrap_or(current_section);
        let mut order = sqlx::query_scalar!(
            r#"
            SELECT id FROM planner_rows
            WHERE user_id = $1 AND section_id IS NOT DISTINCT FROM $2 AND id <> $3
            ORDER BY position, created_at
            "#,
            user_id,
            section,
            row_id,
        )
        .fetch_all(&mut *tx)
        .await?;
        let index = position.map_or(order.len(), |position| clamp_index(position, order.len()));
        order.insert(index, row_id);
        sqlx::query!(
            r#"
            UPDATE planner_rows r SET position = o.index - 1, section_id = $3
            FROM unnest($2::uuid[]) WITH ORDINALITY AS o(id, index)
            WHERE r.id = o.id AND r.user_id = $1
            "#,
            user_id,
            &order,
            section,
        )
        .execute(&mut *tx)
        .await?;
    }
    let row = sqlx::query_as!(
        PlannerRowResponse,
        "SELECT id, section_id, title, position FROM planner_rows WHERE id = $1",
        row_id,
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(row))
}

/// Unplaces the row's tasks, then deletes it. Returns the nodes whose tasks
/// were unplaced (`None` = row not found).
pub async fn delete_row(
    user_id: Uuid,
    pool: &PgPool,
    row_id: Uuid,
) -> Result<Option<Vec<Uuid>>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let unplaced = sqlx::query_scalar!(
        r#"
        UPDATE tasks t SET row_id = NULL, start_unit = NULL, updated_at = now()
        FROM planner_rows r
        WHERE t.row_id = r.id AND r.id = $2 AND r.user_id = $1
        RETURNING t.node_id
        "#,
        user_id,
        row_id,
    )
    .fetch_all(&mut *tx)
    .await?;
    let result = sqlx::query!(
        "DELETE FROM planner_rows WHERE id = $2 AND user_id = $1",
        user_id,
        row_id,
    )
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Ok(None);
    }
    tx.commit().await?;
    Ok(Some(unplaced))
}

fn clamp_index(position: i32, len: usize) -> usize {
    usize::try_from(position.max(0)).unwrap_or(0).min(len)
}

pub async fn set_now_unit(user_id: Uuid, pool: &PgPool, now_unit: i32) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE users SET planner_now_unit = $2 WHERE id = $1",
        user_id,
        now_unit,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets every placed task's status from the Now line: behind it completed,
/// under it in progress, ahead of it not started. Returns `(node_id, status)`
/// for each task whose status changed.
pub async fn sync_auto_statuses(
    user_id: Uuid,
    pool: &PgPool,
) -> Result<Vec<(Uuid, TaskStatus)>, sqlx::Error> {
    let changed = sqlx::query!(
        r#"
        WITH computed AS (
            SELECT t.id,
                CASE
                    WHEN t.start_unit + t.duration <= u.planner_now_unit THEN 'completed'
                    WHEN t.start_unit <= u.planner_now_unit THEN 'in_progress'
                    ELSE 'not_started'
                END::task_status AS status
            FROM tasks t
            JOIN nodes n ON n.id = t.node_id
            JOIN users u ON u.id = n.user_id
            WHERE n.user_id = $1 AND t.row_id IS NOT NULL
        )
        UPDATE tasks t SET status = c.status, updated_at = now()
        FROM computed c
        WHERE t.id = c.id AND t.status <> c.status
        RETURNING t.node_id, t.status AS "status: TaskStatus"
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await?;
    Ok(changed
        .into_iter()
        .map(|row| (row.node_id, row.status))
        .collect())
}

/// Task counts of a project/study node, for the planner's node automations.
pub struct NodeTaskSummary {
    pub node_id: Uuid,
    pub status: Option<NodeStatus>,
    pub total: i64,
    pub in_progress: i64,
    pub completed: i64,
}

/// Only owned projects and studies are returned.
pub async fn node_task_summaries(
    user_id: Uuid,
    pool: &PgPool,
    node_ids: &[Uuid],
) -> Result<Vec<NodeTaskSummary>, sqlx::Error> {
    sqlx::query_as!(
        NodeTaskSummary,
        r#"
        SELECT n.id AS node_id, n.status AS "status: NodeStatus",
            COUNT(t.id) AS "total!",
            COUNT(t.id) FILTER (WHERE t.status = 'in_progress') AS "in_progress!",
            COUNT(t.id) FILTER (WHERE t.status = 'completed') AS "completed!"
        FROM nodes n
        LEFT JOIN tasks t ON t.node_id = n.id
        WHERE n.user_id = $1 AND n.id = ANY($2) AND n.kind IN ('project', 'study')
        GROUP BY n.id
        "#,
        user_id,
        node_ids,
    )
    .fetch_all(pool)
    .await
}

/// In-progress tasks of non-archived nodes, placed ones first by start.
pub async fn list_active_tasks(
    user_id: Uuid,
    pool: &PgPool,
) -> Result<Vec<TaskResponse>, sqlx::Error> {
    sqlx::query_as!(
        TaskResponse,
        r#"
        SELECT t.id, t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration
        FROM tasks t
        JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1 AND t.status = 'in_progress' AND NOT n.archived
        ORDER BY t.start_unit NULLS LAST, t.created_at
        "#,
        user_id,
    )
    .fetch_all(pool)
    .await
}

pub async fn get_now_unit(user_id: Uuid, pool: &PgPool) -> Result<i32, sqlx::Error> {
    sqlx::query_scalar!("SELECT planner_now_unit FROM users WHERE id = $1", user_id)
        .fetch_one(pool)
        .await
}
