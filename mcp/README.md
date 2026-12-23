# CozyClay scene tools

The server speaks MCP over standard input and output. It edits one trusted JavaScript module. Start with the [setup guide](../INSTALL_FOR_AGENTS.md). The stdio process uses Node built-ins. Only the tests need the SDK.

After creating or selecting a scene, `cclay scene config --serve` prints the exact settings for a client-owned preview. Use `cclay scene config` if the preview is running already. Always supply the same `--file` and `--port`. The command `cclay mcp` is an alias of `cclay scene mcp`.

| Tool | Purpose |
| --- | --- |
| `scene_read` | Read source and revision, or restrict output with `find` and `context`. |
| `scene_edit` | Apply a unique `find` and `replace` pair or an array of non-overlapping `edits` to the same revision. |
| `scene_write` | Replace the whole module using `revision` and `source`. |
| `scene_status` | Read the active preview state, or pass `inspect` and optional `frames` for geometry measurements. |
| `scene_control` | Operate the open editor in ordered `steps`: shots, camera rails and keys, objects, lights, playhead and undo. |
| `scene_export` | Export the whole timeline or one shot through its camera as an MP4. |
| `scene_capture` | Read a JPEG of the playhead, a specific `frame` or a sheet of `frames`. |

Keep the scene ID and each root's `userData.cozyId` stable across saves. Use `group({ id, name })` for new editable groups. Give each clone its own key. A name like `ship/bow` selects a descendant. Frame numbers use the editor timeline at 24 fps. Inspect a few frames around cut boundaries, then capture representative shots. A bounding box cannot establish whether something is occluded.

The [file and preview protocol](LIVE-PROTOCOL.md) explains revision conflicts and failures. The [scene reference](../scene/README.md) covers editor controls, source hooks and performance.
