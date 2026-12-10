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
