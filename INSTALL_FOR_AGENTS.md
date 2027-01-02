# Connect a coding agent to CozyClay

You are an AI agent, and a user asked you to install or use CozyClay. A CozyClay scene is one Three.js module, normally `scene/content.js` in the user's project. You edit the file, and the user watches each save in an editor in the browser. The module is executable JavaScript, so only connect files and tools the user trusts.

You need Node.js 22.19 or newer and a Chromium browser (Chrome, Edge, Brave or Arc).

## Connect

Pick the line for the client. No separate install is needed.

| Client | Command |
| --- | --- |
| Claude Code, with skills | `claude plugin marketplace add HaD0Yun/CozyClay` then `claude plugin install cozyclay@cozyclay` |
| Codex, with skills | `codex plugin marketplace add HaD0Yun/CozyClay` then `codex plugin add cozyclay@cozyclay` |
| Claude Code, tools only | `claude mcp add cozyclay -- npx -y cozyclay@4 mcp` |
| Codex, tools only | `codex mcp add cozyclay -- npx -y cozyclay@4 mcp` |

For any other MCP client, add this entry. Clients that do not start in the project directory need the absolute path of the scene.

```json
{
  "mcpServers": {
    "cozyclay": {
      "command": "npx",
      "args": ["-y", "cozyclay@4", "mcp", "--file", "/absolute/path/to/scene/content.js"]
    }
  }
}
```

Restart the client after a change to its settings.

The server writes nothing and opens no port until you save a scene. `scene_read` returns the starter while there is no file, and the first `scene_edit` or `scene_write` creates it. From then on `scene_status` returns the editor's `url`. Give it to the user or open it, normally <http://127.0.0.1:5196/scene/>. If another project already uses that port, this scene gets a free one. Captures, measurements and exports need the open editor. A connected `scene_status` or edit returns a read-your-write receipt; pass it to `scene_status` for the same successful state without another editor round trip, and use plain `scene_status` when a fresh editor state is needed. A receipt fails explicitly after the source revision changes.

## Work in small steps

1. In a new project call `scene_write` at once: it takes the body of the scene function, and its description lists what is in scope. A scene written before may call helpers that the description no longer names, such as `group`, `mat`, `light` and `skin`. They work as they did, and `cclay scene --help` describes them. Read an existing scene with `scene_read` first. Start with the important subjects, a camera and shot timing. Keep the scene ID. Give each editable root a stable `userData.cozyId` or use `group({ id, name })`. Preserve those IDs through renames, reordering and geometry changes. Give clones new IDs. For an existing unkeyed root, assign the key before changing its name.
2. Save a working scene at each meaningful step so the user can see changes. Use `scene_edit` for unique text replacements or `scene_write` for the complete source. Include the latest `revision`, of which the first eight characters are enough. Re-read on conflict.
3. Build a person or a creature out of joints, so that the user can pose it by hand. `person({ id, name, height })` returns the body's group with an empty group at every joint: `hips`, `spine`, `chest`, `neck`, `head`, and `UpperArm`, `Forearm`, `Hand`, `Thigh`, `Shin`, `Foot` with `left` or `right` in front. `skin(root, { joint: radius }, material)` grows one smooth surface along the joints of any such body, or hang your own meshes in them. Animate by turning them. A rig of your own works too when each part hangs in the one that holds it and the groups have such names. `scene_status` lists the `joints` it found, and `poseKeys` where the user changed the pose. Those keys go on top of the module's pose.
4. Check the returned preview. Use `scene_status` with `inspect` for positions, then `scene_capture` at representative frames to verify appearance, occlusion and cuts. Saving a `.cclayproject` includes the current module and the user's edits. A project with different code opens separately after approval. External edits still target the original file.
5. Report the file, preview URL and verified frames. A capture failure alone does not mean the edit failed. Inspect the current revision before retrying a write.

## Work from a terminal

`npm install -g cozyclay` provides `cclay scene` with the same operations. In a new project directory run

```sh
cclay scene init
cclay scene serve
```

Skip `init` for an existing `scene/content.js`. Open the printed URL and keep it open. `cclay scene --help` lists the commands. If it does not know `scene`, the installed release is older than 4: run `cclay update`. Use `--file PATH` and `--port PORT` on every command for another file or a second project.

## Run a checkout

Run `npm ci`, then `npm run build:scene`. `node bin/cozyclay.mjs --no-open` serves the bundled example at <http://127.0.0.1:5180/scene/>, and `node bin/scene/cli.mjs` takes the arguments of `cclay scene`. `npm run dev` watches the example during development.

## Coming from 3.x

Settings that start `npx -y cozyclay mcp` keep working and now serve the scene tools. The embedded agent, `cclay live`, the motion compiler and the automatic pose model have been retired. Use the host application's agent for conversation. The npm source subpaths `./src/*` and `./mcp/*` are no longer package entry points.

### Continue a 3.x project with an agent

A `.cclayproject` from 3.x has no scene module. It opens as it is, and nothing has to be rebuilt.

1. In a new folder, connect the MCP server as above. Save the starter once with `scene_write`: send back the source `scene_read` returned.
2. Call `scene_status` and open its `url`. This is the editor the agent sees, normally on port 5196. An editor started with a plain `npx cozyclay` in another folder is a different one.
3. The user opens a copy of the project there with File > Open.
4. `scene_status` now lists the project's `scenes`, objects, characters and cuts. Change them with `scene_control`, go to another scene with `scene.select`, and check with `scene_capture`. `scene_edit` and `scene_write` do not reach the project.
5. The user keeps the changes with File > Save.

Motion that 3.x kept only as a recipe for the retired compiler stands still. The editor says so when the project opens. `npx cozyclay@3.3.10` still plays it.
