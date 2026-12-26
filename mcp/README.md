# CozyClay scene tools

The server speaks MCP over standard input and output. It edits one trusted JavaScript module. Start with the [setup guide](../INSTALL_FOR_AGENTS.md). The stdio process uses Node built-ins. Only the tests need the SDK.

`cclay mcp` serves the tools together with the editor for the scene. It opens no port and writes nothing until the first save, shares the editor of a `cclay scene serve` that already shows the same file, and takes a free port when another scene has the asked one. `cclay scene config --serve` prints the same as client settings with absolute paths. `cclay scene mcp` without `--serve` only connects to a running preview. Always supply the same `--file` and `--port`.

| Tool | Purpose |
| --- | --- |
| `scene_read` | Read source and revision, or restrict output with `find` and `context`. Returns the starter while no file is saved. |
| `scene_edit` | Apply a unique `find` and `replace` pair or an array of non-overlapping `edits` to the same revision. |
| `scene_write` | Replace the whole module using `revision` and `source`. |
| `scene_status` | Read the active preview state, or pass `inspect` and optional `frames` for geometry measurements. A connected status or edit receipt can return the same successful state without another editor round trip. |
| `scene_control` | Operate the open editor in ordered `steps`: shots, camera rails and keys, objects, lights, playhead and undo. |
| `scene_export` | Export the whole timeline or one shot through its camera as an MP4. |
| `scene_capture` | Read a JPEG of the playhead, a specific `frame` or a sheet of `frames`. |

Keep the scene ID and each root's `userData.cozyId` stable across saves. Use `group({ id, name })` for new editable groups. Give each clone its own key. A name like `ship/bow` selects a descendant. Frame numbers use the editor timeline at 24 fps. Inspect a few frames around cut boundaries, then capture representative shots. A bounding box cannot establish whether something is occluded.

The [file and preview protocol](LIVE-PROTOCOL.md) explains revision conflicts and failures. The [scene reference](../scene/README.md) covers editor controls, source hooks and performance.
