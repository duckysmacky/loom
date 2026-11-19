//! The MCP tools. Each one is a thin wrapper over the REST handler that
//! does the same job - called as a plain async fn - so validation, kind
//! capability checks and error messages stay in exactly one place.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::request::Parts;
use chrono::{DateTime, Utc};
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Icon, Implementation, ServerCapabilities, ServerConfig,
};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::handlers::error::ApiError;
use crate::handlers::extract::{ApiJson, ApiPath, ApiQuery};
use crate::handlers::{board, canvas, checklist, dashboard, edges, nodes, planner, pokes, topics};
use crate::middleware::auth_user::AuthUser;
use crate::models::access_token::TokenScope;
use crate::models::canvas::{
    CreateCanvasArrowRequest, CreateCanvasNoteRequest, UpdateCanvasNoteRequest,
};
use crate::models::checklist::{CreateChecklistItemRequest, UpdateChecklistItemRequest};
use crate::models::deserialize_some;
use crate::models::edge::{CreateEdgeRequest, EdgeKind, EdgeListQuery};
use crate::models::node::{
    AttachTopicRequest, CreateNodeRequest, NodeKind, NodeListQuery, UpdateNodeRequest,
};
use crate::models::planner::{
    CreatePlannerRowRequest, CreatePlannerSectionRequest, CreateTaskRequest, SetNowRequest,
    UpdateTaskRequest,
};
use crate::models::poke::CreatePokeRequest;
use crate::models::topic::{CreateTopicRequest, UpdateTopicRequest};
use crate::state::AppState;

const INSTRUCTIONS: &str = "\
Loom is the user's personal graph of projects, studies and ideas.

