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
