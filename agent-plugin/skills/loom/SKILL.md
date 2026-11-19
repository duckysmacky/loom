---
name: loom
description: >
  Work with the user's Loom graph (a self-hosted tracker of projects, studies and ideas) through
  the `loom` MCP server's `loom_*` tools. Use it when the user mentions Loom, or asks to plan or
  build a learning path, roadmap or curriculum, capture an idea, promote an idea into a project,
  log progress on a course or book, review what they're working on or what's stale or blocked,
  or organise nodes, edges, checklists and topics, or plan what to work on when with planner
  tasks (sprints, schedules, "what's next"). Also use it when setting up or troubleshooting the
  Loom MCP connection.
---

# Loom

Loom is a single-user graph for juggling many parallel projects, courses and half-formed ideas.
Every item is a **node**, and nodes are connected by **edges**. You work with it through the
`loom_*` MCP tools. If those tools aren't available, the connection isn't set up yet; see
[references/setup.md](references/setup.md).

## Domain model

**Node kinds.** A kind decides what a node can hold, and the server rejects anything else:

| Kind      | What it is                                  | Can hold                                                                                |
| --------- | ------------------------------------------- | --------------------------------------------------------------------------------------- |
| `idea`    | An uncommitted capture                      | Notes only - no status, no focus tier                                                   |
| `project` | Something to build or do                    | A **checklist**                                                                         |
| `study`   | A course, book, video series or topic       | A **progress counter**: `progress_current` / `progress_total` / `progress_unit` (e.g. 3 / 12 "chapters") |
| `path`    | A container, like a learning path or roadmap | **Children**: other nodes join it with a `part_of` edge. Paths can nest. Status, dates and last touch are derived from what's inside. |

**Ideas** are every `idea`-kind node: the user's Ideas list, kept off the board until promoted.
They have **no status and no focus**. Sending either for an idea is an error, and results omit
them.

**Status** (projects, studies and paths) runs `idea` → `queued` → `active` → `paused` → `done`.
The `idea` status is an ordinary status, not the Ideas list. Any node can also be **archived**
(`archived: true`): a flag independent of status that hides it from the board and dashboard,
ideas and paths included. Archiving or restoring a path does the same to everything inside it.

**Focus tier** is `primary`, `secondary` or `background`. It is separate from status, and it
orders the dashboard's list of active nodes. Keep `primary` for the few things the user is actively
pushing.

**Notes** are free-form Markdown. Use them for descriptions, links, resources and acceptance
criteria.

**Topics** are free-form tags such as "rust" or "math". They never block anything.

**Edges** always point *from* the node being described:

- `requires`: `from` depends on `to`. `from` stays **blocked** until `to` is `done`. Use this for
  order: "Lesson 2 requires Lesson 1". Cycles are rejected.
- `part_of`: `from` is a child of the path `to`. The target must be a `path`. A node sits in at
  most one path. Cycles are rejected.
- `precedes`: `from` should be worked on before `to`. An organizational "do this first" order
  that never blocks anything. Cycles are rejected. Prefer `requires` only for real
  prerequisites, and `precedes` when the order is just a suggestion.
- `related`: a soft link with no effect. Cycles are allowed.

**Derived fields.** These are computed and read-only, so never try to set them:

- `blocked`
- `container_progress`: done/total of a path's children (ideas skipped)
- `path_progress`: every study counter and project checklist inside a path, summed (12/15 +
  3/5 = 15/20)
- a path's `status`: anything active inside makes it `active`, else anything paused makes it
  `paused`, else anything still to do (or nothing at all) makes it `queued`; once everything is
  finished it's `done` (archived flags don't count). Ideas are skipped, nested paths
  walked through. Never send a start/completion date for a path, and never send a status
  unless the user set path statuses to manual (then it's set by hand and the request is
  accepted).
- `checklist_progress`
- `last_poked_at`
- `stale_since`

**Pokes and staleness.** A **poke** is an "I worked on this" log entry. A node untouched (no
poke, else since creation) past the user's threshold (14 days by default) is **stale**, and
`stale_since` records when it crossed it. Which kinds and statuses can go stale, whether stale
active nodes are paused automatically and how paths inherit staleness are the user's settings.
Done, archived and idea-kind nodes never go stale. A poke (live or backdated with `poked_at`)
that brings the last touch back within the threshold clears it. Paths can't be poked: a path's
last touch is the latest poke on anything inside it.

**Planner and tasks.** Nodes say *what* the user works on; the planner says *when*. A **task**
is a slice of work on one `project` or `study` (never an idea or path, never orphaned). A node
can have many tasks, so the same project can come back in several periods ("Release v2.2" now,
"Release v2.3" after another project). The planner is a gantt-like chart in abstract integer
**units** (0, 1, 2, ... - not dates; the user may name them, e.g. weeks):