Node kinds: `idea` (uncommitted capture - no status, no focus, no progress, no \
checklist; the user's Ideas list, kept off the board until promoted), `project` \
(the only kind with a checklist), `study` (courses/books/topics - the only kind \
with a progress counter: progress_current/progress_total/progress_unit), `path` \
(the only container - other nodes join it with a `part_of` edge; paths can nest).

Status (projects, studies and paths only): idea -> queued -> active -> paused -> \
done. Any node (any kind, any status) can also be archived: `archived` is a \
flag that hides it from the board and dashboard without changing its status. Focus tier (primary/secondary/background) is orthogonal to \
status and orders the dashboard's list of active nodes. Ideas have neither: sending status or focus for \
an idea is an error, and both are omitted from idea results. Changing a node's \
kind (\"promoting\") keeps its id and edges but drops data the new kind can't \
hold (leaving project deletes its checklist, leaving study clears progress, \
leaving path releases its children). Promoting an idea sets status queued and \
focus secondary unless given; turning a node into an idea clears both and ends \
its open active period. A path's status is derived from the nodes inside it \
(nested paths walked through, ideas skipped): anything active -> active, else \
anything paused -> paused, else anything still to do (or nothing inside) -> \
queued, otherwise done (archived flags don't count). If the user set path \
statuses to manual, a path's status is set by hand instead. Otherwise sending a \
status for a path is an error; start/completion dates for a path always are; \
its focus is editable.

Edges always point from the node being described: `requires` (from depends on \
to - `from` is blocked until `to` is done, and an idea is never done; cycles \
rejected), `part_of` (from is a \
child of the path `to`; one path per node; cycles rejected), `precedes` (from \
should be worked on before to - an organizational order that never blocks; \
cycles rejected), `related` (soft link).

Derived, read-only fields: blocked, container_progress (done/total of a path's \
children, ideas skipped), path_progress (every study counter and project \
checklist inside a path summed, e.g. 12/15 + 3/5 = 15/20), checklist_progress, \
last_poked_at, stale_since. A poke is an \"I worked on this\" log entry. A \
node untouched (no poke, else since creation) past the user's threshold (14 days \
by default) is stale: stale_since records when it crossed it. Which kinds and \
statuses can go stale, whether stale active nodes get paused automatically and \
how paths inherit staleness are the user's settings; done, archived and idea-kind \
nodes never go stale. A poke that brings the last touch back within the threshold \
clears it. Pass poked_at to loom_poke_node to backdate a poke for earlier work. Paths can't be poked: a path's \
last_poked_at, started_at and completed_at come from the nodes inside it.

Read before you write: call loom_get_graph or loom_list_nodes to find existing \
nodes and topics instead of creating duplicates. Use loom_create_subgraph to \
build several connected nodes at once (e.g. a learning path). Null fields are \
omitted from results.

Canvas positions (canvas_x/canvas_y, and canvas_width/canvas_height for path \
boxes) start empty: an unplaced node waits in the canvas's Unplaced side panel \
until the user drags it in (unless they turned on auto-place, which orders \
unplaced nodes left to right along `requires`/`precedes` and stacks `related` \
ones). So place what you create: pass x/y to loom_create_subgraph or use \
loom_place_nodes, and lay them out like a diagram: a node goes in the column to the right of what it \
requires or what precedes it, parallel or related nodes are stacked vertically \
in one column (the canvas joins related cards top to bottom), and a node sits \
level with the middle of its prerequisites.

Sticky notes are free text on the canvas, not nodes: annotations for the \
user (loom_create_note). A note can sit inside a path box (`path_id`, position \
then relative to the box). Arrows (loom_create_arrow) are purely visual \
annotations between notes and/or nodes - they mean nothing to the graph, so \
use edges for real relationships.

Planner: tasks are slices of work on a project or study (never ideas or \
paths; a task always belongs to one), scheduled on a gantt-like chart measured \
in abstract integer units (0, 1, 2, ... - not dates; the user may name them, \
e.g. weeks). A task spans `start_unit .. start_unit + duration` in a row; rows \
are titled and either top level or inside a titled section; tasks in one row \
never overlap, while tasks in different rows run in parallel. A task with no \
row/start is unplaced. Task status is not_started, in_progress or completed. The \
Now line (`now_unit`) marks the current unit: with the user's auto status \
setting on, a placed task is completed once the line passes its end, in progress \
while the line is inside it and not started before; its status can't be set by \
hand then. Task state can drive the node (each the user's setting): a task in \
progress makes its node active, all tasks completed marks it done, completing a \
task pokes it, optionally a node with nothing in progress is paused. Read with \
loom_get_planner; schedule work in sequence by placing tasks back to back in a \
row (next start = previous start + duration). A node's `task_progress` counts \
its completed / total tasks.";

/// Keys that only matter to the web app - noise for an agent. (Canvas
/// positions stay: agents can read and set them.)
const LAYOUT_KEYS: [&str; 1] = ["sort_order"];

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NodeIdParams {
    pub node_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PokeNodeParams {
    pub node_id: Uuid,
    /// RFC 3339 time of the work, to log a poke you forgot (default: now).
    /// Must not be in the future.
    pub poked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EdgeIdParams {
    pub edge_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChecklistItemIdParams {
    pub item_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NoteIdParams {
    pub note_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ArrowIdParams {
    pub arrow_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateNoteParams {
    pub note_id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateCanvasNoteRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TopicIdParams {
    pub topic_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct NodeTopicParams {
    pub node_id: Uuid,
    pub topic_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListNodesParams {
    #[serde(flatten)]
    pub filters: NodeListQuery,
    /// Case-insensitive substring to match against node titles.
    #[serde(default)]
    pub search: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateNodeParams {
    #[serde(flatten)]
    pub node: CreateNodeRequest,
    /// Checklist item titles to add, in order. Projects only.
    #[serde(default)]
    pub checklist: Vec<String>,
    /// Existing topic ids to tag the node with (see loom_list_topics).
    #[serde(default)]
    pub topic_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateNodeParams {
    pub node_id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateNodeRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddChecklistItemsParams {
    /// Must be a project.
    pub node_id: Uuid,
    /// Item titles, appended in this order.
    pub titles: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateChecklistItemParams {
    pub item_id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateChecklistItemRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskIdParams {
    pub task_id: Uuid,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateTaskParams {
    /// The project or study the task belongs to.
    pub node_id: Uuid,
    #[serde(flatten)]
    pub task: CreateTaskRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateTaskParams {
    pub task_id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateTaskRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateTopicParams {
    pub topic_id: Uuid,
    #[serde(flatten)]
    pub changes: UpdateTopicRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubgraphNode {
    /// A local name for this node, used by `edges` in the same call.
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(flatten)]
    pub node: CreateNodeParams,
    /// Optional canvas position, same rules as loom_place_nodes. Applied
    /// after the edges, so joining a path doesn't reset it. Omit to leave the
    /// node in the canvas's Unplaced panel.
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// Paths only: box size. Omit to let the box fit its children.
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubgraphEdge {
    /// A `ref` from `nodes`, or the id of an existing node.
    pub from: String,
    /// A `ref` from `nodes`, or the id of an existing node.
    pub to: String,
    pub kind: EdgeKind,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateSubgraphParams {
    /// Nodes to create, in order.
    pub nodes: Vec<SubgraphNode>,
    /// Edges to create once every node exists.
    #[serde(default)]
    pub edges: Vec<SubgraphEdge>,
}

/// Where one node sits on the Board canvas, in pixels (x grows right, y
/// grows down).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct NodePlacement {
    pub node_id: Uuid,
    /// Left edge. Inside a path it's relative to the path box's top-left
    /// (keep >= 24); otherwise absolute. Set `x` and `y` together; `null`
    /// for both sends the node back to the Unplaced panel, omitting both
    /// leaves the position as it is (e.g. to only resize a path).
    #[serde(default, deserialize_with = "deserialize_some")]
    #[schemars(with = "Option<f64>")]
    pub x: Option<Option<f64>>,
    /// Top edge. Inside a path it's relative to the path box (keep >= 56,
    /// below the box header); otherwise absolute.
    #[serde(default, deserialize_with = "deserialize_some")]
    #[schemars(with = "Option<f64>")]
    pub y: Option<Option<f64>>,
    /// Paths only: box width (at least 260). Omit to keep the current size,
    /// `null` (with `height`) to fit the box to its children again.
    #[serde(default, deserialize_with = "deserialize_some")]
    #[schemars(with = "Option<f64>")]
    pub width: Option<Option<f64>>,
    /// Paths only: box height (at least 170). Same rules as `width`.
    #[serde(default, deserialize_with = "deserialize_some")]
    #[schemars(with = "Option<f64>")]
    pub height: Option<Option<f64>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlaceNodesParams {
    pub placements: Vec<NodePlacement>,
}

#[derive(Clone)]
pub struct LoomServer {
    state: AppState,
}

#[tool_router]
impl LoomServer {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }

    fn app(&self) -> State<AppState> {
        State(self.state.clone())
    }

    /// Dashboard summary: counts by status/kind, blocked count, every active
    /// non-path node (primary focus first, unblocked before blocked), stale and
    /// soon-stale nodes, recent ideas and paths.
    #[tool(annotations(title = "Get overview", read_only_hint = true))]
    async fn loom_get_overview(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        respond(
            dashboard::get(self.app(), user)
                .await
                .map(|Json(body)| body),
        )
    }

    /// The whole graph: every node and edge, plus the canvas's sticky notes
    /// and annotation arrows. Best first call before
    /// editing, to find existing nodes, paths and topics.
    #[tool(annotations(title = "Get graph", read_only_hint = true))]
    async fn loom_get_graph(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        let graph = board::canvas(self.app(), user).await;
        let topics = topics::list(self.app(), user).await;
        respond(graph.and_then(|Json(graph)| {
            let Json(topics) = topics?;
            Ok(json!({
                "nodes": graph.nodes,
                "edges": graph.edges,
                "topics": topics,
                "notes": graph.notes,
                "arrows": graph.arrows,
            }))
        }))
    }

    /// Lists nodes, newest first, optionally filtered by kind/status/focus,
    /// a view preset (`ideas` = idea-kind nodes, `archived` = archived flag set) and a title search.
    #[tool(annotations(title = "List nodes", read_only_hint = true))]
    async fn loom_list_nodes(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<ListNodesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        let search = params.search.map(|search| search.to_lowercase());
        respond(
            nodes::list(self.app(), user, ApiQuery(params.filters))
                .await
                .map(|Json(mut found)| {
                    if let Some(search) = &search {
                        found.retain(|node| node.title.to_lowercase().contains(search));
                    }
                    json!({ "nodes": found })
                }),
        )
    }

    /// One node in full: its fields, outgoing and incoming edges, checklist
    /// (projects) and the 10 most recent pokes.
    #[tool(annotations(title = "Get node", read_only_hint = true))]
    async fn loom_get_node(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(NodeIdParams { node_id }): Parameters<NodeIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        respond(self.node_details(user, node_id).await)
    }

    /// Creates one node, optionally with checklist items (projects only) and
    /// topics. No status for ideas or paths (a path's is derived). To create several connected nodes use loom_create_subgraph.
    #[tool(annotations(
        title = "Create node",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_node(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<CreateNodeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(self.create_node(user, params).await)
    }

    /// Updates a node. Send only the fields to change; `null` clears a
    /// nullable field. Changing `kind` promotes it in place (same
    /// id and edges) but drops data the new kind can't hold: leaving
    /// project deletes its checklist, leaving study clears progress,
    /// leaving path releases its children. Promoting an idea gives it
    /// status `queued` / focus `secondary` unless set; changing kind to
    /// `idea` clears both. Set `archived` to hide/restore any node (a path takes everything inside it along). Ideas
    /// reject status/focus; paths reject status
    /// and dates (derived from the nodes inside).
    #[tool(annotations(title = "Update node", read_only_hint = false, destructive_hint = true))]
    async fn loom_update_node(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<UpdateNodeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            nodes::update(
                self.app(),
                user,
                ApiPath(params.node_id),
                ApiJson(params.changes),
            )
            .await
            .map(|Json(node)| node),
        )
    }

    /// Permanently deletes a node with its edges, checklist and pokes.
    #[tool(annotations(title = "Delete node", read_only_hint = false, destructive_hint = true))]
    async fn loom_delete_node(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(NodeIdParams { node_id }): Parameters<NodeIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            nodes::delete(self.app(), user, ApiPath(node_id))
                .await
                .map(|_| json!({ "deleted": node_id })),
        )
    }

    /// Logs a poke ("I worked on this") on a node, resetting its staleness.
    /// Pass `poked_at` to backfill work done earlier. Not for paths: poke the
    /// nodes inside instead.
    #[tool(annotations(title = "Poke node", read_only_hint = false, destructive_hint = false))]
    async fn loom_poke_node(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(PokeNodeParams { node_id, poked_at }): Parameters<PokeNodeParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            pokes::create(
                self.app(),
                user,
                ApiPath(node_id),
                Some(Json(CreatePokeRequest { poked_at })),
            )
            .await
            .map(|(_, Json(poke))| poke),
        )
    }

    /// Connects two nodes. `requires`: `from` depends on `to` (e.g. lesson 2
    /// requires lesson 1). `part_of`: `from` joins the path `to`. `precedes`:
    /// `from` should be done before `to` (a soft order, never blocks).
    /// `related`: a soft link.
    #[tool(annotations(
        title = "Create edge",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_edge(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreateEdgeRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            edges::create(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(edge))| edge),
        )
    }

    /// Deletes an edge by its id (see loom_get_node for a node's edges).
    #[tool(annotations(title = "Delete edge", read_only_hint = false, destructive_hint = true))]
    async fn loom_delete_edge(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(EdgeIdParams { edge_id }): Parameters<EdgeIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            edges::delete(self.app(), user, ApiPath(edge_id))
                .await
                .map(|_| json!({ "deleted": edge_id })),
        )
    }

    /// Adds a sticky note to the Board canvas: free text for the user, not
    /// a node. Coordinates are the note's top-left in pixels; with
    /// `path_id` it sits inside that path box (relative to its top-left,
    /// content starts at (24, 56)) and moves with it. Default size 200x140.
    #[tool(annotations(
        title = "Create note",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreateCanvasNoteRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            canvas::create_note(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(note))| note),
        )
    }

    /// Edits a sticky note's text, position, size or path. Moving it into
    /// or out of a path (`path_id`, `null` for the top level) needs the new
    /// position too - it's relative to the new parent.
    #[tool(annotations(
        title = "Update note",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_update_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<UpdateNoteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            canvas::update_note(
                self.app(),
                user,
                ApiPath(params.note_id),
                ApiJson(params.changes),
            )
            .await
            .map(|Json(note)| note),
        )
    }

    /// Deletes a sticky note and the arrows attached to it.
    #[tool(annotations(title = "Delete note", read_only_hint = false, destructive_hint = true))]
    async fn loom_delete_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(NoteIdParams { note_id }): Parameters<NoteIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            canvas::delete_note(self.app(), user, ApiPath(note_id))
                .await
                .map(|_| json!({ "deleted": note_id })),
        )
    }

    /// Draws an annotation arrow on the canvas between two items: set
    /// exactly one of `from_node_id`/`from_note_id` and one of
    /// `to_node_id`/`to_note_id`, optionally the sides it leaves and enters
    /// (default right -> left). Purely visual - it never blocks or orders
    /// anything; use loom_create_edge for real relationships.
    #[tool(annotations(
        title = "Create arrow",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_arrow(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreateCanvasArrowRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            canvas::create_arrow(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(arrow))| arrow),
        )
    }

    /// Deletes an annotation arrow (see loom_get_graph for their ids).
    #[tool(annotations(
        title = "Delete arrow",
        read_only_hint = false,
        destructive_hint = true
    ))]
    async fn loom_delete_arrow(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(ArrowIdParams { arrow_id }): Parameters<ArrowIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            canvas::delete_arrow(self.app(), user, ApiPath(arrow_id))
                .await
                .map(|_| json!({ "deleted": arrow_id })),
        )
    }

    /// Appends checklist items to a project.
    #[tool(annotations(
        title = "Add checklist items",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_add_checklist_items(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<AddChecklistItemsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            self.add_checklist_items(user, params.node_id, params.titles)
                .await
                .map(|items| json!({ "items": items })),
        )
    }

    /// Renames a checklist item or ticks it done/undone.
    #[tool(annotations(
        title = "Update checklist item",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_update_checklist_item(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<UpdateChecklistItemParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            checklist::update(
                self.app(),
                user,
                ApiPath(params.item_id),
                ApiJson(params.changes),
            )
            .await
            .map(|Json(item)| item),
        )
    }

    /// Deletes a checklist item.
    #[tool(annotations(
        title = "Delete checklist item",
        read_only_hint = false,
        destructive_hint = true
    ))]
    async fn loom_delete_checklist_item(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(ChecklistItemIdParams { item_id }): Parameters<ChecklistItemIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            checklist::delete(self.app(), user, ApiPath(item_id))
                .await
                .map(|_| json!({ "deleted": item_id })),
        )
    }

    /// The whole planner: the Now line (`now_unit`), sections, rows (by
    /// position) and every task, placed or not.
    #[tool(annotations(title = "Get planner", read_only_hint = true))]
    async fn loom_get_planner(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        respond(
            planner::get(self.app(), user)
                .await
                .map(|Json(planner)| planner),
        )
    }

    /// Adds a task to a project or study. Pass `row_id` + `start_unit` to place
    /// it on the planner (it may not overlap another task in that row), or
    /// neither to leave it unplaced.
    #[tool(annotations(
        title = "Create task",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_task(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<CreateTaskParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::create_task(
                self.app(),
                user,
                ApiPath(params.node_id),
                ApiJson(params.task),
            )
            .await
            .map(|(_, Json(task))| task),
        )
    }

    /// Edits, moves (row/start/duration), unplaces (row_id and start_unit both
    /// null) or re-parents a task. A placed task's status follows the Now line
    /// while the user's auto status setting is on.
    #[tool(annotations(
        title = "Update task",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_update_task(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<UpdateTaskParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::update_task(
                self.app(),
                user,
                ApiPath(params.task_id),
                ApiJson(params.changes),
            )
            .await
            .map(|Json(task)| task),
        )
    }

    /// Deletes a task.
    #[tool(annotations(title = "Delete task", read_only_hint = false, destructive_hint = true))]
    async fn loom_delete_task(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(TaskIdParams { task_id }): Parameters<TaskIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::delete_task(self.app(), user, ApiPath(task_id))
                .await
                .map(|_| json!({ "deleted": task_id })),
        )
    }

    /// Adds a titled section (a collapsible group of rows) after the others.
    #[tool(annotations(
        title = "Create planner section",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_planner_section(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreatePlannerSectionRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::create_section(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(section))| section),
        )
    }

    /// Adds a titled row at the end of a section, or of the top-level rows.
    #[tool(annotations(
        title = "Create planner row",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_planner_row(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreatePlannerRowRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::create_row(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(row))| row),
        )
    }

    /// Moves the Now line to a unit. With auto status on, this sets every
    /// placed task's status and, per the user's settings, activates,
    /// completes, pauses or pokes their nodes.
    #[tool(annotations(
        title = "Set planner Now line",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_set_planner_now(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<SetNowRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            planner::set_now(self.app(), user, ApiJson(request))
                .await
                .map(|Json(planner)| planner),
        )
    }

    /// Lists every topic (free-form tags for filtering and grouping).
    #[tool(annotations(title = "List topics", read_only_hint = true))]
    async fn loom_list_topics(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        respond(
            topics::list(self.app(), user)
                .await
                .map(|Json(found)| json!({ "topics": found })),
        )
    }

    /// Creates a topic. Names are unique - reuse an existing topic when one fits.
    #[tool(annotations(
        title = "Create topic",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_topic(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(request): Parameters<CreateTopicRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            topics::create(self.app(), user, ApiJson(request))
                .await
                .map(|(_, Json(topic))| topic),
        )
    }

    /// Renames or recolors a topic.
    #[tool(annotations(
        title = "Update topic",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_update_topic(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<UpdateTopicParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            topics::update(
                self.app(),
                user,
                ApiPath(params.topic_id),
                ApiJson(params.changes),
            )
            .await
            .map(|Json(topic)| topic),
        )
    }

    /// Deletes a topic and untags every node that had it.
    #[tool(annotations(
        title = "Delete topic",
        read_only_hint = false,
        destructive_hint = true
    ))]
    async fn loom_delete_topic(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(TopicIdParams { topic_id }): Parameters<TopicIdParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            topics::delete(self.app(), user, ApiPath(topic_id))
                .await
                .map(|_| json!({ "deleted": topic_id })),
        )
    }

    /// Tags a node with a topic.
    #[tool(annotations(
        title = "Attach topic",
        read_only_hint = false,
        destructive_hint = false,
        idempotent_hint = true
    ))]
    async fn loom_attach_topic(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(NodeTopicParams { node_id, topic_id }): Parameters<NodeTopicParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            nodes::attach_topic(
                self.app(),
                user,
                ApiPath(node_id),
                ApiJson(AttachTopicRequest { topic_id }),
            )
            .await
            .map(|_| json!({ "node_id": node_id, "topic_id": topic_id })),
        )
    }

    /// Removes a topic from a node.
    #[tool(annotations(
        title = "Detach topic",
        read_only_hint = false,
        destructive_hint = false,
        idempotent_hint = true
    ))]
    async fn loom_detach_topic(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(NodeTopicParams { node_id, topic_id }): Parameters<NodeTopicParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        respond(
            nodes::detach_topic(self.app(), user, ApiPath((node_id, topic_id)))
                .await
                .map(|_| json!({ "node_id": node_id, "topic_id": topic_id })),
        )
    }

    /// Sets where nodes sit on the Board canvas. Coordinates are pixels, x
    /// right and y down, for a node's top-left corner; a card is 190x96. A
    /// node inside a path is positioned relative to the path box's top-left,
    /// and the box's content area starts at (24, 56); top-level nodes are
    /// absolute. Joining or leaving a path resets a node's position, so
    /// place nodes after changing `part_of` edges. Placements are applied in
    /// order; if one fails, the ones before it stay applied.
    #[tool(annotations(
        title = "Place nodes",
        read_only_hint = false,
        destructive_hint = false,
        idempotent_hint = true
    ))]
    async fn loom_place_nodes(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<PlaceNodesParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        let total = params.placements.len();
        for (index, placement) in params.placements.into_iter().enumerate() {
            let node_id = placement.node_id;
            let outcome = self
                .place(
                    user,
                    node_id,
                    placement.x,
                    placement.y,
                    placement.width,
                    placement.height,
                )
                .await;
            if let Err(error) = outcome {
                return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                    "placements[{index}] ({node_id}): {}. The {index} placement(s) before it were applied.",
                    error_text(error)
                ))]));
            }
        }
        structured(json!({ "placed": total }))
    }

    /// Creates several nodes and the edges between them in one call - e.g.
    /// a learning path: one `path` node, its `study`/`project` steps each
    /// `part_of` the path, and `requires` edges for the order (step 2
    /// requires step 1; `precedes` when the order is only a suggestion). Nodes get a local `ref`; edges connect refs or
    /// existing node ids. All or nothing: on any error everything created
    /// by this call is deleted again. Nodes may carry an optional canvas
    /// position (`x`/`y`, plus `width`/`height` for paths - see
    /// loom_place_nodes). Returns the ref -> id map.
    #[tool(annotations(
        title = "Create subgraph",
        read_only_hint = false,
        destructive_hint = false
    ))]
    async fn loom_create_subgraph(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(params): Parameters<CreateSubgraphParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let user = auth(&parts)?;
        if let Some(denied) = read_only_denied(&parts) {
            return Ok(denied);
        }
        let mut created_nodes = Vec::new();
        let mut created_edges = Vec::new();
        let outcome = self
            .create_subgraph(user, params, &mut created_nodes, &mut created_edges)
            .await;
        if outcome.is_err() {
            // ponytail: compensating deletes, not one DB transaction - the
            // handlers own their transactions. A crash mid-call can leave
            // partial nodes behind.
            for edge_id in created_edges {
                let _ = edges::delete(self.app(), user, ApiPath(edge_id)).await;
            }
            for node_id in created_nodes {
                let _ = nodes::delete(self.app(), user, ApiPath(node_id)).await;
            }
        }
        Ok(match outcome {
            Ok(value) => structured(value)?,
            Err(message) => CallToolResult::error(vec![ContentBlock::text(format!(
                "{message}. Nothing was created."
            ))]),
        })
    }
}

