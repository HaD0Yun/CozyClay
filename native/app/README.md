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
- A part's answer is JSON text. An answer that is an object with only an `error` text is sent as a refusal
  (`ok` false, the text as `value`); a method no part knows, or an answer that is not JSON, is refused too.
- `native.*` runs on a worker thread of its own (it may take long); `stage.*` and `app.*` on the window's thread.
- `app.info` answers `{ appVersion, studioVersion, capabilities, webgpu, nativeStage }`: `webgpu` is the web view's
  own answer, which the page reports once loaded (`navigatorGpu`, whether `requestAdapter()` gave an adapter, and
  the adapter's info), `nativeStage` whether `native_stage::Stage::attach` made a stage.

## Window and launcher (shell, sidecar)

The window holds the system's own web view (WKWebView on macOS), with the usual menus: Quit, the edit items text
fields need (undo, redo, cut, copy, paste, select all), full screen, and the window items. Its place and size are
remembered in `~/Library/Application Support/org.cozyclay.app/window.json`.

The page comes from the Studio's own launcher, which the app starts as a child (`bin/cozyclay.mjs --no-open
--no-star --no-update-check --port <n>`, `COZYCLAY_DESKTOP=1` for its ready line, `COZYCLAY_HOST_SECRET_FILE` so that
its server answers only this app; bin/host-contract.mjs, bin/host-secret.mjs). There is no address for the user to
type and no browser opens, but there is a socket: the window talks to the launcher over loopback (127.0.0.1) inside
this machine, and every request of the page carries the host secret as a cookie. The port is one the system chose
the first time and is asked for again on later starts, because the page keeps its projects in storage that belongs
to one origin; when it is taken, the system chooses another. When `COZYCLAY_LIVE_PORT` is not set the app gives the
launcher's live hub a port the system chooses, and when `COZYCLAY_KERNEL_BIN` is not set it names the kernel binary
inside the bundle; the rest of the environment, `COZYCLAY_CONFIG_DIR` included, passes through as it is.

The launcher runs under a guard (this binary with `--sidecar-guard`) that holds it as the leader of a process group
and watches a pipe from the app: when the app ends, closed or killed, the pipe closes and the guard stops the whole
group (the launcher and what it started), first with SIGTERM, then SIGKILL. The Node program is the one in the
bundle (`Contents/Resources/runtime/node`) when there is one, else `node` on the PATH.

## The macOS bundle

`node tools/app/bundle-mac.mjs` (after `npm run build` and the release builds of `native/app` and `cc-cli`) makes
`dist-app/CozyClay.app`: the app binary, what the npm package ships (npm's own file list) with the built `dist`, the
production `node_modules`, a copy of the Node program that ran the script, the kernel binary `cozykernel`, an icon
made from `public/icons/icon-512.png`, `Info.plist` (id `org.cozyclay.app`), signed ad hoc.

## Native pictures

`src/native_pictures.rs` answers `native.*` on one thread of its own, which keeps the GPU device (Metal on macOS)
for the app's life. The page side is `src/kernel/app-pictures.js`; `inApp()` decides, and a refusal sends the page
back to its own path with the reason in the console, so an export never fails because of the app.

- `native.info`: the device and the encoder.
- `native.still`: `{ document, request, launch, overlays }`: one colour still as the page's capture draws it
  (`request` is the capture request of `src/kernel/capture-kernel.js`); answers `{ png, width, height, record }`.
  Used by the page's shot frame pictures (App.jsx `captureShotFramePng`).
- `native.video`: `{ document, startFrame, endFrame, fps, width, height, view, shotId, toon, launch, overlays }`:
  the Export menu video (App.jsx `runKernelShotExport`); answers what the page's encoder answers, with the MP4 as
  `mp4` (base64). The page keeps its own path when its frames carry a decoration (a review burn-in).
- `document` is the project document as the project file writes it; `launch` and `overlays` are the launch look and
  the overlay settings the page draws with.
- The answer of `handle` is JSON text `{ "ok": true, "value": ... }` or `{ "ok": false, "value": "<why>" }`: the two
  last arguments of `window.__cozyclayAppAnswer`.
- The frames are drawn by the same Rust as the page's (cc-viewport export.rs and capture.rs, cc-gpu); the video is
  encoded by the system's H.264 encoder (set as the page's WebCodecs encoder is set) and written by the
  kernel's MP4 muxer (cc-gpu mp4.rs). No outside encoder program is needed; without the system encoder (not macOS)
  the page's path is used.
- `cozyclay-app --native <request file>...` answers request files with no window (a `file` in the params writes the
  picture or video there; the page cannot name files). The unit test `native_requests` does the same from a test
  binary (`NATIVE_REQUESTS`).

## Outside crates

Each outside crate of this package is listed here with its licence (permissive licences only).

| crate | licence | used for |
|---|---|---|
| raw-window-handle | MIT OR Apache-2.0 OR Zlib | the window handle the native stage draws on |
| tao | Apache-2.0 | the window and its events (shell) |
| wry | Apache-2.0 OR MIT | the system's own web view in the window (shell) |
| muda | Apache-2.0 OR MIT | the menu bar (shell) |
| serde_json | MIT OR Apache-2.0 | the messages and the launcher's ready line as JSON (shell, sidecar) |
| libc | MIT OR Apache-2.0 | stopping the launcher's process group (sidecar) |
| wgpu | MIT OR Apache-2.0 | native stage: the surface of the window (the version the kernel's cc-gpu takes) |
| winit (development only) | Apache-2.0 | native stage: the window of `examples/stage-window.rs` |

Crates that tao and wry bring in under a licence outside MIT, Apache-2.0, BSD, Zlib and ISC (not used directly):

| crate | licence | brought in by |
|---|---|---|
| option-ext | MPL-2.0 | wry > dirs > dirs-sys |
| icu_*, idna's Unicode data (litemap, tinystr, writeable, yoke, zerofrom, zerotrie, zerovec, potential_utf) | Unicode-3.0 | tao and wry > url > idna |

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
