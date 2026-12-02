---
name: cozyclay-previs
description: "Use when blocking a CozyClay scene in the browser or over the terminal: place cast and set, pose figures, frame cameras, author cuts, capture frames, and export AI-video reference. Covers install, the stage → pose → shoot loop, cclay live, and common failures."
---

# CozyClay browser previs

CozyClay is open-source previs in a Chromium tab. You block the place, pose the cast, put the camera on it, then export a reference the video model follows. Needs **Node.js 22.19+** and a Chromium browser (Chrome, Edge, Brave, Arc). No GPU, Python, or model download.

Canonical agent install notes live in the repo at `INSTALL_FOR_AGENTS.md`. Terminal control detail: `docs/agent-cli.md`. Studio modes: Stage (1) → Pose (2) → Camera (3) → Motion (4).

## Install and start

Prefer the npm package. Do not clone unless you are changing source.

```sh
npx -y cozyclay --no-star
```

Ready when it prints `CozyClay is running at http://127.0.0.1:5180/app/`. Background the process. Use `--no-open` when there is no display; `--port 5200` when 5180 is taken; `--no-star` so exit never asks an agent to star the repo.

Permanent install: `npm install -g cozyclay` then `cclay` / `cozyclay`. `cclay update --check` reports updates without installing.

From a source checkout: `npm install` then `npm run dev` (same URL). Contribution rules are in `AGENTS.md`.

Tell the user the URL. **Assets › Characters** adds cast; the bottom timeline holds shots. `Cmd/Ctrl+B` opens the Agent panel (optional ChatGPT / API-key providers).

## Core loop: stage, pose, shoot

Work in film-crew order. Prefer film vocabulary over raw coordinates when a tool offers it.

1. **Stage** — place characters and props (metres: `x` right, `z` toward the default camera, `y` height; yaw in degrees).
2. **Pose** — adjust the body (IK in Pose mode in the UI; through agents use motion / pose tools on **rig** characters only).
3. **Shoot** — frame with size / view / level / side; key camera moves; cut on the timeline.
4. **Verify** — read a **capture** PNG (shot camera), never a browser screenshot.
5. **Export** — hand the take to the video model (storyboard / video / AI reference from File › Export).

### Characters

- Default add is a **rig** figure (`x-bot-tpose`), drawn as the cube figure in Studio (block figure if `COZYCLAY_FIGURE=block`).
- Capsule stand-ins: `model: "proxy-figure"` with posture `stand` | `sit` | `lie`. They block and frame, but motion / IK / pose compile refuse with `TARGET_NOT_READY`.
- Address cast by letter (`"A"`), slot (`"2"`), or id (`"char-a"`).

### Cameras and cuts

- Frame by intent: size (e.g. wide shot, medium, close-up), view (front / profile / …), level (hip, eye, knee), side.
- First framing on an empty timeline creates a shot spanning the timeline with one camera key.
- To move the camera inside a shot, key another frame (UI Camera mode, or live `cmd` / MCP `mark_camera_move` / studio commands). Keep action-line side consistent across a cut.
- Read framing back as film vocabulary (`describe_shot` / `cclay live` inspect), then `render_prompt` when you need an image/video prompt that matches the geometry.

## Drive from a coding agent shell (`cclay live`)

Use when the studio from install is already running and a browser tab is open on its URL. The tab is the editor.

```sh
npx -y cozyclay live status --wait          # gate: wait for an editor tab
npx -y cozyclay live inspect --scope scene  # read before you edit
npx -y cozyclay live arrange-objects --op '{"op":"create","source":{"kind":"cube"},"name":"Side box","position":{"relativeTo":"char-a","basis":"subject","side":"left","gapM":1.4,"support":"floor"}}'
npx -y cozyclay live frame-shot --subject char-a --size "wide shot" --view front --level hip
npx -y cozyclay live capture --framing --out /tmp/cozyclay/shot.png
```

Loop: **status → inspect → act (receipt) → capture / verify → undo**. Receipt verbs include `arrange-objects`, `arrange-characters`, `frame-shot`, `patch`, `operate`, `undo`. `undo --receipt <id>` reverses one apply. Output is one JSON object per command.

Exit codes: `0` ok, `1` editor/receipt error, `2` usage, `3` no hub, `4` workspace, `5` timeout / `UNCERTAIN_APPLY`, `6` stale scene or busy target.

On `UNCERTAIN_APPLY`, inspect before retrying — do not repeat the edit blindly. `--out` does not create folders; `mkdir -p` first. Large JSON args: `--args-file` or `--args -`, never oversized CLI argv.

## Motion (when the user asks)

- **Agent panel** body motion uses the Studio `motion` tool (writer model + deterministic engine). Needs a model sign-in. Can take minutes.
- **MCP / `cclay live`** still use the older compile path: write a motion spec, `motion.compile` via `studio_run`, read QA. Guide: `docs/motion3-agent-guide.md`. Capsule figures refuse it.
- Env switches (process that starts Studio): `COZYCLAY_MOTION_ENGINE=old`, `COZYCLAY_FIGURE=block`, `COZYCLAY_MOTION_OFF`, etc. — see `INSTALL_FOR_AGENTS.md`.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| `port 5180 is taken` | Open that studio, or `--port 5200` |
| `live status` → `"editors":[]` / `NO_EDITOR` | Open or reload the studio URL; match `COZYCLAY_LIVE_PORT` |
| Blank page / WebGL error | Use Chromium; turn hardware acceleration on |
| Tab frozen | Reload; project autosaves in the browser |
| MCP edits do nothing in the viewport | One hub per port — see the `cozyclay-mcp` skill |

Privacy: official npm package sends anonymous usage counts, never project content. Opt out: `cclay telemetry off`, or `COZYCLAY_TELEMETRY=0` / `DO_NOT_TRACK=1`. Details: https://cozyclay.org/privacy/ and `docs/privacy.md`.