impl LoomServer {
    async fn node_details(&self, user: AuthUser, node_id: Uuid) -> Result<Value, ApiError> {
        let Json(node) = nodes::get(self.app(), user, ApiPath(node_id)).await?;
        let edge_query = |from, to| EdgeListQuery {
            from_node_id: from,
            to_node_id: to,
            kind: None,
        };
        let Json(outgoing) =
            edges::list(self.app(), user, ApiQuery(edge_query(Some(node_id), None))).await?;
        let Json(incoming) =
            edges::list(self.app(), user, ApiQuery(edge_query(None, Some(node_id)))).await?;
        let items = if node.kind == NodeKind::Project {
            let Json(items) = checklist::list(self.app(), user, ApiPath(node_id)).await?;
            Some(items)
        } else {
            None
        };
        let tasks = if matches!(node.kind, NodeKind::Project | NodeKind::Study) {
            let Json(tasks) = planner::list_for_node(self.app(), user, ApiPath(node_id)).await?;
            Some(tasks)
        } else {
            None
        };
        let Json(mut recent_pokes) = pokes::list(self.app(), user, ApiPath(node_id)).await?;
        recent_pokes.truncate(10);
        Ok(json!({
            "node": node,
            "outgoing_edges": outgoing,
            "incoming_edges": incoming,
            "checklist": items,
            "tasks": tasks,
            "recent_pokes": recent_pokes,
        }))
    }

