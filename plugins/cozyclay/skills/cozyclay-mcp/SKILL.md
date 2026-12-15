---
name: cozyclay-mcp
description: Connect an external MCP client to a local CozyClay scene, edit its source with revision checks and inspect the running preview.
---

# Connect one trusted scene

Use a build whose `cclay scene --help` lists `config` and `mcp`. From a checkout, use `npm ci` and `npm run build:scene`, then substitute `node bin/scene/cli.mjs` for `cclay scene`. The preview runs JavaScript. Connect only files and tools the user trusts.

1. Work from the project directory. Select the existing `scene/content.js`, or create it with `cclay scene init` for a new project. Supply the same `--file PATH` and `--port PORT` on all commands when using custom values.
2. Start `cclay scene serve` and open its printed URL in the user's preview. The plugin's bundled configuration runs `cclay scene mcp` for the default file in that directory on port 5196.
3. If the client starts elsewhere or needs a different file, use the entry from `cclay scene config` instead. It includes absolute paths. Use `config --serve` when the client should start the server itself. Avoid running two servers on the same port.
4. Call `scene_read` for the source and revision. Check `scene_status` for a connected editor with the source scene selected. An offline save can succeed even when no preview is open.

## Edit and verify

- Use `scene_edit` with the latest `revision` and one unique `find` and `replace` pair, or a list of disjoint pairs under `edits`. Use `scene_write` for a full replacement with `source` and `revision`. On conflict, read the file again and keep the user's changes.
- Use `scene_read` with `find` and `context` for excerpts. Use `scene_status` with `inspect` to sample named objects at specific `frames`. A path such as `root/part` selects a child.
- Use `scene_capture` for one `frame` or a sheet of up to eight `frames`. If review fails, check the current revision and preview status before retrying an edit. Report any unverified frames.
