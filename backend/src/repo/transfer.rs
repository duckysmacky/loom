use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::Utc;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::models::canvas::CanvasSide;
use crate::models::edge::EdgeKind;
use crate::models::node::{NodeFocus, NodeKind, NodeStatus};
use crate::models::planner::TaskStatus;
use crate::models::transfer::{
    EXPORT_FORMAT, EXPORT_VERSION, ExportArrow, ExportChecklistItem, ExportEdge, ExportFile,
    ExportLayout, ExportNode, ExportNodeLayout, ExportNote, ExportPeriod, ExportPlanner,
    ExportPoke, ExportQuery, ExportRow, ExportSection, ExportTask, ExportTopic, ExportTopicLink,
    ExportTopics, ImportClash, ImportPreview, ImportResult, OnClash,
};
use crate::repo::active_periods::PeriodSettings;
use crate::repo::{active_periods, canvas, edges, planner, pokes};

/// One snapshot of the account's data. Rows a node's kind can't hold are
/// left out, so an export always passes the import's own checks.
pub async fn export(
    user_id: Uuid,
    pool: &PgPool,
    include: ExportQuery,
) -> Result<ExportFile, sqlx::Error> {
    let mut tx = pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await?;

    let nodes = sqlx::query_as!(
        ExportNode,
        r#"
        SELECT id AS "id!", kind AS "kind!: NodeKind", status AS "status?: NodeStatus",
            focus AS "focus?: NodeFocus", title AS "title!",
            progress_current, progress_total, progress_unit, color, notes,
            archived AS "archived!", created_at AS "created_at!", updated_at AS "updated_at!"
        FROM node_rows
        WHERE user_id = $1
        ORDER BY created_at, id
        "#,
        user_id,
    )
    .fetch_all(&mut *tx)
    .await?;

    let edges = sqlx::query_as!(
        ExportEdge,
        r#"
        SELECT e.from_node_id, e.to_node_id, e.kind AS "kind: EdgeKind", e.created_at
        FROM edges e JOIN nodes n ON n.id = e.from_node_id
        WHERE n.user_id = $1
        ORDER BY e.created_at, e.id
        "#,
        user_id,
    )
    .fetch_all(&mut *tx)
    .await?;

    let checklist = sqlx::query_as!(
        ExportChecklistItem,
        r#"
        SELECT c.node_id, c.title, c.done, c.position, c.created_at
        FROM checklist_items c JOIN nodes n ON n.id = c.node_id
        WHERE n.user_id = $1 AND n.kind = 'project'
        ORDER BY c.node_id, c.position, c.created_at
        "#,
        user_id,
    )
    .fetch_all(&mut *tx)
    .await?;

    let topics = if include.topics {
        Some(export_topics(user_id, &mut tx).await?)
    } else {
        None
    };

    let pokes = if include.pokes {
        Some(
            sqlx::query_as!(
                ExportPoke,
                r#"
                SELECT p.node_id, p.poked_at
                FROM pokes p JOIN nodes n ON n.id = p.node_id
                WHERE n.user_id = $1 AND n.kind <> 'path'
                ORDER BY p.node_id, p.poked_at
                "#,
                user_id,
            )
            .fetch_all(&mut *tx)
            .await?,
        )
    } else {
        None
    };

    let periods = if include.periods {
        Some(
            sqlx::query_as!(
                ExportPeriod,
                r#"
                SELECT a.node_id, a.started_at, a.ended_at, a.focus AS "focus: NodeFocus"
                FROM active_periods a JOIN nodes n ON n.id = a.node_id
                WHERE n.user_id = $1 AND n.kind <> 'path'
                ORDER BY a.node_id, a.started_at, a.id
                "#,
                user_id,
            )
            .fetch_all(&mut *tx)
            .await?,
        )
    } else {
        None
    };

    let layout = if include.layout {
        Some(export_layout(user_id, &mut tx).await?)
    } else {
        None
    };
    let planner = if include.planner {
        Some(export_planner(user_id, &mut tx).await?)
    } else {
        None
    };

    Ok(ExportFile {
        format: EXPORT_FORMAT.to_string(),
        version: EXPORT_VERSION,
        exported_at: Utc::now(),
        nodes,
        edges,
        checklist,
        topics,
        pokes,
        periods,
        layout,
        planner,
    })
}