    /// Creates the node, then its checklist and topics; if either of those
    /// fails the node is deleted again so the call is all-or-nothing.
    async fn create_node(
        &self,
        user: AuthUser,
        params: CreateNodeParams,
    ) -> Result<Value, ApiError> {
        if !params.checklist.is_empty() && params.node.kind != NodeKind::Project {
            return Err(ApiError::InvalidInput("only projects have a checklist"));
        }
        let (_, Json(node)) = nodes::create(self.app(), user, ApiJson(params.node)).await?;
        match self
            .decorate_node(user, node.id, params.checklist, params.topic_ids)
            .await
        {
            Ok(node) => Ok(node),
            Err(error) => {
                let _ = nodes::delete(self.app(), user, ApiPath(node.id)).await;
                Err(error)
            }
        }
    }

    async fn decorate_node(
        &self,
        user: AuthUser,
        node_id: Uuid,
        checklist_titles: Vec<String>,
        topic_ids: Vec<Uuid>,
    ) -> Result<Value, ApiError> {
        let items = self
            .add_checklist_items(user, node_id, checklist_titles)
            .await?;
        for topic_id in topic_ids {
            nodes::attach_topic(
                self.app(),
                user,
                ApiPath(node_id),
                ApiJson(AttachTopicRequest { topic_id }),
            )
            .await?;
        }
        let Json(node) = nodes::get(self.app(), user, ApiPath(node_id)).await?;
        let mut value = to_value(node)?;
        if !items.is_empty() {
            value["checklist"] = to_value(items)?;
        }
        Ok(value)
    }

