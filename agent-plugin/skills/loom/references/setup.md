# Connecting to Loom

The Loom MCP server is part of the Loom backend. It is **off by default**, and the person who
runs the Loom instance has to switch it on. There is one server per instance, at
`<PUBLIC_URL>/mcp`, e.g. `https://loom.example.com/mcp`.

## Server side (instance owner)

1. In the server's `.env`, set:

   ```sh
   MCP_ENABLED=true
   PUBLIC_URL=https://loom.example.com   # the public origin, no path, no trailing slash
   ```

2. Restart the stack with `docker compose up -d`.
3. Check the server. `curl -i https://loom.example.com/mcp -X POST` should answer
   `401 Unauthorized` with a `WWW-Authenticate: Bearer resource_metadata=...` header.
   - A 404 means MCP is still off, or the reverse proxy doesn't forward `/mcp`.
4. In Loom, open **Settings → Connections**. It shows the server URL and lets you create access
   tokens and see connected apps.

The project README covers the reverse-proxy (nginx) settings in full.

## Client side

Pick one of these. Replace `https://loom.example.com` with your instance URL.

- **Claude app (desktop and web): plugin.** Adds the server and this skill.
  1. Open **Customize**, then the **Plugins** tab (or **Plugins** in the sidebar).
  2. Click **Add** > **Add marketplace** > **Add from a repository** and enter
     `duckysmacky/duckysmacky-plugin-marketplace`.
  3. Open **Discover**, select `loom` from the **Duckysmacky** marketplace and click **Add**.
  4. Enter the instance URL as **Loom URL**. If Claude does not ask, open the plugin's
     settings, fill in the field and save.
  5. Open **Customize** > **Connectors**, find `loom`, click **Connect**, sign in and
     **Approve**.
- **Claude app: custom connector only.**
  1. Open **Customize** > **Connectors** > **Add** > **Add custom connector** and enter
     `https://loom.example.com/mcp`. Leave the OAuth fields empty. On Team and Enterprise
     plans an owner adds it under **Organization settings > Connectors** first.
  2. Click **Connect**, sign in to Loom and **Approve**.
  3. To get this skill too, turn on **Code execution and file creation** in
     **Settings > Capabilities**, zip the `skills/loom` folder, then open
     **Customize** > **Skills** > **Add** > **Upload skill**.
- **Claude Code: this plugin.**
  1. Run `claude plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace`.
  2. Run `claude plugin install loom@duckysmacky --config loom_url=https://loom.example.com`.
  3. In a new session, run `/mcp`, pick `loom` and authenticate.
- **Claude Code: manual setup with OAuth.**
  1. Run `claude mcp add --transport http loom https://loom.example.com/mcp`.
  2. Run `/mcp` to sign in.
- **Claude Code: manual setup with a token** (headless machines, CI).
  1. Create a token in Settings > Connections. Choose **Read & write** if the agent should edit
     (read-only tokens can only use the read tools).
  2. Run
     `claude mcp add --transport http loom https://loom.example.com/mcp --header "Authorization: Bearer loom_..."`.
- **Codex: bundled plugin.**
  1. Run `codex plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace`.
  2. Run `codex plugin add loom@duckysmacky`.
  3. Run `codex mcp add loom --url https://loom.example.com/mcp`. This overrides the plugin's
     placeholder URL and survives plugin updates.
  4. If the sign-in page did not open, run `codex mcp login loom`. Approve, then start a new
     session.
- **ChatGPT desktop app: bundled plugin.**
  1. Run `codex plugin marketplace add duckysmacky/duckysmacky-plugin-marketplace` and restart
     the app.
  2. Select **ChatGPT**, choose **Work**, open **Plugins** and install `loom` from the
     **Duckysmacky** marketplace.
  3. Open **Settings** > **MCP servers** and add a **Streamable HTTP** server named `loom` with
     URL `https://loom.example.com/mcp`. Save and restart the app.
  4. Click **Authenticate** next to `loom`, sign in and approve. Start a new chat.
- **Antigravity.**
  1. Run `agy plugin install https://github.com/duckysmacky/loom/tree/master/agent-plugin`.
     This installs only the skill.
  2. Run `agy mcp add loom https://loom.example.com/mcp`, or add
     `"loom": {"serverUrl": "https://loom.example.com/mcp"}` under `mcpServers` in
     `~/.gemini/config/mcp_config.json`.
  3. Start `agy`, run `/mcp`, select `loom`, choose **Authenticate** and approve. Paste the code
     back into the terminal if asked.
  4. For a token instead of OAuth, run
     `agy mcp add --header "Authorization: Bearer loom_..." loom https://loom.example.com/mcp`.
- **Other agents: install this skill separately.**
  1. Run `npx skills add duckysmacky/loom --skill loom` and select your agent.
     Add `--global` for all projects.
  2. Configure MCP separately; the skills installer does not connect or authenticate MCP.
- **Any other MCP client** that supports Streamable HTTP: use the same URL, with either OAuth or
  `Authorization: Bearer <token>`.

## Troubleshooting

| Symptom | Cause / fix |
| --- | --- |
| `404` on `/mcp` | `MCP_ENABLED` isn't `true`, the backend wasn't restarted, or the proxy doesn't pass `/mcp` through. |
| `403 Forbidden` on `/mcp` | The `Host` header doesn't match `PUBLIC_URL`. Set `proxy_set_header Host $host;` in the host nginx, and check `PUBLIC_URL` is the address clients actually use. |
| A write tool says "this token is read-only" | The token was created read-only. Create a Read & write token, or reconnect through OAuth. |
| `401` with a token | The token was revoked, expired or mistyped. Personal tokens start with `loom_`. OAuth tokens expire hourly and refresh automatically; if refreshing fails, reconnect. |
| Consent page says "unknown client" | The connector was registered against another instance, or the database was reset. Remove the connector and add it again. |
| "redirect_uri ... must be https" during connect | Loom only accepts https redirect URIs, or http on localhost. |
| Tools time out or hang behind a proxy | Turn off response buffering for `/mcp` (`proxy_buffering off;`) and raise `proxy_read_timeout`. |
| An app has access it shouldn't | Settings → Connections: revoke the token or disconnect the app. |
