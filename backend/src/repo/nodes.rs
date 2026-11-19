use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::node::{
    CreateNodeRequest, NodeFocus, NodeKind, NodeListQuery, NodeResponse, NodeStatus, NodeView,
    Progress, ReorderNodesRequest, UpdateNodeRequest,
};
use crate::models::settings::Settings;
use crate::repo::active_periods::PeriodSettings;
use crate::repo::{active_periods, canvas, checklist, edges, planner, pokes};

/// Query target for every node-returning query, all of which read the
/// `node_rows` view (every derived column in one place) - flat fields only,
/// since `query!`/`query_as!` map one SQL column to one struct field. The
/// nested progress shapes have no single-column representation, so they're
/// carried as flat counts here and folded into `NodeResponse` by
/// `From<NodeRow>`.
pub(crate) struct NodeRow {
    pub(crate) id: Uuid,
    pub(crate) kind: NodeKind,
    pub(crate) status: Option<NodeStatus>,
    pub(crate) focus: Option<NodeFocus>,
    pub(crate) title: String,
    pub(crate) progress_current: Option<i32>,
    pub(crate) progress_total: Option<i32>,
    pub(crate) progress_unit: Option<String>,
    pub(crate) color: Option<String>,
    pub(crate) notes: Option<String>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) started_at: Option<DateTime<Utc>>,
    pub(crate) completed_at: Option<DateTime<Utc>>,
    pub(crate) canvas_x: Option<f64>,
    pub(crate) canvas_y: Option<f64>,
    pub(crate) canvas_width: Option<f64>,
    pub(crate) canvas_height: Option<f64>,
    pub(crate) sort_order: Option<i32>,
    pub(crate) topic_ids: Vec<Uuid>,
    pub(crate) blocked: bool,
    pub(crate) container_total: i64,
    pub(crate) container_done: i64,
    pub(crate) checklist_total: i64,
    pub(crate) checklist_done: i64,
    pub(crate) last_poked_at: Option<DateTime<Utc>>,
    pub(crate) path_progress_done: i64,
    pub(crate) path_progress_total: i64,
    pub(crate) archived: bool,
    pub(crate) stale_since: Option<DateTime<Utc>>,
    pub(crate) task_total: i64,
    pub(crate) task_done: i64,
}

impl From<NodeRow> for NodeResponse {
    fn from(row: NodeRow) -> Self {
        let container_progress = (row.container_total > 0).then_some(Progress {
            done: row.container_done,
            total: row.container_total,
        });
        let checklist_progress = (row.checklist_total > 0).then_some(Progress {
            done: row.checklist_done,
            total: row.checklist_total,
        });
        let path_progress = (row.path_progress_total > 0).then_some(Progress {
            done: row.path_progress_done,
            total: row.path_progress_total,
        });
        let task_progress = (row.task_total > 0).then_some(Progress {
            done: row.task_done,
            total: row.task_total,
        });
        NodeResponse {
            id: row.id,
            kind: row.kind,
            status: row.status,
            focus: row.focus,
            title: row.title,
            progress_current: row.progress_current,
            progress_total: row.progress_total,
            progress_unit: row.progress_unit,
            color: row.color,
            notes: row.notes,
            created_at: row.created_at,
            updated_at: row.updated_at,
            started_at: row.started_at,
            completed_at: row.completed_at,
            canvas_x: row.canvas_x,
            canvas_y: row.canvas_y,
            canvas_width: row.canvas_width,
            canvas_height: row.canvas_height,
            sort_order: row.sort_order,
            topic_ids: row.topic_ids,
            blocked: row.blocked,
            container_progress,
            checklist_progress,
            path_progress,
            last_poked_at: row.last_poked_at,
            archived: row.archived,
            stale_since: row.stale_since,
            task_progress,
        }
    }
}