    async fn add_checklist_items(
        &self,
        user: AuthUser,
        node_id: Uuid,
        titles: Vec<String>,
    ) -> Result<Vec<crate::models::checklist::ChecklistItemResponse>, ApiError> {
        let mut items = Vec::with_capacity(titles.len());
        for title in titles {
            let (_, Json(item)) = checklist::create(
                self.app(),
                user,
                ApiPath(node_id),
                ApiJson(CreateChecklistItemRequest { title }),
            )
            .await?;
            items.push(item);
        }
        Ok(items)
    }

    /// Moves a node on the canvas through the regular update handler. Each
    /// argument is omitted (`None`), cleared (`Some(None)`) or set.
    async fn place(
        &self,
        user: AuthUser,
        node_id: Uuid,
        x: Option<Option<f64>>,
        y: Option<Option<f64>>,
        width: Option<Option<f64>>,
        height: Option<Option<f64>>,
    ) -> Result<(), ApiError> {
        let changes = UpdateNodeRequest {
            canvas_x: x,
            canvas_y: y,
            canvas_width: width,
            canvas_height: height,
            ..Default::default()
        };
        nodes::update(self.app(), user, ApiPath(node_id), ApiJson(changes))
            .await
            .map(|_| ())
    }

    async fn create_subgraph(
        &self,
        user: AuthUser,
        params: CreateSubgraphParams,
        created_nodes: &mut Vec<Uuid>,
        created_edges: &mut Vec<Uuid>,
    ) -> Result<Value, String> {
        let mut ids = HashMap::new();
        let mut placements = Vec::new();
        for (index, spec) in params.nodes.into_iter().enumerate() {
            let at = format!("nodes[{index}] (ref \"{}\")", spec.reference);
            if ids.contains_key(&spec.reference) {
                return Err(format!("{at}: duplicate ref"));
            }
            let position = [spec.x, spec.y, spec.width, spec.height];
            let node = self
                .create_node(user, spec.node)
                .await
                .map_err(|error| format!("{at}: {}", error_text(error)))?;
            let node_id = node["id"]
                .as_str()
                .and_then(|id| id.parse::<Uuid>().ok())
                .ok_or_else(|| format!("{at}: created node has no id"))?;
            created_nodes.push(node_id);
            ids.insert(spec.reference, node_id);
            if position.iter().any(Option::is_some) {
                placements.push((at, node_id, position));
            }
        }

        let resolve = |endpoint: &str| {
            ids.get(endpoint)
                .copied()
                .or_else(|| endpoint.parse::<Uuid>().ok())
        };
        for (index, spec) in params.edges.into_iter().enumerate() {
            let at = format!("edges[{index}] ({} -> {})", spec.from, spec.to);
            let (Some(from_node_id), Some(to_node_id)) = (resolve(&spec.from), resolve(&spec.to))
            else {
                return Err(format!(
                    "{at}: each end must be a ref from nodes or an existing node id"
                ));
            };
            let request = CreateEdgeRequest {
                from_node_id,
                to_node_id,
                kind: spec.kind,
            };
            let (_, Json(edge)) = edges::create(self.app(), user, ApiJson(request))
                .await
                .map_err(|error| format!("{at}: {}", error_text(error)))?;
            created_edges.push(edge.id);
        }

        // Last: creating a `part_of` edge resets the child's position.
        for (at, node_id, [x, y, width, height]) in placements {
            self.place(
                user,
                node_id,
                x.map(Some),
                y.map(Some),
                width.map(Some),
                height.map(Some),
            )
            .await
            .map_err(|error| format!("{at}: {}", error_text(error)))?;
        }

        Ok(
            json!({ "ids": ids, "nodes_created": created_nodes.len(), "edges_created": created_edges.len() }),
        )
    }
}

