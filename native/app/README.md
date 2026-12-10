# The CozyClay app

One window around the Studio's panels. The app starts the Studio's own launcher (`bin/cozyclay.mjs`, through the
host contract in `bin/host-contract.mjs`), shows its page in a window, and lets the kernel draw on this machine's GPU.
In a browser tab nothing of this exists and the Studio works as before.

| part | file | what it owns |
|---|---|---|
| shell | `src/shell.rs` | the window, the page in it, the messages between page and app |
| sidecar | `src/sidecar.rs` | the launcher and agent as a child process |
| native pictures | `src/native_pictures.rs` | pictures and video drawn by the kernel without the page |
| native stage | `src/native_stage.rs` | the live stage drawn by the kernel under the panels |

## Messages between page and app

The page side is `src/kernel/app-host.js`: `inApp()` and `appCall(method, params)`.

- Page to app: `{ "id": n, "method": "<part>.<name>", "params": ... }` as JSON text.
- App to page: `window.__cozyclayAppAnswer(id, ok, value)`; `value` is the answer, or the refusal's words when `ok` is false.
- `native.*` is answered by the native pictures, `stage.*` by the native stage, `app.*` by the shell.

## Outside crates

Each outside crate of this package is listed here with its licence (permissive licences only).

| crate | licence | used for |
|---|---|---|
| raw-window-handle | MIT OR Apache-2.0 OR Zlib | the window handle the native stage draws on |
| wgpu | MIT OR Apache-2.0 | native stage: the surface of the window (the version the kernel's cc-gpu takes) |
| winit (development only) | Apache-2.0 | native stage: the window of `examples/stage-window.rs` |

## Native stage

Off unless the app runs with `COZYCLAY_APP_STAGE=native`; then `Stage::attach` makes a surface on the window and the
page (src/kernel/app-stage.js, view-wasm.js, view-shadow.js) stops painting its canvas and lets the stage show through.

- A twin session: the page keeps its viewport module (WASM) for every answer it reads, and forwards, in order, every
  request text it gives the module and every stored file it hands it. The app's twin takes them through the same
  routing (`cc_viewport::route::call`, the module's own) and draws the page's own draw list
  (`cc_viewport::route::page_list`) with cc-gpu on the surface. Documents and files cross once; a frame's message is
  the page's own small request (a playhead, a pointer move).
- The picture stays on the GPU: the stage's pass reads the shown window of the colour texture (rows flipped) and the
  list's overlays (laid on a transparent layer by the page's own `compose`) into the stage rectangle.
- Pointer input stays with the page: the web view lies over the stage and takes every event.

| page to app | params | answer |
|---|---|---|
| `stage.hello` | none | `{ on, backend, name, driver }` |
| `stage.calls` | `{ items: [{ call: "<request text>" } \| { asset: { op: "model" \| "texels" \| "forget", id, kind?, image?, width?, height?, bytes?: base64 } }] }` | `{ taken, refused }` |
| `stage.show` | `{ view, rect: [x, y, width, height] \| null }` (window pixels; null hides) | `{ shown }` |
| `stage.times` | `{ reset? }` | frames drawn; list, submit and total milliseconds (mean, median, p95, max); calls and their bytes |

A refusal is answered `{ "error": words }`. For the shell: the answer text is the value's JSON; after any `stage.*`
answer the window is asked for a redraw; `resize` after `attach` and on every size change; the surface's view must lie
under the web view (attach before the web view is added, or give the stage a view of its own below it) and the web
view must be transparent.

Development: `COZYCLAY_APP_STAGE=native cargo run --release --example stage-window -- <project file>` shows a saved
project, orbits and plays it with the page's messages, and prints `stage.times`.