async fn export_topics(
    user_id: Uuid,
    connection: &mut PgConnection,
) -> Result<ExportTopics, sqlx::Error> {
    let items = sqlx::query_as!(
        ExportTopic,
        r#"
        SELECT id, name, color, created_at, updated_at
        FROM topics WHERE user_id = $1
        ORDER BY name
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let links = sqlx::query_as!(
        ExportTopicLink,
        r#"
        SELECT l.node_id, l.topic_id
        FROM node_topics l JOIN nodes n ON n.id = l.node_id
        WHERE n.user_id = $1
        ORDER BY l.node_id, l.topic_id
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok(ExportTopics { items, links })
}

async fn export_layout(
    user_id: Uuid,
    connection: &mut PgConnection,
) -> Result<ExportLayout, sqlx::Error> {
    let nodes = sqlx::query_as!(
        ExportNodeLayout,
        r#"
        SELECT id AS node_id, canvas_x, canvas_y, canvas_width, canvas_height, sort_order
        FROM nodes
        WHERE user_id = $1 AND num_nonnulls(canvas_x, canvas_width, sort_order) > 0
        ORDER BY created_at, id
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let notes = sqlx::query_as!(
        ExportNote,
        r#"
        SELECT id, body, canvas_x, canvas_y, canvas_width, canvas_height, path_id,
            created_at, updated_at
        FROM canvas_notes WHERE user_id = $1
        ORDER BY created_at, id
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let arrows = sqlx::query_as!(
        ExportArrow,
        r#"
        SELECT from_node_id, from_note_id, to_node_id, to_note_id,
            from_side AS "from_side: CanvasSide", to_side AS "to_side: CanvasSide", created_at
        FROM canvas_arrows WHERE user_id = $1
        ORDER BY created_at, id
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok(ExportLayout {
        nodes,
        notes,
        arrows,
    })
}

async fn export_planner(
    user_id: Uuid,
    connection: &mut PgConnection,
) -> Result<ExportPlanner, sqlx::Error> {
    let now_unit = sqlx::query_scalar!("SELECT planner_now_unit FROM users WHERE id = $1", user_id)
        .fetch_one(&mut *connection)
        .await?;
    let sections = sqlx::query_as!(
        ExportSection,
        r#"
        SELECT id, title, position, created_at
        FROM planner_sections WHERE user_id = $1
        ORDER BY position, created_at
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let rows = sqlx::query_as!(
        ExportRow,
        r#"
        SELECT id, section_id, title, position, created_at
        FROM planner_rows WHERE user_id = $1
        ORDER BY position, created_at
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let tasks = sqlx::query_as!(
        ExportTask,
        r#"
        SELECT t.node_id, t.row_id, t.title, t.description, t.color,
            t.status AS "status: TaskStatus", t.start_unit, t.duration, t.created_at, t.updated_at
        FROM tasks t JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1 AND n.kind IN ('project', 'study')
        ORDER BY t.node_id, t.created_at, t.id
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    Ok(ExportPlanner {
        now_unit,
        sections,
        rows,
        tasks,
    })
}

/// Where a file's item goes in the account.
#[derive(Debug, Clone, Copy)]
struct Target {
    id: Uuid,
    /// The account already has it: a clash.
    exists: bool,
}

type Targets = HashMap<Uuid, Target>;

/// Pairs a file's items with the account's, each of which is used once.
#[derive(Default)]
struct Matcher {
    found: HashMap<Uuid, Uuid>,
    claimed: HashSet<Uuid>,
}

impl Matcher {
    fn claim(&mut self, file_id: Uuid, existing_id: Uuid) {
        if !self.found.contains_key(&file_id) && self.claimed.insert(existing_id) {
            self.found.insert(file_id, existing_id);
        }
    }

    /// Same id, or the id an earlier import gave the item here.
    fn claim_ids(&mut self, user_id: Uuid, file_ids: &[Uuid], owned: &HashMap<Uuid, bool>) {
        let is_mine = |id: &Uuid| owned.get(id) == Some(&true);
        for &file_id in file_ids.iter().filter(|id| is_mine(id)) {
            self.claim(file_id, file_id);
        }
        for &file_id in file_ids {
            let derived = derived_id(user_id, file_id);
            if is_mine(&derived) {
                self.claim(file_id, derived);
            }
        }
    }

    /// Unmatched items keep the file's id where it's free.
    fn finish(mut self, user_id: Uuid, file_ids: &[Uuid], owned: &HashMap<Uuid, bool>) -> Targets {
        file_ids
            .iter()
            .map(|&file_id| {
                let target = match self.found.get(&file_id) {
                    Some(&id) => Target { id, exists: true },
                    None => {
                        let id = [file_id, derived_id(user_id, file_id)]
                            .into_iter()
                            .find(|id| !owned.contains_key(id) && !self.claimed.contains(id))
                            .unwrap_or_else(Uuid::now_v7);
                        self.claimed.insert(id);
                        Target { id, exists: false }
                    }
                };
                (file_id, target)
            })
            .collect()
    }
}

/// A stable stand-in for a file id another account on this host already
/// uses, so importing the same file again still finds the item.
fn derived_id(user_id: Uuid, file_id: Uuid) -> Uuid {
    let digest = Sha256::new()
        .chain_update(user_id.as_bytes())
        .chain_update(file_id.as_bytes())
        .finalize();
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

/// The ids to look up for a file's items: their own and the derived ones.
fn candidate_ids(user_id: Uuid, file_ids: &[Uuid]) -> Vec<Uuid> {
    file_ids
        .iter()
        .flat_map(|&id| [id, derived_id(user_id, id)])
        .collect()
}

struct Plan {
    nodes: Targets,
    topics: Targets,
    notes: Targets,
    sections: Targets,
    rows: Targets,
    /// Kind and status of every node in the account before the import.
    existing: HashMap<Uuid, (NodeKind, Option<NodeStatus>)>,
}

impl Plan {
    fn has_clashes(&self) -> bool {
        [
            &self.nodes,
            &self.topics,
            &self.notes,
            &self.sections,
            &self.rows,
        ]
        .into_iter()
        .any(|targets| count_existing(targets) > 0)
    }
}

fn count_existing(targets: &Targets) -> usize {
    targets.values().filter(|target| target.exists).count()
}

/// Ids are unique across accounts, so each lookup also has to see whether
/// another account holds one - it reads nothing else of that account.
async fn build_plan(
    user_id: Uuid,
    connection: &mut PgConnection,
    file: &ExportFile,
) -> Result<Plan, sqlx::Error> {
    let node_ids: Vec<Uuid> = file.nodes.iter().map(|node| node.id).collect();
    let owned = sqlx::query!(
        r#"SELECT id, user_id = $1 AS "mine!" FROM nodes WHERE id = ANY($2)"#,
        user_id,
        &candidate_ids(user_id, &node_ids),
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.id, row.mine))
    .collect();
    let existing = sqlx::query!(
        r#"
        SELECT id, kind AS "kind: NodeKind", status AS "status?: NodeStatus", title
        FROM nodes WHERE user_id = $1
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?;
    let mut matcher = Matcher::default();
    matcher.claim_ids(user_id, &node_ids, &owned);
    // Titles aren't unique: only a title that's unambiguous on both sides
    // counts, so nothing is ever replaced on a guess.
    let file_titles = unique_titles(file.nodes.iter().map(|n| (n.id, n.kind, n.title.as_str())));
    let existing_titles = unique_titles(existing.iter().map(|n| (n.id, n.kind, n.title.as_str())));
    for (key, file_id) in file_titles {
        if let (Some(file_id), Some(Some(existing_id))) = (file_id, existing_titles.get(&key)) {
            matcher.claim(file_id, *existing_id);
        }
    }
    let nodes = matcher.finish(user_id, &node_ids, &owned);

    let file_topics = file.topics.as_ref().map_or(&[][..], |topics| &topics.items);
    let topic_ids: Vec<Uuid> = file_topics.iter().map(|topic| topic.id).collect();
    let owned = sqlx::query!(
        r#"SELECT id, user_id = $1 AS "mine!" FROM topics WHERE id = ANY($2)"#,
        user_id,
        &candidate_ids(user_id, &topic_ids),
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.id, row.mine))
    .collect();
    let topic_names: HashMap<String, Uuid> =
        sqlx::query!("SELECT id, name FROM topics WHERE user_id = $1", user_id)
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| (row.name, row.id))
            .collect();
    // Names are unique per account, so they win over ids.
    let mut matcher = Matcher::default();
    for topic in file_topics {
        if let Some(&existing_id) = topic_names.get(&topic.name) {
            matcher.claim(topic.id, existing_id);
        }
    }
    matcher.claim_ids(user_id, &topic_ids, &owned);
    let topics = matcher.finish(user_id, &topic_ids, &owned);

    let file_notes = file.layout.as_ref().map_or(&[][..], |layout| &layout.notes);
    let note_ids: Vec<Uuid> = file_notes.iter().map(|note| note.id).collect();
    let owned = sqlx::query!(
        r#"SELECT id, user_id = $1 AS "mine!" FROM canvas_notes WHERE id = ANY($2)"#,
        user_id,
        &candidate_ids(user_id, &note_ids),
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.id, row.mine))
    .collect();
    let notes = match_by_id(user_id, &note_ids, &owned);

    let (file_sections, file_rows) = file.planner.as_ref().map_or((&[][..], &[][..]), |planner| {
        (&planner.sections, &planner.rows)
    });
    let section_ids: Vec<Uuid> = file_sections.iter().map(|section| section.id).collect();
    let owned = sqlx::query!(
        r#"SELECT id, user_id = $1 AS "mine!" FROM planner_sections WHERE id = ANY($2)"#,
        user_id,
        &candidate_ids(user_id, &section_ids),
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.id, row.mine))
    .collect();
    let sections = match_by_id(user_id, &section_ids, &owned);

    let row_ids: Vec<Uuid> = file_rows.iter().map(|row| row.id).collect();
    let owned = sqlx::query!(
        r#"SELECT id, user_id = $1 AS "mine!" FROM planner_rows WHERE id = ANY($2)"#,
        user_id,
        &candidate_ids(user_id, &row_ids),
    )
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|row| (row.id, row.mine))
    .collect();
    let rows = match_by_id(user_id, &row_ids, &owned);

    Ok(Plan {
        nodes,
        topics,
        notes,
        sections,
        rows,
        existing: existing
            .into_iter()
            .map(|n| (n.id, (n.kind, n.status)))
            .collect(),
    })
}

fn match_by_id(user_id: Uuid, file_ids: &[Uuid], owned: &HashMap<Uuid, bool>) -> Targets {
    let mut matcher = Matcher::default();
    matcher.claim_ids(user_id, file_ids, owned);
    matcher.finish(user_id, file_ids, owned)
}

/// Node id by kind and title; `None` where several nodes share the title.
fn unique_titles<'a>(
    nodes: impl Iterator<Item = (Uuid, NodeKind, &'a str)>,
) -> HashMap<(&'static str, String), Option<Uuid>> {
    let mut titles = HashMap::new();
    for (id, kind, title) in nodes {
        let kind = match kind {
            NodeKind::Idea => "idea",
            NodeKind::Project => "project",
            NodeKind::Study => "study",
            NodeKind::Path => "path",
        };
        titles
            .entry((kind, title.trim().to_lowercase()))
            .and_modify(|id| *id = None)
            .or_insert(Some(id));
    }
    titles
}

pub async fn preview(
    user_id: Uuid,
    pool: &PgPool,
    file: &ExportFile,
) -> Result<ImportPreview, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let plan = build_plan(user_id, &mut connection, file).await?;
    let topics = file.topics.as_ref().map_or(&[][..], |topics| &topics.items);
    Ok(ImportPreview {
        exported_at: file.exported_at,
        nodes: file.nodes.len(),
        topics: topics.len(),
        pokes: file.pokes.as_ref().map_or(0, Vec::len),
        periods: file.periods.as_ref().map_or(0, Vec::len),
        notes: file.layout.as_ref().map_or(0, |layout| layout.notes.len()),
        tasks: file
            .planner
            .as_ref()
            .map_or(0, |planner| planner.tasks.len()),
        clashing_nodes: file
            .nodes
            .iter()
            .filter(|node| plan.nodes[&node.id].exists)
            .map(|node| ImportClash {
                kind: node.kind,
                title: node.title.clone(),
            })
            .collect(),
        clashing_topics: topics
            .iter()
            .filter(|topic| plan.topics[&topic.id].exists)
            .map(|topic| topic.name.clone())
            .collect(),
        other_clashes: count_existing(&plan.notes)
            + count_existing(&plan.sections)
            + count_existing(&plan.rows),
    })
}

fn to_json<T: Serialize>(rows: &[T]) -> Value {
    serde_json::to_value(rows).expect("export rows serialize")
}

/// An upsert skips a row whose id another account took in the meantime; its
/// children must then not be written either.
fn expect_written(result: sqlx::postgres::PgQueryResult, rows: usize) -> Result<(), sqlx::Error> {
    if result.rows_affected() == rows as u64 {
        Ok(())
    } else {
        Err(sqlx::Error::RowNotFound)
    }
}

/// Writes an already-validated file in one transaction. `None` means the
/// account has some of its items and `on_clash` doesn't say what to do with
/// them; nothing is written then.
///
/// Everything hanging off a node, its outgoing edges included, follows the
/// node: written with a new or overridden one, left alone with a kept one.
/// As kept nodes never point at new ones, a file without cycles can't close
/// one with the account's edges.
pub async fn import(
    user_id: Uuid,
    pool: &PgPool,
    mut file: ExportFile,
    on_clash: Option<OnClash>,
) -> Result<Option<ImportResult>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // The lock `repo::edges::create_edge` takes for its cycle check.
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtext($1)::bigint)",
        user_id.to_string()
    )
    .execute(&mut *tx)
    .await?;

    let plan = build_plan(user_id, &mut tx, &file).await?;
    if on_clash.is_none() && plan.has_clashes() {
        return Ok(None);
    }
    let overrides = on_clash == Some(OnClash::Override);
    let is_written = |target: &Target| !target.exists || overrides;

    let nodes_existing = count_existing(&plan.nodes);
    let mut result = ImportResult {
        nodes_added: plan.nodes.len() - nodes_existing,
        nodes_replaced: if overrides { nodes_existing } else { 0 },
        nodes_kept: if overrides { 0 } else { nodes_existing },
        tasks_unplaced: 0,
    };

    // From here on `file` holds only what gets written, under its final ids.
    let written_node = |file_id: &mut Uuid| {
        let target = plan.nodes[file_id];
        *file_id = target.id;
        is_written(&target)
    };
    file.nodes.retain_mut(|node| written_node(&mut node.id));
    file.checklist
        .retain_mut(|item| written_node(&mut item.node_id));
    let mut kinds: HashMap<Uuid, NodeKind> = plan
        .existing
        .iter()
        .map(|(&id, &(kind, _))| (id, kind))
        .collect();
    kinds.extend(file.nodes.iter().map(|node| (node.id, node.kind)));

    let mut parents: HashMap<Uuid, Uuid> = HashMap::new();
    let mut orphaned: HashSet<Uuid> = HashSet::new();
    file.edges.retain_mut(|edge| {
        let written = written_node(&mut edge.from_node_id);
        edge.to_node_id = plan.nodes[&edge.to_node_id].id;
        if written && edge.kind == EdgeKind::PartOf {
            // A kept node may have stopped being a path since the export.
            if kinds[&edge.to_node_id] != NodeKind::Path {
                orphaned.insert(edge.from_node_id);
                return false;
            }
            parents.insert(edge.from_node_id, edge.to_node_id);
        }
        written
    });

    let replaced: Vec<Uuid> = file
        .nodes
        .iter()
        .map(|node| node.id)
        .filter(|id| plan.existing.contains_key(id))
        .collect();
    let old_parents: HashMap<Uuid, Uuid> = sqlx::query!(
        r#"
        SELECT e.from_node_id, e.to_node_id
        FROM edges e JOIN nodes n ON n.id = e.from_node_id
        WHERE n.user_id = $1 AND e.kind = 'part_of' AND n.id = ANY($2)
        "#,
        user_id,
        &replaced,
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|row| (row.from_node_id, row.to_node_id))
    .collect();
    let had_placed_tasks = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM tasks t JOIN nodes n ON n.id = t.node_id
            WHERE n.user_id = $1 AND t.row_id IS NOT NULL
        ) AS "exists!"
        "#,
        user_id,
    )
    .fetch_one(&mut *tx)
    .await?;

    let written = sqlx::query!(
        r#"
        INSERT INTO nodes (id, user_id, kind, status, focus, title, progress_current,
            progress_total, progress_unit, color, notes, archived, created_at, updated_at)
        SELECT r.id, $1, r.kind, r.status, r.focus, r.title, r.progress_current,
            r.progress_total, r.progress_unit, r.color, r.notes, r.archived, r.created_at,
            r.updated_at
        FROM jsonb_to_recordset($2) AS r(id uuid, kind node_kind, status node_status,
            focus node_focus, title text, progress_current integer, progress_total integer,
            progress_unit text, color text, notes text, archived boolean,
            created_at timestamptz, updated_at timestamptz)
        ON CONFLICT (id) DO UPDATE SET
            kind = EXCLUDED.kind, status = EXCLUDED.status, focus = EXCLUDED.focus,
            title = EXCLUDED.title, progress_current = EXCLUDED.progress_current,
            progress_total = EXCLUDED.progress_total, progress_unit = EXCLUDED.progress_unit,
            color = EXCLUDED.color, notes = EXCLUDED.notes, archived = EXCLUDED.archived,
            created_at = EXCLUDED.created_at, updated_at = EXCLUDED.updated_at
        WHERE nodes.user_id = $1
        "#,
        user_id,
        to_json(&file.nodes),
    )
    .execute(&mut *tx)
    .await?;
    expect_written(written, file.nodes.len())?;

    // The kind-change rules of `repo::nodes::update_node`.
    for node in &file.nodes {
        let Some(&(old_kind, old_status)) = plan.existing.get(&node.id) else {
            continue;
        };
        // Without periods in the file, the node's own follow its new status.
        if file.periods.is_none() && node.kind != NodeKind::Path {
            active_periods::sync_status_transition(
                user_id,
                &mut tx,
                node.id,
                old_status.filter(|_| old_kind != NodeKind::Path),
                node.status,
                node.focus.unwrap_or(NodeFocus::Secondary),
                PeriodSettings::default(),
            )
            .await?;
        }
        if old_kind == node.kind {
            continue;
        }
        if old_kind == NodeKind::Path {
            edges::release_children(user_id, &mut tx, node.id).await?;
            canvas::release_notes(user_id, &mut tx, node.id).await?;
        }
        if node.kind == NodeKind::Path {
            pokes::delete_all_for_node(user_id, &mut tx, node.id).await?;
            active_periods::set_started(user_id, &mut tx, node.id, None).await?;
        }
        if !matches!(node.kind, NodeKind::Project | NodeKind::Study) {
            planner::delete_all_for_node(user_id, &mut tx, node.id).await?;
        }
    }

    sqlx::query!(
        "DELETE FROM edges e USING nodes n
         WHERE n.id = e.from_node_id AND n.user_id = $1 AND n.id = ANY($2)",
        user_id,
        &replaced,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        r#"
        INSERT INTO edges (from_node_id, to_node_id, kind, created_at)
        SELECT r.from_node_id, r.to_node_id, r.kind, r.created_at
        FROM jsonb_to_recordset($2) AS r(from_node_id uuid, to_node_id uuid, kind edge_kind,
            created_at timestamptz)
        JOIN nodes source ON source.id = r.from_node_id AND source.user_id = $1
        JOIN nodes target ON target.id = r.to_node_id AND target.user_id = $1
        "#,
        user_id,
        to_json(&file.edges),
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        "DELETE FROM checklist_items c USING nodes n
         WHERE n.id = c.node_id AND n.user_id = $1 AND n.id = ANY($2)",
        user_id,
        &replaced,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        r#"
        INSERT INTO checklist_items (node_id, title, done, position, created_at)
        SELECT n.id, r.title, r.done, r.position, r.created_at
        FROM jsonb_to_recordset($2) AS r(node_id uuid, title text, done boolean,
            position integer, created_at timestamptz)
        JOIN nodes n ON n.id = r.node_id AND n.user_id = $1
        "#,
        user_id,
        to_json(&file.checklist),
    )
    .execute(&mut *tx)
    .await?;

    if let Some(mut topics) = file.topics {
        topics.items.retain_mut(|topic| {
            let target = plan.topics[&topic.id];
            topic.id = target.id;
            is_written(&target)
        });
        topics.links.retain_mut(|link| {
            link.topic_id = plan.topics[&link.topic_id].id;
            written_node(&mut link.node_id)
        });
        import_topics(user_id, &mut tx, &topics, &replaced).await?;
    }

    if let Some(mut pokes) = file.pokes {
        pokes.retain_mut(|poke| written_node(&mut poke.node_id));
        sqlx::query!(
            "DELETE FROM pokes p USING nodes n
             WHERE n.id = p.node_id AND n.user_id = $1 AND n.id = ANY($2)",
            user_id,
            &replaced,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            INSERT INTO pokes (node_id, poked_at)
            SELECT n.id, r.poked_at
            FROM jsonb_to_recordset($2) AS r(node_id uuid, poked_at timestamptz)
            JOIN nodes n ON n.id = r.node_id AND n.user_id = $1
            "#,
            user_id,
            to_json(&pokes),
        )
        .execute(&mut *tx)
        .await?;
    }

    if let Some(mut periods) = file.periods {
        periods.retain_mut(|period| written_node(&mut period.node_id));
        sqlx::query!(
            "DELETE FROM active_periods a USING nodes n
             WHERE n.id = a.node_id AND n.user_id = $1 AND n.id = ANY($2)",
            user_id,
            &replaced,
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            r#"
            INSERT INTO active_periods (node_id, started_at, ended_at, focus)
            SELECT n.id, r.started_at, r.ended_at, r.focus
            FROM jsonb_to_recordset($2) AS r(node_id uuid, started_at timestamptz,
                ended_at timestamptz, focus node_focus)
            JOIN nodes n ON n.id = r.node_id AND n.user_id = $1
            "#,
            user_id,
            to_json(&periods),
        )
        .execute(&mut *tx)
        .await?;
    }

    if let Some(mut layout) = file.layout {
        let mut placements: HashMap<Uuid, ExportNodeLayout> = layout
            .nodes
            .drain(..)
            .map(|placement| (plan.nodes[&placement.node_id].id, placement))
            .collect();
        layout.nodes = file
            .nodes
            .iter()
            .map(|node| {
                let mut placement = placements.remove(&node.id).unwrap_or(ExportNodeLayout {
                    node_id: node.id,
                    canvas_x: None,
                    canvas_y: None,
                    canvas_width: None,
                    canvas_height: None,
                    sort_order: None,
                });
                placement.node_id = node.id;
                if orphaned.contains(&node.id) {
                    placement.canvas_x = None;
                    placement.canvas_y = None;
                }
                placement
            })
            .collect();

        layout.arrows.retain_mut(|arrow| {
            let mut any_written = false;
            for (end, targets) in [
                (&mut arrow.from_node_id, &plan.nodes),
                (&mut arrow.to_node_id, &plan.nodes),
                (&mut arrow.from_note_id, &plan.notes),
                (&mut arrow.to_note_id, &plan.notes),
            ] {
                if let Some(id) = end {
                    let target = targets[id];
                    *id = target.id;
                    any_written |= is_written(&target);
                }
            }
            any_written
        });
        layout.notes.retain_mut(|note| {
            let target = plan.notes[&note.id];
            note.id = target.id;
            note.path_id = note
                .path_id
                .map(|path_id| plan.nodes[&path_id].id)
                .filter(|path_id| kinds[path_id] == NodeKind::Path);
            is_written(&target)
        });
        import_layout(user_id, &mut tx, &layout).await?;
    } else {
        // A saved position is relative to the node's path.
        let moved: Vec<Uuid> = replaced
            .iter()
            .filter(|id| old_parents.get(id) != parents.get(id))
            .copied()
            .collect();
        sqlx::query!(
            "UPDATE nodes SET canvas_x = NULL, canvas_y = NULL
             WHERE user_id = $1 AND id = ANY($2)",
            user_id,
            &moved,
        )
        .execute(&mut *tx)
        .await?;
    }

    if let Some(mut planner) = file.planner {
        let unrelated = count_existing(&plan.sections) + count_existing(&plan.rows) == 0;
        planner.sections.retain_mut(|section| {
            let target = plan.sections[&section.id];
            section.id = target.id;
            is_written(&target)
        });
        planner.rows.retain_mut(|row| {
            let target = plan.rows[&row.id];
            row.id = target.id;
            row.section_id = row.section_id.map(|id| plan.sections[&id].id);
            is_written(&target)
        });
        planner.tasks.retain_mut(|task| {
            task.row_id = task.row_id.map(|id| plan.rows[&id].id);
            written_node(&mut task.node_id)
        });
        result.tasks_unplaced =
            import_planner(user_id, &mut tx, &mut planner, &replaced, unrelated).await?;
        if overrides || !had_placed_tasks {
            sqlx::query!(
                "UPDATE users SET planner_now_unit = $2 WHERE id = $1",
                user_id,
                planner.now_unit,
            )
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(Some(result))
}

async fn import_topics(
    user_id: Uuid,
    connection: &mut PgConnection,
    topics: &ExportTopics,
    replaced: &[Uuid],
) -> Result<(), sqlx::Error> {
    let written = sqlx::query!(
        r#"
        INSERT INTO topics (id, user_id, name, color, created_at, updated_at)
        SELECT r.id, $1, r.name, r.color, r.created_at, r.updated_at
        FROM jsonb_to_recordset($2) AS r(id uuid, name text, color text,
            created_at timestamptz, updated_at timestamptz)
        ON CONFLICT (id) DO UPDATE SET
            name = EXCLUDED.name, color = EXCLUDED.color,
            created_at = EXCLUDED.created_at, updated_at = EXCLUDED.updated_at
        WHERE topics.user_id = $1
        "#,
        user_id,
        to_json(&topics.items),
    )
    .execute(&mut *connection)
    .await?;
    expect_written(written, topics.items.len())?;

    sqlx::query!(
        "DELETE FROM node_topics l USING nodes n
         WHERE n.id = l.node_id AND n.user_id = $1 AND n.id = ANY($2)",
        user_id,
        replaced,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        r#"
        INSERT INTO node_topics (node_id, topic_id)
        SELECT n.id, t.id
        FROM jsonb_to_recordset($2) AS r(node_id uuid, topic_id uuid)
        JOIN nodes n ON n.id = r.node_id AND n.user_id = $1
        JOIN topics t ON t.id = r.topic_id AND t.user_id = $1
        "#,
        user_id,
        to_json(&topics.links),
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

async fn import_layout(
    user_id: Uuid,
    connection: &mut PgConnection,
    layout: &ExportLayout,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE nodes n SET
            canvas_x = r.canvas_x, canvas_y = r.canvas_y,
            canvas_width = r.canvas_width, canvas_height = r.canvas_height,
            sort_order = r.sort_order
        FROM jsonb_to_recordset($2) AS r(node_id uuid, canvas_x double precision,
            canvas_y double precision, canvas_width double precision,
            canvas_height double precision, sort_order integer)
        WHERE n.id = r.node_id AND n.user_id = $1
        "#,
        user_id,
        to_json(&layout.nodes),
    )
    .execute(&mut *connection)
    .await?;

    let written = sqlx::query!(
        r#"
        INSERT INTO canvas_notes (id, user_id, body, canvas_x, canvas_y, canvas_width,
            canvas_height, path_id, created_at, updated_at)
        SELECT r.id, $1, r.body, r.canvas_x, r.canvas_y, r.canvas_width, r.canvas_height,
            r.path_id, r.created_at, r.updated_at
        FROM jsonb_to_recordset($2) AS r(id uuid, body text, canvas_x double precision,
            canvas_y double precision, canvas_width double precision,
            canvas_height double precision, path_id uuid, created_at timestamptz,
            updated_at timestamptz)
        ON CONFLICT (id) DO UPDATE SET
            body = EXCLUDED.body, canvas_x = EXCLUDED.canvas_x, canvas_y = EXCLUDED.canvas_y,
            canvas_width = EXCLUDED.canvas_width, canvas_height = EXCLUDED.canvas_height,
            path_id = EXCLUDED.path_id, created_at = EXCLUDED.created_at,
            updated_at = EXCLUDED.updated_at
        WHERE canvas_notes.user_id = $1
        "#,
        user_id,
        to_json(&layout.notes),
    )
    .execute(&mut *connection)
    .await?;
    expect_written(written, layout.notes.len())?;

    sqlx::query!(
        r#"
        INSERT INTO canvas_arrows (user_id, from_node_id, from_note_id, to_node_id, to_note_id,
            from_side, to_side, created_at)
        SELECT $1, r.from_node_id, r.from_note_id, r.to_node_id, r.to_note_id,
            r.from_side, r.to_side, r.created_at
        FROM jsonb_to_recordset($2) AS r(from_node_id uuid, from_note_id uuid, to_node_id uuid,
            to_note_id uuid, from_side canvas_side, to_side canvas_side, created_at timestamptz)
        WHERE NOT EXISTS (
            SELECT 1 FROM canvas_arrows a
            WHERE a.user_id = $1
              AND a.from_node_id IS NOT DISTINCT FROM r.from_node_id
              AND a.from_note_id IS NOT DISTINCT FROM r.from_note_id
              AND a.to_node_id IS NOT DISTINCT FROM r.to_node_id
              AND a.to_note_id IS NOT DISTINCT FROM r.to_note_id
        )
        "#,
        user_id,
        to_json(&layout.arrows),
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

/// Returns how many tasks lost their place to one already in their row.
async fn import_planner(
    user_id: Uuid,
    connection: &mut PgConnection,
    planner: &mut ExportPlanner,
    replaced: &[Uuid],
    unrelated: bool,
) -> Result<usize, sqlx::Error> {
    // Two unrelated planners don't interleave: the file's goes last.
    if unrelated {
        let last = sqlx::query!(
            r#"
            SELECT
                (SELECT MAX(position) FROM planner_sections WHERE user_id = $1) AS section,
                (SELECT MAX(position) FROM planner_rows WHERE user_id = $1) AS row
            "#,
            user_id,
        )
        .fetch_one(&mut *connection)
        .await?;
        let after = |last: Option<i32>| last.map_or(0, |last| last.saturating_add(1));
        for section in &mut planner.sections {
            section.position = section.position.saturating_add(after(last.section));
        }
        for row in &mut planner.rows {
            row.position = row.position.saturating_add(after(last.row));
        }
    }

    let written = sqlx::query!(
        r#"
        INSERT INTO planner_sections (id, user_id, title, position, created_at)
        SELECT r.id, $1, r.title, r.position, r.created_at
        FROM jsonb_to_recordset($2) AS r(id uuid, title text, position integer,
            created_at timestamptz)
        ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title, position = EXCLUDED.position,
            created_at = EXCLUDED.created_at
        WHERE planner_sections.user_id = $1
        "#,
        user_id,
        to_json(&planner.sections),
    )
    .execute(&mut *connection)
    .await?;
    expect_written(written, planner.sections.len())?;
    let written = sqlx::query!(
        r#"
        INSERT INTO planner_rows (id, user_id, section_id, title, position, created_at)
        SELECT r.id, $1, r.section_id, r.title, r.position, r.created_at
        FROM jsonb_to_recordset($2) AS r(id uuid, section_id uuid, title text, position integer,
            created_at timestamptz)
        ON CONFLICT (id) DO UPDATE SET section_id = EXCLUDED.section_id, title = EXCLUDED.title,
            position = EXCLUDED.position, created_at = EXCLUDED.created_at
        WHERE planner_rows.user_id = $1
        "#,
        user_id,
        to_json(&planner.rows),
    )
    .execute(&mut *connection)
    .await?;
    expect_written(written, planner.rows.len())?;

    sqlx::query!(
        "DELETE FROM tasks t USING nodes n
         WHERE n.id = t.node_id AND n.user_id = $1 AND n.id = ANY($2)",
        user_id,
        replaced,
    )
    .execute(&mut *connection)
    .await?;
    let mut taken: HashMap<Uuid, BTreeMap<i32, i32>> = HashMap::new();
    for task in sqlx::query!(
        r#"
        SELECT t.row_id AS "row_id!", t.start_unit AS "start!", t.duration
        FROM tasks t JOIN nodes n ON n.id = t.node_id
        WHERE n.user_id = $1 AND t.row_id IS NOT NULL
        "#,
        user_id,
    )
    .fetch_all(&mut *connection)
    .await?
    {
        taken
            .entry(task.row_id)
            .or_default()
            .insert(task.start, task.start + task.duration);
    }
    let mut unplaced = 0;
    for task in &mut planner.tasks {
        let (Some(row_id), Some(start)) = (task.row_id, task.start_unit) else {
            continue;
        };
        let row = taken.entry(row_id).or_default();
        let end = start + task.duration;
        // Tasks in a row never overlap, so the last one starting before
        // `end` is also the last one to finish.
        if row
            .range(..end)
            .next_back()
            .is_some_and(|(_, &other_end)| other_end > start)
        {
            task.row_id = None;
            task.start_unit = None;
            unplaced += 1;
        } else {
            row.insert(start, end);
        }
    }
    sqlx::query!(
        r#"
        INSERT INTO tasks (node_id, row_id, title, description, color, status, start_unit,
            duration, created_at, updated_at)
        SELECT n.id, r.row_id, r.title, r.description, r.color, r.status, r.start_unit,
            r.duration, r.created_at, r.updated_at
        FROM jsonb_to_recordset($2) AS r(node_id uuid, row_id uuid, title text, description text,
            color text, status task_status, start_unit integer, duration integer,
            created_at timestamptz, updated_at timestamptz)
        JOIN nodes n ON n.id = r.node_id AND n.user_id = $1
        "#,
        user_id,
        to_json(&planner.tasks),
    )
    .execute(&mut *connection)
    .await?;
    Ok(unplaced)
}