pub async fn create_node(
    user_id: Uuid,
    pool: &PgPool,
    request: &CreateNodeRequest,
) -> Result<NodeResponse, sqlx::Error> {
    // Ideas carry no status/focus; everything else defaults to queued/secondary.
    let (status, focus) = match request.kind {
        NodeKind::Idea => (None, None),
        _ => (
            Some(request.status.unwrap_or(NodeStatus::Queued)),
            Some(request.focus.unwrap_or(NodeFocus::Secondary)),
        ),
    };

    let mut tx = pool.begin().await?;
    let node_id = sqlx::query_scalar!(
        r#"
        INSERT INTO nodes (
            user_id, kind, status, focus, title, progress_current, progress_total, color, notes,
            progress_unit, archived
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING id
        "#,
        user_id,
        request.kind as NodeKind,
        status as Option<NodeStatus>,
        focus as Option<NodeFocus>,
        request.title,
        request.progress_current,
        request.progress_total,
        request.color,
        request.notes,
        request.progress_unit,
        request.archived.unwrap_or(false),
    )
    .fetch_one(&mut *tx)
    .await?;
    // A node created straight into `active` gets its first period, exactly
    // as if it had been captured as an idea and then activated.
    active_periods::sync_status_transition(
        user_id,
        &mut tx,
        node_id,
        None,
        status,
        focus.unwrap_or(NodeFocus::Secondary),
        PeriodSettings::default(),
    )
    .await?;
    tx.commit().await?;

    get_node(user_id, pool, node_id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn list_nodes(
    user_id: Uuid,
    pool: &PgPool,
    filters: &NodeListQuery,
) -> Result<Vec<NodeResponse>, sqlx::Error> {
    let (view_kind, view_archived) = view_predicates(filters.view);

    let rows = sqlx::query_as!(
        NodeRow,
        r#"
        SELECT
            id AS "id!", kind AS "kind!: NodeKind", status AS "status?: NodeStatus",
            focus AS "focus?: NodeFocus", title AS "title!",
            progress_current, progress_total, progress_unit, color, notes,
            created_at AS "created_at!", updated_at AS "updated_at!", started_at, completed_at,
            canvas_x, canvas_y, canvas_width, canvas_height, sort_order,
            topic_ids AS "topic_ids!: Vec<Uuid>", blocked AS "blocked!",
            container_total AS "container_total!", container_done AS "container_done!",
            checklist_total AS "checklist_total!", checklist_done AS "checklist_done!",
            last_poked_at,
            path_progress_done AS "path_progress_done!",
            path_progress_total AS "path_progress_total!",
            archived AS "archived!", stale_since,
            task_total AS "task_total!", task_done AS "task_done!"
        FROM node_rows
        WHERE user_id = $1
          AND ($2::node_status IS NULL OR status = $2)
          AND ($3::node_focus IS NULL OR focus = $3)
          AND ($4::node_kind IS NULL OR kind = $4)
          AND ($5::node_kind IS NULL OR kind = $5)
          AND ($6::bool IS NULL OR archived = $6)
        ORDER BY created_at DESC
        "#,
        user_id,
        filters.status as Option<NodeStatus>,
        filters.focus as Option<NodeFocus>,
        filters.kind as Option<NodeKind>,
        view_kind as Option<NodeKind>,
        view_archived,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(NodeResponse::from).collect())
}

/// Translates `view` into the effective (kind, archived) constraint it
/// implies. `ideas` = every idea-kind node: captured but not yet promoted
/// (promoting it to a project/study/path takes it out).
/// `archived` = archived flag set. `all`/`None` = no extra constraint.
fn view_predicates(view: Option<NodeView>) -> (Option<NodeKind>, Option<bool>) {
    match view {
        Some(NodeView::Ideas) => (Some(NodeKind::Idea), None),
        Some(NodeView::Archived) => (None, Some(true)),
        Some(NodeView::All) | None => (None, None),
    }
}

pub async fn get_node(
    user_id: Uuid,
    pool: &PgPool,
    node_id: Uuid,
) -> Result<Option<NodeResponse>, sqlx::Error> {
    let row = sqlx::query_as!(
        NodeRow,
        r#"
        SELECT
            id AS "id!", kind AS "kind!: NodeKind", status AS "status?: NodeStatus",
            focus AS "focus?: NodeFocus", title AS "title!",
            progress_current, progress_total, progress_unit, color, notes,
            created_at AS "created_at!", updated_at AS "updated_at!", started_at, completed_at,
            canvas_x, canvas_y, canvas_width, canvas_height, sort_order,
            topic_ids AS "topic_ids!: Vec<Uuid>", blocked AS "blocked!",
            container_total AS "container_total!", container_done AS "container_done!",
            checklist_total AS "checklist_total!", checklist_done AS "checklist_done!",
            last_poked_at,
            path_progress_done AS "path_progress_done!",
            path_progress_total AS "path_progress_total!",
            archived AS "archived!", stale_since,
            task_total AS "task_total!", task_done AS "task_done!"
        FROM node_rows
        WHERE user_id = $1 AND id = $2
        "#,
        user_id,
        node_id,
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(NodeResponse::from))
}

pub async fn update_node(
    user_id: Uuid,
    pool: &PgPool,
    node_id: Uuid,
    request: &UpdateNodeRequest,
    settings: &Settings,
) -> Result<Option<NodeResponse>, sqlx::Error> {
    let progress_current_set = request.progress_current.is_some();
    let progress_current = request.progress_current.flatten();
    let progress_total_set = request.progress_total.is_some();
    let progress_total = request.progress_total.flatten();
    let color_set = request.color.is_some();
    let color = request.color.clone().flatten();
    let notes_set = request.notes.is_some();
    let notes = request.notes.clone().flatten();
    let canvas_x_set = request.canvas_x.is_some();
    let canvas_x = request.canvas_x.flatten();
    let canvas_y_set = request.canvas_y.is_some();
    let canvas_y = request.canvas_y.flatten();
    let canvas_width_set = request.canvas_width.is_some();
    let canvas_width = request.canvas_width.flatten();
    let canvas_height_set = request.canvas_height.is_some();
    let canvas_height = request.canvas_height.flatten();
    let progress_unit_set = request.progress_unit.is_some();
    let progress_unit = request.progress_unit.clone().flatten();

    let mut tx = pool.begin().await?;

    // The pre-update kind and status, locked in the same transaction - the
    // period sync below needs to know which transition just happened.
    let Some(old) = sqlx::query!(
        r#"SELECT kind AS "kind: NodeKind", status AS "status?: NodeStatus" FROM nodes WHERE id = $1 AND user_id = $2 FOR UPDATE"#,
        node_id,
        user_id,
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(None);
    };
    // A path's stored status is unused (its status is derived) and it has no
    // periods: leaving path kind starts its period history fresh.
    let old_status = if old.kind == NodeKind::Path {
        None
    } else {
        old.status
    };

    let row = sqlx::query!(
        r#"
        UPDATE nodes SET
            kind = COALESCE($3, kind),
            -- Ideas have no status/focus: becoming one clears both, and
            -- promoting one defaults to queued/secondary unless given.
            -- A path leaving path kind keeps the status derived from what's
            -- inside it (still attached here; released below).
            status = CASE
                WHEN COALESCE($3, kind) = 'idea' THEN NULL
                WHEN kind = 'path' AND COALESCE($3, kind) <> 'path'
                    THEN COALESCE($4, path_status(id))
                ELSE COALESCE($4, status, 'queued')
            END,
            focus = CASE
                WHEN COALESCE($3, kind) = 'idea' THEN NULL
                ELSE COALESCE($5, focus, 'secondary')
            END,
            title = COALESCE($6, title),
            -- Tracked progress belongs to study nodes only: any other resulting
            -- kind drops it (a kind change clears data the new kind can't have).
            progress_current = CASE
                WHEN COALESCE($3, kind) <> 'study' THEN NULL
                WHEN $7 THEN $8 ELSE progress_current
            END,
            progress_total = CASE
                WHEN COALESCE($3, kind) <> 'study' THEN NULL
                WHEN $9 THEN $10 ELSE progress_total
            END,
            color = CASE WHEN $11 THEN $12 ELSE color END,
            notes = CASE WHEN $13 THEN $14 ELSE notes END,
            canvas_x = CASE WHEN $15 THEN $16 ELSE canvas_x END,
            canvas_y = CASE WHEN $17 THEN $18 ELSE canvas_y END,
            canvas_width = CASE WHEN $19 THEN $20 ELSE canvas_width END,
            canvas_height = CASE WHEN $21 THEN $22 ELSE canvas_height END,
            progress_unit = CASE
                WHEN COALESCE($3, kind) <> 'study' THEN NULL
                WHEN $23 THEN $24 ELSE progress_unit
            END,
            archived = COALESCE($25, archived),
            updated_at = now()
        WHERE user_id = $1 AND id = $2
        RETURNING kind AS "kind: NodeKind", status AS "status?: NodeStatus", focus AS "focus?: NodeFocus"
        "#,
        user_id,
        node_id,
        request.kind as Option<NodeKind>,
        request.status as Option<NodeStatus>,
        request.focus as Option<NodeFocus>,
        request.title,
        progress_current_set,
        progress_current,
        progress_total_set,
        progress_total,
        color_set,
        color,
        notes_set,
        notes,
        canvas_x_set,
        canvas_x,
        canvas_y_set,
        canvas_y,
        canvas_width_set,
        canvas_width,
        canvas_height_set,
        canvas_height,
        progress_unit_set,
        progress_unit,
        request.archived,
    )
    .fetch_one(&mut *tx)
    .await?;

    // Started/completed are the edges of the active periods: a status change
    // moves them first, then an explicit date in the request wins, as the
    // old auto-stamped columns did.
    if row.kind != NodeKind::Path {
        active_periods::sync_status_transition(
            user_id,
            &mut tx,
            node_id,
            old_status,
            row.status,
            row.focus.unwrap_or(NodeFocus::Secondary),
            PeriodSettings {
                track_active_periods: settings.track_active_periods,
                split_on_focus_change: settings.split_period_on_focus_change,
            },
        )
        .await?;
        if settings.split_period_on_focus_change
            && let Some(focus) = row.focus
        {
            active_periods::sync_focus_change(user_id, &mut tx, node_id, focus).await?;
        }
    }
    // Archiving (or restoring) a path does the same to everything inside it,
    // nested paths and ideas included.
    if let (Some(archived), NodeKind::Path) = (request.archived, row.kind) {
        sqlx::query!(
            r#"
            WITH RECURSIVE inside(node_id) AS (
                SELECT from_node_id FROM edges
                WHERE to_node_id = $2 AND kind = 'part_of'
                UNION
                SELECT e.from_node_id FROM edges e JOIN inside i ON e.to_node_id = i.node_id
                WHERE e.kind = 'part_of'
            )
            UPDATE nodes SET archived = $3, updated_at = now()
            WHERE user_id = $1 AND id IN (SELECT node_id FROM inside)
            "#,
            user_id,
            node_id,
            archived,
        )
        .execute(&mut *tx)
        .await?;
    }
    if let Some(started_at) = request.started_at {
        active_periods::set_started(user_id, &mut tx, node_id, started_at).await?;
    }
    if let Some(completed_at) = request.completed_at {
        active_periods::set_completed(user_id, &mut tx, node_id, completed_at).await?;
    }
    // Checklists belong to projects only - same kind-change rule as the
    // progress columns above, in the same transaction.
    if row.kind != NodeKind::Project {
        checklist::delete_all_for_node(user_id, &mut tx, node_id).await?;
    }
    // Tasks belong to projects and studies only.
    if !matches!(row.kind, NodeKind::Project | NodeKind::Study) {
        planner::delete_all_for_node(user_id, &mut tx, node_id).await?;
    }
    // Only paths contain nodes: a node that stops being one lets go of them.
    // A path's pokes and periods come from the nodes inside it, so one that
    // becomes a path drops its own.
    if row.kind != NodeKind::Path {
        edges::release_children(user_id, &mut tx, node_id).await?;
        canvas::release_notes(user_id, &mut tx, node_id).await?;
    } else {
        pokes::delete_all_for_node(user_id, &mut tx, node_id).await?;
        active_periods::set_started(user_id, &mut tx, node_id, None).await?;
    }
    tx.commit().await?;

    get_node(user_id, pool, node_id).await
}

/// Stores every path's derived status as its own - the starting point when
/// the account switches to setting path statuses by hand.
pub async fn store_derived_path_statuses(user_id: Uuid, pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE nodes SET status = path_status(id) WHERE user_id = $1 AND kind = 'path'",
        user_id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Ranks the given nodes 1..N in list order; anything left out keeps its
/// existing `sort_order`. Fails (rolled back) if any id isn't the caller's -
/// same ownership guarantee as every other write here.
pub async fn reorder_nodes(
    user_id: Uuid,
    pool: &PgPool,
    request: &ReorderNodesRequest,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;

    let result = sqlx::query!(
        r#"
        UPDATE nodes SET sort_order = ranked.rank
        FROM unnest($2::uuid[]) WITH ORDINALITY AS ranked(id, rank)
        WHERE nodes.id = ranked.id AND nodes.user_id = $1
        "#,
        user_id,
        &request.node_ids,
    )
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() as usize != request.node_ids.len() {
        tx.rollback().await?;
        return Ok(false);
    }
    tx.commit().await?;
    Ok(true)
}

/// Drops manual ordering for every one of the caller's nodes - "Reset order".
pub async fn clear_order(user_id: Uuid, pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE nodes SET sort_order = NULL WHERE user_id = $1",
        user_id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_node(user_id: Uuid, pool: &PgPool, node_id: Uuid) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // A deleted path lets go of its children first: their positions were
    // relative to its box, so they go back to unplaced instead of landing
    // somewhere odd. A no-op for anything but a path.
    edges::release_children(user_id, &mut tx, node_id).await?;
    canvas::release_notes(user_id, &mut tx, node_id).await?;
    let result = sqlx::query!(
        "DELETE FROM nodes WHERE user_id = $1 AND id = $2",
        user_id,
        node_id,
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(result.rows_affected() == 1)
}