#[tool_handler]
impl ServerHandler for LoomServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(server_info(
                self.state.mcp_public_url.as_deref().unwrap_or_default(),
            ))
            .with_instructions(INSTRUCTIONS)
    }
}

/// Name and logo for MCP clients, the logo served by the frontend at `public_url`.
fn server_info(public_url: &str) -> Implementation {
    let public_url = public_url.trim_end_matches('/');
    Implementation::new("loom", env!("CARGO_PKG_VERSION"))
        .with_title("Loom")
        .with_website_url(public_url)
        .with_icons(vec![
            Icon::new(format!("{public_url}/favicon.svg"))
                .with_mime_type("image/svg+xml")
                .with_sizes(vec!["any".into()]),
            Icon::new(format!("{public_url}/apple-touch-icon.png"))
                .with_mime_type("image/png")
                .with_sizes(vec!["180x180".into()]),
        ])
}

/// The caller's identity, put on the request by `mcp::authenticate` before
/// it ever reaches the MCP service.
fn auth(parts: &Parts) -> Result<AuthUser, ErrorData> {
    parts
        .extensions
        .get::<AuthUser>()
        .copied()
        .ok_or_else(|| ErrorData::internal_error("request was not authenticated", None))
}

/// The tool result for a write attempted with a `read` token - an
/// `isError` result, so the agent sees why and can tell the user. `None`
/// when the caller's token may write. A request with no scope on it counts
/// as read-only.
fn read_only_denied(parts: &Parts) -> Option<CallToolResult> {
    match parts.extensions.get::<TokenScope>() {
        Some(scope) if scope.allows_write() => None,
        _ => Some(CallToolResult::error(vec![ContentBlock::text(error_text(
            ApiError::Forbidden("this token is read-only"),
        ))])),
    }
}

