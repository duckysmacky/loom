# Loom

A flexible manager for everything you're building, studying, and dreaming up.

![License](https://img.shields.io/badge/license-AGPL--3.0-blue)
[![Version](https://img.shields.io/github/v/release/duckysmacky/loom?include_prereleases&label=version)](https://github.com/duckysmacky/loom/releases)

## Table of contents

- [About](#about)
- [Features](#features)
  - [Nodes](#nodes)
  - [Connections](#connections)
  - [Topics](#topics)
  - [Pokes & staleness](#pokes--staleness)
  - [Views](#views)
  - [Ideas & promoting](#ideas--promoting)
  - [Quick capture, command palette, and detail panel](#quick-capture-command-palette-and-detail-panel)
  - [Settings](#settings)
  - [MCP Server](#mcp-server)
- [Installation](#installation)
  - [Requirements](#requirements)
  - [Quick start](#quick-start)
  - [Configuration](#configuration)
  - [Self-hosting on a VPS](#self-hosting-on-a-vps)
  - [Updating](#updating)
  - [Using an external Postgres](#using-an-external-postgres)
  - [Backups](#backups)
- [REST API access](#rest-api-access)
- [MCP server setup (optional)](#mcp-server-setup)
  - [Setting up](#setting-up)
  - [Connecting agents](#connecting-agents)
  - [Connecting other agents](#connecting-other-agents)
  - [What agents can do](#what-agents-can-do)
- [Development](#development)
- [License](#license)

## About

Loom is a single-user web app for tracking projects, studies, and ideas as
one connected graph, built to fight the context-switching overload of
juggling several parallel projects, courses, and half-formed ideas at
once.

It isn't a kanban board or a task manager, on purpose:

- **Nodes are things you pursue, not tasks to check off.** A project, a
  course, or a raw idea - each with its own progress, not a checklist
  item lost among a hundred others.
- **Dependencies decide what's blocked.** Draw a `requires` edge between
  two nodes and the dependent one is automatically marked blocked until
  the other is done - no manual "waiting on" label to keep in sync.
- **Working on something is a deliberate signal, not an edit.** "Poking"
  a node logs that you touched it today, separate from whatever field you
  changed - so "last touched" actually means something.
- **Staleness nudges you back.** Anything active that hasn't been poked
  in two weeks quietly surfaces on the dashboard instead of getting
  lost.
- **Ideas get promoted, not recreated.** Write something down as a loose
  idea, then commit to it later in place - same node, same connections,
  now tracked for real.

## Features

### Nodes

Every node has a **kind**, and each kind can do something the others
can't:

| Kind | For | Can track |
|---|---|---|
| **Idea** | A loosely captured, uncommitted thought | - (no status or focus either) |
| **Project** | Something being actively built | A checklist |
| **Study** | A course, book, or topic | A progress counter (e.g. "15 of 30 chapters") |
| **Path** | A learning path or roadmap | Other nodes nested inside it (paths can nest too); its status, dates, last touch and overall progress all come from what's inside |

Promoting an idea to project/study/path changes its kind in place - same
node, same connections - and drops only what the new kind genuinely can't
hold (leaving a project behind drops its checklist, for instance).

Every node except an idea also has a **status** (idea -> queued -> active ->
paused -> done) and a **focus** tier (primary / secondary / background,
independent of status) that orders what's active on the dashboard, plus
notes, an accent color, and free-form topics.

### Connections

Nodes connect with directed edges:

- **Requires** - a hard dependency. The dependent node shows as
  **blocked** until the required one is done.
- **Inside a path** - nests a node inside a path/roadmap container. A
  node lives in only one path at a time.
- **Precedes** - a soft "do this first" order between two nodes. It
  never blocks; cycles are rejected.
- **Related** - a soft, non-blocking association.

On the canvas, an unmet `requires` edge always shows in a distinct
color; turn on "Connection labels" in Settings to also name every edge
(requires, next, related, part of) in small text above its line.

### Topics

Free-form tags for filtering, coloring, and grouping nodes - kept
separate from the dependency graph so tagging never clutters what
actually blocks what.

### Pokes & staleness

"Poke" a node to log that you worked on it today. It's how "last
touched" is tracked, independent of any field edit. Anything active that
hasn't been poked in 14 days shows up on the dashboard as going stale,
with a poke button right there. Queued and paused nodes can show up too
(by default queued only if poked before, paused never), and the number of
days is adjustable - all under Settings > Features.

Forgot to poke? The small clock button to the right of the poke button
in a node's detail view logs a poke at a past date and time instead (never in the future). It doesn't
switch the node to active, and it can't lower "last touched" below a
newer poke.

### Views

- **Dashboard** - your active nodes (primary focus first, then secondary
  and background; unblocked before blocked; paths are listed separately),
  what's going stale, your latest ideas, and your paths with their status
  and focus, at a glance.
- **Organized board** - a card grid, grouped by focus, kind, status,
  or tag.
- Paths expand and collapse: collapsed (a single card) by default on the
  dashboard and organized board, expanded on the canvas.
- **Canvas board** - a draggable node graph: position and path 
  membership persist, path boxes resize, and dragging between handles
  creates connections. New nodes wait in an Unplaced side panel until
  you drag them in (or turn on auto-place in Settings). Shift-drag or
  Ctrl-click to select several nodes, then move, unplace or delete them
  together.
  **Sticky notes** (+ Note) put free text on the canvas without
  creating a node - double-click to edit, resize, drop into a path box to
  move with it. Connecting a note, or picking "Arrow" when connecting two
  nodes, draws an annotation arrow that means nothing to the graph.
- **Timeline board** - bars from started to completed (or to now),
  with a marker for the last time you poked each one. Bars are styled by
  the node's focus (solid dark primary, solid light secondary, dashed
  background). Each active period records the focus it ran under, so
  moving a node between focus tiers shows up as separate bars. By default
  a period keeps its focus until you edit it in the node editor; turn on
  "New period on focus change" in Settings > Features to start a new
  period automatically whenever you change focus.

All three board views share one filter/search bar (kind, status, focus,
topic, search), so switching views never resets what you're looking at.

### Planner

Nodes say *what* you work on; the **Planner** says *when*. Break a project
or study into **tasks** and lay them out on a gantt-style chart measured in
plain units (0, 1, 2, ... - call them weeks, sprints or days in Settings),
not calendar dates:

- Tasks in a **row** run one after another; tasks in different rows run in
  parallel. Group related rows into titled, collapsible **sections**.
- Drag a task to move it (across rows too), drag its right edge to resize,
  double-click an empty cell to add one. Unscheduled tasks wait in the
  side panel until you drag them onto a row.
- Ctrl-click tasks on the chart to select several, or Shift-click for a whole
  range, then drag them as one block, set their status or color, or delete them.
- The same project can come back as several tasks ("Release v2.2" now,
  "Release v2.3" later) without rewiring edges or flipping statuses.
- The yellow **Now line** marks the current unit; drag it as time passes.
  Tasks behind it are completed, under it in progress, ahead of it not
  started (or set statuses by hand with auto status off).
- Task progress can drive its node: a task in progress makes the node
  active, finishing all of them marks it done, completing one pokes it,
  and optionally a node with nothing in progress is paused. Each is a
  toggle in Settings > Features.
- A node's detail panel lists its tasks (with **Plan as one task** for a
  project that is a single piece of work), and the dashboard shows the
  tasks in progress.

### Ideas & promoting

Ideas are uncommitted captures: they have no status and no focus tier,
and live in the Ideas tab of the Nodes page, out of the way of the board
(the board's "Show ideas" switch brings them in). Promoting an idea opens
a dialog to set its real kind, status, and focus in one step.

### Quick capture, command palette, and detail panel

- Press **N** anywhere to quick-capture an idea (title and topics; pick
  another kind to also set its focus and status).
- Press **Shift+N** (or **New** in the top bar) for the full constructor:
  kind, notes, accent, status, focus, start date, checklist or progress,
  connections, and topics in one form.
- Press **Ctrl+K** for a command palette: fuzzy node search plus
  navigation, capture, and sign-out commands.
- Click any node to open its detail panel as a deep-linkable slide-over
  - notes, progress, connections, checklist, pokes, and history, all in
  one place.

### Settings

Account (email, password, account deletion), appearance (theme, density, canvas connection
labels), topics & tags, functionality defaults (default board view,
quick-capture defaults, poke-from-cards), and connections (MCP
server URL, access tokens for the REST API and MCP, connected apps).

### MCP Server

An optional, built-in [MCP](https://modelcontextprotocol.io) server lets
AI agents - Claude (chat, Cowork, Code) or any other MCP client - read
and edit your graph. Ask an agent to "build me a learning path for
async Rust" and it creates the path, its study and project nodes with
notes, checklists and progress units, and the `part_of`/`requires` edges
between them, in one go. Connectors sign in through Loom's own consent
page. Claude and Codex plugins with a Loom skill are included. Off by default - see
[MCP server (optional)](#mcp-server-setup).

## Installation

### Requirements

- Docker and Docker Compose
- A domain and reverse proxy (nginx, Caddy, etc.) if self-hosting
  publicly - see [Self-hosting on a VPS](#self-hosting-on-a-vps)

### Quick start

```sh
git clone https://github.com/duckysmacky/loom.git
cd loom
cp .env.example .env
```

Edit `.env`: at minimum, set `JWT_SECRET` to a real secret
(`openssl rand -hex 32`) and change `DB_PASSWORD`.

```sh
docker compose up -d
```

Open `http://localhost:8081` to access the app

### Configuration

All variables live in `.env` (see `.env.example`):

| Variable | Default | Description |
|---|---|---|
| `DB_HOST` | `database` | Postgres host - `database` for the bundled container, or an external host |
| `DB_PORT` | `5432` | Postgres port |
| `DB_NAME` | `loom` | Postgres database name |
| `DB_USER` | `loom` | Postgres user |
| `DB_PASSWORD` | - | Postgres password - change this |
| `DATABASE_URL` | - | Only used for compile-time query checks; keep in sync with the `DB_*` vars above |
| `BACKEND_PORT` | `8080` | Host port the API is published on |
| `FRONTEND_PORT` | `8081` | Host port the web UI is published on |
| `LOOM_VERSION` | `latest` | Image tag `docker compose up` pulls - pin to a release (e.g. `1.0.0`) for a stable deploy |
| `BIND_ADDR` | `0.0.0.0:8080` | Address the backend binds to inside its container - only change if running the binary directly, outside Docker |
| `RUST_LOG` | `info` | Backend log level |
| `JWT_SECRET` | - | Signs/verifies JWT access tokens. Generate with `openssl rand -hex 32`. Must be at least 32 bytes - the app refuses to start otherwise |
| `ALLOW_SIGNUP` | `true` | Whether `POST /api/auth/signup` accepts new accounts. If it is `false` and you delete your account, set it back to `true` to sign up again |
| `MCP_ENABLED` | `false` | Turns on the [MCP server](#mcp-server-setup) for AI agents |
| `PUBLIC_URL` | - | Public origin Loom is served at, e.g. `https://loom.example.com` (no path, no trailing slash). Required when `MCP_ENABLED=true` |
| `CORS_ORIGINS` | - | Comma-separated origins (e.g. `https://dashboard.example.com`) whose browser JavaScript may call `/api` with an [access token](#rest-api-access). Exact origins only - no paths, no `*`. Empty = off |

### Self-hosting on a VPS

Both compose ports are bound to `127.0.0.1` - they're meant to sit behind
a reverse proxy, not be reachable directly. The frontend container
already proxies `/api/` to the backend internally, so your reverse proxy
only needs one upstream. An nginx example:

```nginx
server {
    server_name loom.example.com;
    listen 443 ssl;

    http2 on;

    # export files can be bigger than nginx's 1 MB default
    client_max_body_size 20m;

    location / {
        proxy_pass http://127.0.0.1:8081;
        proxy_http_version 1.1;

        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";

        # suggested settings for MCP server support
        # proxy_read_timeout 1h;
        # proxy_buffering off;

        proxy_redirect off;
    }
}
```

The `/api/auth/*` rate limiter reads the client IP from
`X-Forwarded-For`/`X-Real-IP`, so this block must set one of those -
otherwise every request behind the proxy collapses into one shared
rate-limit bucket. nginx forwards that header through to the backend
unless something overrides it, which nothing here does.

**HTTPS is required** - the refresh-token cookie is marked `Secure`, so
login won't work over plain HTTP through a public proxy. Get a
certificate with [certbot](https://certbot.eff.org/) (or your proxy's
built-in ACME support) and point your reverse proxy at 443.

### Updating

```sh
docker compose pull
docker compose up -d
```

Pin `LOOM_VERSION` in `.env` to a specific release tag if you'd rather
update deliberately than track `latest`.

### Using an external Postgres

Point the `DB_*` vars at your instance and run just the app services:

```sh
docker compose up -d backend frontend
```

### Backups

The whole instance, every account included:

```sh
docker compose exec database pg_dump -U loom loom > backup.sql
```

One account's data, as a single JSON file: **Settings -> Data -> Export**.
Import it into any account, on the same server or another one, from the
same tab. If some items already exist there, Loom asks whether to keep
yours or use the file's version. The file never holds your email,
password, settings or access tokens.

To export on a schedule, use an [access token](#rest-api-access) with the
`read` scope:

```sh
curl -fH "Authorization: Bearer loom_..." \
  https://loom.example.com/api/export > loom-export.json
```

An import file can be up to 20 MB. If you see "the server refused the
file as too large", raise `client_max_body_size` in your own reverse proxy
(see the nginx example above).

## REST API access

Scripts, other websites and services can read (and optionally edit) your
graph through the same REST API the web app uses, with a long-lived access
token instead of a login.

1. In Loom, open **Settings -> Connections -> Access tokens**, pick a name,
   a scope and an expiry, and create the token. It is shown once.
2. Send it as a bearer token:
   ```sh
   curl -H "Authorization: Bearer loom_..." \
     "https://loom.example.com/api/nodes?status=active&focus=primary"
   ```

Tokens work on the data endpoints: `/api/nodes`, `/api/topics`,
`/api/edges`, `/api/checklist`, `/api/periods`, `/api/canvas`,
`/api/tasks`, `/api/planner`, `/api/board/*`, `/api/dashboard`,
`/api/export` and `/api/import`. They never work on account endpoints
(`/api/auth/*`, `/api/tokens`, `/api/oauth/*`).

Tokens that Claude connectors and other apps get through the OAuth sign-in
work on `/mcp` only.

Calling from a *server* needs nothing more. Calling from browser JavaScript
on another site is blocked by the browser unless you list that site's
origin in `CORS_ORIGINS` (see [Configuration](#configuration)).

## MCP server setup

Loom can expose your graph to AI agents over the
[Model Context Protocol](https://modelcontextprotocol.io). It's part of
the backend - no extra container - and stays switched off unless you
enable it. Skip this section if you don't use AI agents.

### Setting up

Add to `.env`:

```sh
MCP_ENABLED=true
PUBLIC_URL=https://loom.example.com   # exactly the address you open Loom at
```

Everything MCP-related goes through the same frontend container as the rest of
the app, so the single upstream from
[Self-hosting on a VPS](#self-hosting-on-a-vps) still covers it. A few
additions are recommended:

- `proxy_set_header Host $host;` - so the backend sees your real domain
- `proxy_read_timeout 1h;` and `proxy_buffering off;`, since MCP responses can stream.

### Connecting agents

Enable the server above first. Replace `https://loom.example.com` with your
instance URL. Plugins include both MCP configuration and the `loom` skill.

<details>
<summary>Claude app (desktop and web)</summary>

**Plugin (recommended)** - adds the server and the `loom` skill. The skill also
works in the mobile app.

1. Open **Customize** in the left sidebar and go to the **Plugins** tab. If the
   sidebar shows **Plugins** instead, select it.
2. Click **Add**, then **Add marketplace**.
3. Choose **Add from a repository** and enter
   `duckysmacky/duckysmacky-plugin-marketplace`.
4. Back in the **Plugins** tab, open **Discover**, select `loom` from the
   **Duckysmacky** marketplace and click **Add**.
5. Enter your instance URL (`https://loom.example.com`) as **Loom URL**. If
   Claude does not ask for it, open the plugin's settings, fill in the field and
   save.
6. Open **Customize**, then **Connectors**, find `loom` and click **Connect**.
7. Sign in to Loom if asked, check the app name and click **Approve**.

**Custom connector** - use this instead if you only want the server, or if the
plugin's `loom` connector does not appear.

1. Open **Customize**, then **Connectors**.
2. Click **Add**, then **Add custom connector**, and enter
   `https://loom.example.com/mcp`. Leave the OAuth fields empty: Claude
   registers itself.
3. Find `loom` in the list, click **Connect**, sign in and click **Approve**.

On Team and Enterprise plans an owner adds the connector under
**Organization settings > Connectors** first.

</details>

<details>
<summary>Claude Code</summary>

```sh
claude plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace
claude plugin install loom@duckysmacky --config loom_url=https://loom.example.com
```

Then start a new session, run `/mcp`, pick `loom` and authenticate in the
browser.

</details>

<details>
<summary>Codex</summary>

1. Install the plugin:

   ```sh
   codex plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace
   codex plugin add loom@duckysmacky
   ```

2. The plugin ships a placeholder URL. Override it with your instance's. This is
   saved in `~/.codex/config.toml` and survives plugin updates:

   ```sh
   codex mcp add loom --url https://loom.example.com/mcp
   ```

3. If the sign-in page did not open by itself, run `codex mcp login loom`.
4. Approve the connection, then start a new session.

</details>

<details>
<summary>ChatGPT desktop app</summary>

1. Add the marketplace from a terminal (needs the Codex CLI):

   ```sh
   codex plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace
   ```

2. Restart the ChatGPT desktop app.
3. Select **ChatGPT**, choose **Work**, and open **Plugins**.
4. Select the **Duckysmacky** marketplace and install `loom`.
5. The plugin ships a placeholder URL. Open **Settings**, then **MCP servers**,
   and add a server named `loom` of type **Streamable HTTP** with URL
   `https://loom.example.com/mcp`. Save and restart the app.
6. In the same list, click **Authenticate** next to `loom`, sign in to Loom and
   approve.
7. Start a new chat to use the plugin.

</details>

<details>
<summary>Antigravity</summary>

1. Install the plugin. This installs **only the skill**, not the MCP server:

   ```sh
   agy plugin install https://github.com/duckysmacky/loom/tree/master/agent-plugin
   ```

2. Add the server:

   ```sh
   agy mcp add loom https://loom.example.com/mcp
   ```

   Or add it to `~/.gemini/config/mcp_config.json` by hand:

   ```json
   {
     "mcpServers": {
       "loom": {
         "serverUrl": "https://loom.example.com/mcp"
       }
     }
   }
   ```

3. Start `agy`, run `/mcp`, select `loom`, choose **Authenticate** and approve
   in the browser. Paste the code back into the terminal if asked.

To use a personal access token instead of OAuth (**Settings > Connections** in
Loom):

```sh
agy mcp add --header "Authorization: Bearer loom_..." loom https://loom.example.com/mcp
```

</details>

<details>
<summary>Other agents</summary>

**Install the skill** (requires Node.js/npm):

```sh
npx skills add duckysmacky/loom --skill loom
```

See the [skills CLI reference](https://github.com/vercel-labs/skills/blob/main/docs/commands.md)
for installation options.

**Connect MCP separately.** `npx skills add` installs instructions only; it
does not configure MCP or authenticate. Add a Streamable HTTP server in your
agent's MCP settings with URL `https://loom.example.com/mcp`. Either:

- Complete OAuth login (discovery, dynamic client registration and PKCE), or
- Create a personal access token in **Loom → Settings → Connections** and set
  the header `Authorization: Bearer loom_...`. Choose **Read & write** if the
  agent should edit; read-only tokens only allow reads.

For clients using JSON `mcpServers` configuration:

```json
{
  "mcpServers": {
    "loom": {
      "type": "http",
      "url": "https://loom.example.com/mcp"
    }
  }
}
```

</details>

### What agents can do

The tools map one-to-one onto what the web app can do - same
validation, same rules:

| Area | Tools |
|---|---|
| Read | `loom_get_overview`, `loom_get_graph`, `loom_list_nodes`, `loom_get_node` |
| Nodes | `loom_create_node`, `loom_update_node` (incl. promoting), `loom_delete_node`, `loom_poke_node` |
| Build in bulk | `loom_create_subgraph` - many nodes plus their edges in one all-or-nothing call, optionally with canvas positions |
| Layout | `loom_place_nodes` - set where nodes and path boxes sit on the Board canvas (unplaced nodes are laid out automatically) |
| Edges | `loom_create_edge`, `loom_delete_edge` |
| Canvas notes | `loom_create_note`, `loom_update_note`, `loom_delete_note`, `loom_create_arrow`, `loom_delete_arrow` - sticky notes and annotation arrows |
| Checklists | `loom_add_checklist_items`, `loom_update_checklist_item`, `loom_delete_checklist_item` |
| Planner | `loom_get_planner`, `loom_create_task`, `loom_update_task`, `loom_delete_task`, `loom_create_planner_section`, `loom_create_planner_row`, `loom_set_planner_now` |
| Topics | `loom_list_topics`, `loom_create_topic`, `loom_update_topic`, `loom_delete_topic`, `loom_attach_topic`, `loom_detach_topic` |

## Development

```sh
docker compose up -d database        # just the database
cd backend && cargo run              # needs .env with DB_HOST=localhost
cd frontend && npm run dev           # proxies /api (and /mcp) to :8080
```

```sh
cd backend && cargo test             # needs a live DATABASE_URL
cd frontend && npm run check && npm test
```

See `CLAUDE.md` for conventions, domain model, and repo layout.

## License

[AGPL-3.0](LICENSE)
