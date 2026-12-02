---
name: cozyclay-mcp
description: "Use when driving CozyClay from a coding agent over MCP or when wiring npx -y cozyclay mcp into Claude Code, Codex, Cursor, or any MCP client. Covers tool catalog, live vs memory mode, one-hub-per-port, cclay live as a controller, and troubleshooting."
---

# Drive CozyClay over MCP

The CozyClay MCP server lets an assistant block a scene, place the camera, compile motion (old engine), and read the shot as film vocabulary — then turn it into an AI image/video prompt.

Start command (also what this plugin’s `.mcp.json` runs):

```sh
npx -y cozyclay mcp
```

From a source tree you can also run `node mcp/server.mjs` (after `cd mcp && npm install`). Full tool list and protocol: `mcp/README.md`, wire rules in `mcp/LIVE-PROTOCOL.md`. Agent install overview: `INSTALL_FOR_AGENTS.md`.

## Client config

Any MCP client:

```json
{
  "mcpServers": {
    "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] }
  }
}
```

Claude Code one-liner: `claude mcp add cozyclay -- npx -y cozyclay mcp`.

First start installs the MCP SDK once (~95 packages). Prefer the plugin marketplace install so skills and this server land together.

Optional HTTP: `node mcp/server.mjs --http 5183` → Streamable HTTP at `http://127.0.0.1:5183/mcp`.

## Live editor vs memory

One tool catalog, two modes:

- **Editor tab connected** — mutations move the visible viewport. `live_status` reports the tab. Tools that **require** a tab: `capture_frame`, `apply_batch`, `import_mesh`, `studio_commands`, `studio_run`.
- **No editor** — scene, camera, prompt, sculpt, and project-file tools run in memory (no browser/GPU). The require-a-tab tools return explicit connected-editor errors.

Default live hub: `ws://127.0.0.1:5184/live`. Override with `COZYCLAY_LIVE_PORT` or `--live-port`. The Studio must use the **same** port so its tab connects.

### One hub per port (critical)

`cozyclay` (the studio) and `cozyclay mcp` each try to **host** the live hub on 5184. The second binder silently loses the port:

- MCP second → memory-only; editor does not move.
- Studio second → Agent panel has no hub.

To run both, give each a different `COZYCLAY_LIVE_PORT`. To drive an already-running studio from a shell **without** hosting a hub, use `cclay live` (controller role over the hub’s endpoint file).

## Tool map (what to call)

Read first: `live_status`, `describe_scene`, `describe_shot`.

Cast / set: `add_character`, `place_character`, `remove_character`, `focus_character`, `place_object`, `update_object`, `remove_object`, `group_objects`, `import_mesh` (path to GLB/OBJ/FBX; needs editor), `sculpt_object` / `compare_sculpt` (image→clay; works without editor).

Camera: `set_camera`, `frame_shot` (intent: size, view, level, side), `mark_camera_move`, `describe_camera_move`, `capture_frame`.

Project / scenes: `add_scene`, `switch_scene`, `open_project`, `save_project` (only direct-child `.cclayproject` under `COZYCLAY_PROJECT_ROOT`; symlink-safe; `overwrite: true` to replace).

Prompt: `render_prompt`.

Batch: `apply_batch` (≤100 object mutations, one undo).

Motion (old engine via MCP): `studio_run` with `motion.compile` / sample / qa. Spec format: `docs/motion3-agent-guide.md`. Capsule `proxy-figure` targets refuse with `TARGET_NOT_READY`.

Coordinates: metres (`x` right, `z` toward default camera, `y` up). Yaw degrees. Characters by letter, slot, or id.

## Working pattern

1. Ensure studio is up (`npx -y cozyclay --no-star`) and a Chromium tab is on `/app/`, **or** accept memory-only for planning tools.
2. Confirm hub ownership (do not start a second hub on the same port).
3. `live_status` → if you need viewport edits, wait until an editor is listed.
4. `describe_scene` / `describe_shot` before mutating.
5. One coherent change (place cast, then frame, then capture). Prefer `frame_shot` over inventing camera coordinates.
6. `capture_frame` (or `cclay live capture --framing`) and **read the image**.
7. `render_prompt` when handing off to an image/video model.
8. `save_project` when the user wants a `.cclayproject` round-trip into the Studio UI.

### Shell alternative (same hub)

```sh
npx -y cozyclay live status --wait
npx -y cozyclay live tool describe_shot
npx -y cozyclay live cmd place_object --args-file object.json
npx -y cozyclay live capture --framing --out /tmp/shot.png
```

`cclay live` is a terminal front end over the same hub/commands as MCP — not a parallel surface. Prefer it when you already own a shell and the studio hosts the hub.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| Tools exist but viewport never moves | Another process owns 5184; set distinct `COZYCLAY_LIVE_PORT` or stop the other host |
| `capture_frame` / `studio_run` errors about no editor | Open/reload studio URL on the matching live port |
| `TARGET_NOT_READY` | Target is a capsule figure; add a rig character for motion/pose |
| Project open/save rejected | Path must be a direct child `.cclayproject` under the project root; no symlink escapes |
| First MCP start is slow | SDK install once; wait, then retry |
| Agent panel dead while MCP works | Studio lost the hub port to MCP — split ports or use only `cclay live` against the studio-owned hub |

Do not put API keys on a logged command line. Studio Agent panel keys (optional) go in `~/.config/cozyclay/providers.json` mode `0600` — see `docs/agent-cli.md#models-and-providers`.