fn error_text(error: ApiError) -> String {
    let (status, message) = error.status_and_message();
    format!("{message} (HTTP {})", status.as_u16())
}

fn to_value(value: impl Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|error| ApiError::Internal(error.into()))
}

/// Tool-level errors (bad input, not found, conflicts) go back as a normal
/// result with `isError`, so the agent sees the message and can correct
/// itself - a JSON-RPC error would reach the model as an opaque failure.
fn respond<T: Serialize>(result: Result<T, ApiError>) -> Result<CallToolResult, ErrorData> {
    match result.and_then(to_value) {
        Ok(value) => structured(value),
        Err(error) => Ok(CallToolResult::error(vec![ContentBlock::text(error_text(
            error,
        ))])),
    }
}

fn structured(mut value: Value) -> Result<CallToolResult, ErrorData> {
    compact(&mut value);
    if !value.is_object() {
        return Err(ErrorData::internal_error(
            "tool result must be an object",
            None,
        ));
    }
    Ok(CallToolResult::structured(value))
}

/// Drops nulls and canvas-layout keys, recursively - agents read every
/// token of a result, and a large graph is mostly both.
fn compact(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, field| !field.is_null() && !LAYOUT_KEYS.contains(&key.as_str()));
            map.values_mut().for_each(compact);
        }
        Value::Array(items) => items.iter_mut().for_each(compact),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_drops_nulls_and_layout_keys_recursively() {
        let mut value = json!({
            "node": { "id": "a", "notes": null, "canvas_x": 1.0, "canvas_y": null, "sort_order": 2 },
            "edges": [{ "id": "e", "kind": "requires", "extra": null }],
        });
        compact(&mut value);
        assert_eq!(
            value,
            json!({
                "node": { "id": "a", "canvas_x": 1.0 },
                "edges": [{ "id": "e", "kind": "requires" }],
            })
        );
    }

    /// A tool annotated as a write must refuse `read` tokens. Tools are
    /// plain methods, so this reads the source: a new write tool without
    /// the guard fails here instead of silently letting read-only tokens
    /// write.
    #[test]
    fn every_write_tool_checks_the_token_scope() {
        let source = include_str!("tools.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        let mut write_tools = 0;
        for tool in production.split("#[tool(").skip(1) {
            let header = tool.split("async fn").next().unwrap();
            if !header.contains("read_only_hint = false") {
                continue;
            }
            write_tools += 1;
            let body = tool.split("\n    }\n").next().unwrap();
            assert!(
                body.contains("read_only_denied(&parts)"),
                "write tool without a scope check:\n{header}"
            );
        }
        assert!(write_tools > 15, "found only {write_tools} write tools");
    }
}
