---
name: cozyclay-mcp
description: Connect an external MCP client to a local CozyClay scene, edit its source with revision checks and inspect the running preview.
---

# Connect one trusted scene

The plugin's `cozyclay` server edits `scene/content.js` in the project directory and brings the editor for it. The editor runs that file as JavaScript. Connect only files and tools the user trusts.

1. Call `scene_read` for the source and revision. With no file yet it returns the starter, and the first `scene_edit` or `scene_write` with that revision creates the file.
2. After the first save, call `scene_status`. While `connected` is false, open its `url` in the user's browser or give it to the user. A save succeeds without an open editor. Captures, measurements, `scene_control` and `scene_export` need one. A connected status or edit returns a read-your-write receipt; pass it to `scene_status` for the same successful state without another editor round trip. Plain status stays fresh, and a receipt fails explicitly after the source revision changes.
3. For another file, or a client that starts elsewhere, add the entry `npx -y cozyclay@4 scene config --serve --file PATH` prints. It has absolute paths.
4. Without MCP, use the same operations as `npx -y cozyclay@4 scene --help` lists. An older global `cclay` may not know `scene`.

5. To continue a `.cclayproject` from CozyClay 3, save the starter unchanged, open the `url` from `scene_status`, and have the user open the project there with File > Open. Change it with `scene_control` (`scene.select` goes to another of its scenes) and check with `scene_capture`. `scene_edit` and `scene_write` do not reach it. The user saves it with File > Save.

## Edit and verify

- Use `scene_edit` with the latest `revision` and one unique `find` and `replace` pair, or a list of disjoint pairs under `edits`. Use `scene_write` for a full replacement with `source` and `revision`. On conflict, read the file again and keep the user's changes.
- Use `scene_read` with `find` and `context` for excerpts. Use `scene_status` with `inspect` to sample named objects at specific `frames`. A path such as `root/part` selects a child.
- Use `scene_capture` for one `frame` or a sheet of up to eight `frames`. If review fails, check the current revision and preview status before retrying an edit. Report any unverified frames.
