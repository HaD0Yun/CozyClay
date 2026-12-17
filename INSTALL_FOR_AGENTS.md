# Connect an external editor to CozyClay

Use a working directory chosen by the user. A scene is executable JavaScript. Only connect trusted files and tools. Keep one source file per scene and choose different ports for simultaneous previews.

## Run this checkout

Use Node.js 22.19 or later. From the repository root run `npm ci`, then `npm run build:scene`. Launch the bundled example with `node bin/cozyclay.mjs --no-open`. Open [the local editor](http://127.0.0.1:5180/scene/). The local development command `npm run dev` watches the same example.

For a new scene, use `node bin/scene/cli.mjs init --file PATH` with a new trusted file. Keep the example intact. Pass the same `--file PATH` to every subsequent command. Relative paths are resolved against the working directory.

## Use a built package

The main package provides `cclay scene`. The independent package provides `cclay-scene`. Both take the same arguments as `node bin/scene/cli.mjs`. Check `cclay scene --help` before editing if the user may have a previous release.

In a fresh project directory with the new package installed, run

```sh
cclay scene init
cclay scene serve
```

Skip `init` for an existing `scene/content.js`. Open the URL printed by the server, normally [the preview](http://127.0.0.1:5196/scene/). Keep it open to inspect geometry and capture frames. The server watches saves from any editor.

## Connect a client

Run `cclay scene config` with the same file and port. Merge the generated `mcpServers` entry into the client's configuration. To let the client own the server, use `config --serve` in place of a separate `serve` process. The generated command includes absolute paths. Regenerate it after moving the scene or installation.

## Work in small steps

1. Read `scene_status` and `scene_read`. Start with the important subjects, a camera and shot timing. Keep the scene ID. Give each editable root a stable `userData.cozyId` or use `group({ id, name })`. Preserve those IDs through renames, reordering and geometry changes. Give clones new IDs. For an existing unkeyed root, assign the key before changing its name.
2. Save a working scene at each meaningful step so the user can see changes. Use `scene_edit` for unique text replacements or `scene_write` for the complete source. Include the latest `revision`. Re-read on conflict.
3. Check the returned preview. Use `scene_status` with `inspect` for positions, then `scene_capture` at representative frames to verify appearance, occlusion and cuts. Saving a `.cclayproject` includes the current module and the user's edits. A project with different code opens separately after approval. External edits still target the original file.
4. Report the file, preview URL and verified frames. A capture failure alone does not mean the edit failed. Inspect the current revision before retrying a write.

Use the host application's agent for conversation and scene generation. The old embedded agent, `cclay live` hub, motion compiler and automatic pose model have been retired. Previous npm source subpaths `./src/*` and `./mcp/*` are no longer package entry points.