- A task spans `start_unit .. start_unit + duration` inside a **row**. Tasks in one row run in
  sequence and never overlap; tasks in different rows run in parallel. A task without
  `row_id`/`start_unit` is **unplaced** (waiting in the planner's side panel).
- Rows are titled and sit at top level or inside a titled **section** (a collapsible group).
- Task `status` is `not_started`, `in_progress` or `completed`. The **Now line** (`now_unit`)
  marks the current unit. With the user's auto status setting on, a placed task is completed
  once the line passes its end, in progress while the line is inside it, not started before it,
  and its status can't be set by hand.
- Task state can drive the node, per the user's settings: a task in progress makes its node
  `active` (reopening a done one), all tasks completed marks it `done`, completing a task pokes
  it, and optionally an active node with nothing in progress is paused. So don't also flip the
  node's status by hand.
- `task_progress` on a node is its completed / total tasks. Leaving `project`/`study` for
  `idea`/`path` deletes its tasks.

**Promoting** means changing a node's `kind` in place, keeping the same id and edges. The node
loses whatever the new kind can't hold:

- leaving `project` deletes its checklist
- leaving `study` clears its progress
- leaving `path` releases its children
- becoming an `idea` clears status and focus (and ends any running active period)

Active periods record the node's focus when they open, but a focus change through the tools does
not split the running period - only the web app's opt-in setting does.

Promoting an idea sets status `queued` and focus `secondary` unless you pass others. Always tell
the user what will be lost, and confirm before promoting.

## Tools

| Tool | Use it to |
| --- | --- |
| `loom_get_overview` | Get dashboard counts plus the active (non-path, primary focus first), stale, soon-stale (`going_stale`) and recent-idea nodes and paths. Good for "what am I working on?" |
| `loom_get_graph` | Get every node, edge and topic, plus the canvas's sticky notes and arrows. **Start here before any bulk change.** |
| `loom_list_nodes` | Filter nodes by `kind` / `status` / `focus` / `view` (`ideas`, `archived` = flag set), or by a title `search`. |
| `loom_get_node` | Get one node with its edges both ways, its checklist, its planner tasks and recent pokes. |
| `loom_create_node` | Create one node. It can also take `checklist` (projects) and `topic_ids`. |
| `loom_create_subgraph` | Create many nodes and the edges between them in **one all-or-nothing call**. |
| `loom_update_node` | Change a node's fields. Send only the fields that change; `null` clears a field. A new `kind` promotes the node. |
| `loom_delete_node` | Delete a node for good, along with its edges, checklist and pokes. |
| `loom_create_edge` / `loom_delete_edge` | Connect or disconnect nodes. |
| `loom_add_checklist_items` / `loom_update_checklist_item` / `loom_delete_checklist_item` | Manage a project's checklist. `done: true` ticks an item. |
| `loom_get_planner` | Get the planner: `now_unit`, sections, rows (by position) and every task, placed or not. |
| `loom_create_task` / `loom_update_task` / `loom_delete_task` | Manage tasks. Place with `row_id` + `start_unit`; unplace by sending both as `null`; `node_id` moves a task to another project/study. |
| `loom_create_planner_section` / `loom_create_planner_row` | Add a titled section, or a titled row (top level, or inside a section with `section_id`). |
| `loom_set_planner_now` | Move the Now line. Only when the user says time has moved on - it can change task and node statuses. |
| `loom_list_topics` / `loom_create_topic` / `loom_update_topic` / `loom_delete_topic` | Manage tags. |
| `loom_attach_topic` / `loom_detach_topic` | Tag or untag a node. |
| `loom_poke_node` | Log work on a node; optional `poked_at` (RFC 3339, not in the future) backfills work done earlier. |
| `loom_place_nodes` | Set where nodes sit on the Board canvas (see [Placing nodes](#placing-nodes-on-the-canvas)). |
| `loom_create_note` / `loom_update_note` / `loom_delete_note` | Manage sticky notes on the canvas (see [Notes and arrows](#notes-and-arrows-on-the-canvas)). |
| `loom_create_arrow` / `loom_delete_arrow` | Draw or remove an annotation arrow between notes and/or nodes. |

When a tool fails (validation, not found, conflict, cycle), it returns an error result with a
plain message. Read the message, fix the input and retry. Don't guess ids: look them up.

## Working rules

1. **Read before you write.** Call `loom_get_graph` or `loom_list_nodes` first. Reuse existing
   nodes, paths and topics instead of creating duplicates. A topic name that already exists is
   a conflict.
2. **Ask before destructive or sweeping changes.** That covers deleting nodes, promoting away
   from a kind that holds data, and rewriting many nodes at once. Creating things the user asked
   for needs no extra confirmation.
3. **Don't invent progress.** Only set `status: done`, tick checklist items or raise
   `progress_current` when the user says the work happened. Log real work with a poke; if the user
   mentions work from earlier, backdate it with `poked_at` rather than poking "now".
4. **Uncommitted things are ideas.** Capture them as `kind: idea` with no status or focus. New
   projects, studies and paths default to `queued` / `secondary`; for a plan the user wants to
   start, set the first step `active` and leave the rest `queued`.
5. **Pick the kind by what the node needs.** Something to read or watch with a count is a
   `study`. Something to build with steps is a `project`. A grouping is a `path`. Anything not
   yet committed is an `idea`.
6. **Keep notes useful.** Put a short description, key resources (links) and what "done" means
   in `notes`, as Markdown.
7. After creating things, **summarise what you made**: titles, kinds and how they connect. Mention
   that the user will find it on the Board, under the path's box on the canvas.

## Recipe: build a learning path

For "Create a learning path for X":

1. Call `loom_get_graph` to check for an existing path or nodes on X, and to find topics to reuse.
2. Design 4–10 steps. Use a `study` per course, book or doc set, with `progress_total` and
   `progress_unit` when the size is known (e.g. 12 "chapters"). Use a `project` for hands-on
   practice, with a `checklist` of milestones.
3. Make **one** `loom_create_subgraph` call:
   - `nodes`: the `path` (the goal, with notes on scope) plus every step, each with a `ref`
     (`"path"`, `"s1"`, `"s2"`, …), a clear title and Markdown `notes`.
   - `edges`:
     - each step `part_of` the path
     - `requires` edges for the order: `{"from": "s2", "to": "s1", "kind": "requires"}`. Add
       these only where a real prerequisite exists; parallel steps get none.
     - `precedes` edges (`{"from": "s1", "to": "s2", "kind": "precedes"}`) where the order is
       only a recommendation.
     - optionally `related` links to existing nodes, using their ids.
4. Lay it out as a diagram (see [Placing nodes](#placing-nodes-on-the-canvas)): each step goes
   in the column after its prerequisites, parallel steps are stacked, and the path box sits
   clear of the existing nodes.
5. If topics fit, pass existing `topic_ids` on the nodes. You can also create one topic first
   with `loom_create_topic` and use its id.
6. Report back:
   - the path
   - the steps in order
   - which steps are blocked until earlier ones are done

Example `loom_create_subgraph` arguments. The book and the Tokio tutorial don't depend on each
other, so they're stacked in the first column. The chat server requires both, so it sits one
column right, level with the gap between them. The path goes below the existing nodes, which
here end at y = 320.

```json
{
  "nodes": [
    {"ref": "path", "kind": "path", "title": "Learn async Rust",
     "notes": "Goal: write and debug async services with Tokio.", "x": 0, "y": 400},
    {"ref": "book", "kind": "study", "title": "Asynchronous Programming in Rust (book)",
     "status": "queued", "progress_current": 0, "progress_total": 10, "progress_unit": "chapters",
     "notes": "https://rust-lang.github.io/async-book/", "x": 24, "y": 56},
    {"ref": "tokio", "kind": "study", "title": "Tokio tutorial", "status": "queued",
     "progress_current": 0, "progress_total": 9, "progress_unit": "sections", "x": 24, "y": 192},
    {"ref": "chat", "kind": "project", "title": "Build a chat server", "status": "queued",
     "checklist": ["Accept TCP connections", "Broadcast messages", "Graceful shutdown"],
     "x": 294, "y": 124}
  ],
  "edges": [
    {"from": "book", "to": "path", "kind": "part_of"},
    {"from": "tokio", "to": "path", "kind": "part_of"},
    {"from": "chat", "to": "path", "kind": "part_of"},
    {"from": "chat", "to": "book", "kind": "requires"},
    {"from": "chat", "to": "tokio", "kind": "requires"}
  ]
}
```

## Recipe: plan the next stretch of work

For "Plan my next weeks: finish A's v2.2, then B, then v2.3; learn D before building C":

1. `loom_get_planner` and `loom_get_graph`: find the nodes, existing rows/sections and where
   the last tasks end, so the plan continues after them instead of overlapping.
2. Create missing nodes first (tasks need a project or study). A small project that is one
   piece of work gets one task titled like the node.
3. Use one row per stream of sequential work; put parallel work in separate rows, grouped in a
   section when related ("Learning", "Client work"). Create rows with titles like "Row 1".
4. Create tasks back to back: each `start_unit` is the previous task's `start_unit + duration`.
   Ask how long things take if unsure; durations are in the user's units.
5. Respect `requires`: a task for C starts no earlier than D's task ends.
6. Don't move the Now line unless the user says time has passed. Report the plan as a short
   schedule (units, rows, tasks).

## Placing nodes on the canvas

The Board canvas shows nodes as cards and paths as boxes around their children. An unplaced
node isn't drawn: it waits in the canvas's **Unplaced** side panel until the user drags it in
(unless they turned on auto-place). So place what you create, e.g. a new learning path or a
cluster next to related work.

**Coordinates.** Pixels at a card's top-left, x right and y down. A card is **190 × 96**.
Inside a path, positions are relative to the box, whose content starts at **(24, 56)**; the
56 px above that is its header. Top-level nodes and boxes are absolute. A box fits its children
unless it has `canvas_width` / `canvas_height`, so leave the size unset.

**Lay it out like a diagram.** The canvas draws `requires` and `precedes` arrows left to right,
so positions should show the dependency structure:

- **Order goes horizontally.** A node sits in the column to the right of everything it
  requires or that precedes it: `x = 24 + rank × 270`, where rank 0 means it requires nothing in the path and
  otherwise it's one more than its highest-ranked prerequisite.
- **Parallel or related goes vertically.** The canvas connects related cards top to bottom.
  Nodes in the same column are stacked
  `y = 56 + row × 136`. Never string independent nodes along one row, because that reads as an
  order that doesn't exist.
- **Centre a node on what it connects to.** Its y is the middle of its prerequisites' y
  values, so the arrows fan in evenly. If B requires A and C, stack A and C in one column and
  put B in the next column, level with the gap between them.
- Keep chains on the same row so their arrows run straight, and never overlap cards.

**New work among existing nodes.** Read `loom_get_graph`, then put a new top-level path or
cluster below everything already there (y = lowest bottom edge + 80) or to its right. A single
new node goes beside the node it relates to.

**Setting positions:**

- On create: pass `x` / `y` on `loom_create_subgraph` nodes. They're applied after the edges.
- Existing nodes: use `loom_place_nodes`. Fields you omit are left as they are; `x: null,
  y: null` sends a node back to the Unplaced panel.
- Joining or leaving a path clears a node's position, because it's relative to the box. Place
  the node again after changing a `part_of` edge.
- Don't move nodes the user arranged by hand unless they ask.

## Notes and arrows on the canvas

Sticky notes are free text on the Board canvas, **not nodes**: no kind, status or progress,
and they never show up in node lists. Use them for annotations the user asks for ("leave a
note next to X saying ..."), never as a substitute for an idea node.

- A note's `canvas_x` / `canvas_y` is its top-left corner (default size 200 × 140). Put it
  beside what it describes, e.g. right of a card: `x = card x + 190 + 30`.
- With `path_id` the note sits inside that path box and moves with it; its position is then
  relative to the box (content starts at 24, 56). Moving it in or out of a path needs the new
  position too.
- Arrows (`loom_create_arrow`) connect any two notes/nodes: exactly one `from_node_id` or
  `from_note_id`, and one `to_node_id` or `to_note_id`. They are purely visual and mean nothing
  to the graph. For a real relationship between nodes, use an edge. `from_side` / `to_side`
  (`top`, `right`, `bottom`, `left`; default `right` -> `left`) pick where it leaves and enters.
- Deleting a note or node deletes its arrows.

## Other common requests

- **"Capture an idea"**: `loom_create_node` with `kind: idea` and no status/focus. Put the gist
  in `notes`. Don't over-structure it.
- **"Turn idea X into a project"**: `loom_update_node` with `kind: project` (status defaults to
  `queued`, focus to `secondary`). Then add a checklist with `loom_add_checklist_items`. An idea holds nothing
  that could be lost, so this is safe.
- **"I read two more chapters of Y"**: `loom_get_node` to read `progress_current`, then
  `loom_update_node` with the new value, then `loom_poke_node`.
- **"What should I work on?"**: call `loom_get_overview`, then weigh these:
  - active nodes that aren't blocked, primary focus first
  - stale nodes
  - paths with little progress

  Recommend next steps; don't change anything unless asked.
- **"Move X into path Y"**: a node can be in only one path. Check `loom_get_node` for an
  existing outgoing `part_of` edge, delete it, then create the new one. Then place X inside Y's
  box with `loom_place_nodes`, next to the steps it relates to.
- **"Tidy up this path"**: read the path's children and their `requires` edges, then give each
  child a new position with the diagram rules above in one `loom_place_nodes` call. Confirm
  first if the user arranged the path by hand.
