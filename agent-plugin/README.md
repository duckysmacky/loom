# Loom plugin for Claude, Codex and Antigravity

Connect your agent to your self-hosted Loom graph of projects, studies and ideas: read it, plan learning paths, create and update nodes, and log progress.

This plugin connects your agent to a self-hosted [Loom](https://github.com/duckysmacky/loom)
instance. It includes:

- **the `loom` MCP server config**: `<your Loom URL>/mcp`, signed in through Loom's own OAuth
  consent page. There's no token to paste.
- **the `loom` skill**: Loom's domain model, the tool set, and recipes such as building a
  complete learning path in one call.

The instance must have its MCP server switched on (`MCP_ENABLED=true` and `PUBLIC_URL`). See
the main README's **MCP server** section.

## Install

Replace `https://loom.example.com` with your instance URL.

### Claude app (desktop and web)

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

### Claude Code

```sh
claude plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace
claude plugin install loom@duckysmacky --config loom_url=https://loom.example.com
```

Then start a new session, run `/mcp`, pick `loom` and authenticate in the
browser.

### Codex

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

### ChatGPT desktop app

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

### Antigravity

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

### Other agents

```sh
npx skills add duckysmacky/loom --skill loom
```

This installs only the skill. Configure a Streamable HTTP MCP connection to
`https://loom.example.com/mcp` separately, then authenticate through OAuth or
a personal access token. Add `--global` to install the skill for all projects.

## Contents

```
agent-plugin/
├── .claude-plugin/plugin.json      # manifest: MCP server + Loom URL prompt
├── .codex-plugin/plugin.json       # Codex manifest: shared skill + MCP config
├── codex.mcp.json                  # set your instance URL after installing
└── skills/loom/
    ├── SKILL.md                    # how to work with Loom
    └── references/setup.md         # connecting & troubleshooting
```
