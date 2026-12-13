# CozyClay desktop

The app opens the Studio in one window. It starts the same launcher as the browser version and renders the stage
with the Rust kernel. Projects, panels and editing tools use the same document format on both systems.

## Build and run

Use a current stable Rust toolchain and Node.js 22.19 or newer with npm. Run these commands at the repository root
on the target system. Use a standalone Node distribution for a portable bundle. The packager copies the running
Node executable and does not copy system-wide shared libraries from a package manager. When the macOS app
targets one architecture and Node contains both, only the matching architecture is included.

```sh
npm ci
npm run build:app
```

| Platform | Build tools | Output | Runtime |
|---|---|---|---|
| macOS | Xcode command line tools | `dist-app/CozyClay.app` | WKWebView, Metal |
| Windows | Visual Studio C++ build tools, Windows SDK, Rust MSVC toolchain | `dist-app/CozyClay/CozyClay.exe` | Microsoft Edge WebView2 Runtime, DirectX 12 or Vulkan |

Open the app directly. On Windows keep `WebView2Loader.dll` and `Resources` beside the executable. The macOS build
uses a local ad hoc signature. A public release still needs signing and notarization. The Windows folder is unsigned.

The build uses the checked-in WebAssembly module. After editing kernel code, regenerate it before packaging.
Install `wasm32-unknown-unknown` and the exact `wasm-bindgen-cli` version in `native/kernel/Cargo.lock` first.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version =0.2.130
npm run build:kernel-wasm
```

To repackage existing release binaries after building the page, run `node tools/app/bundle.mjs`.
Use `--app`, `--kernel` and `--out` for custom paths. Both packagers assemble a new folder before replacing the
previous build. The portable build includes Node.js, the launcher, the built editor and the pinned agent and MCP
dependencies. It runs offline without npm. The launcher starts the app executable with `serve` over pipes in
a separate process, sharing the Rust code on disk. An explicit `--kernel` bundles a separate executable instead.

For machines with Node.js 22.19 or newer, run `npm run build:app -- --system-node`. To reuse an existing build,
run `node tools/app/bundle.mjs --system-node`. The smaller app goes under `dist-app/system-node/` and leaves the
portable app in place. It looks for Node on the system path, plus `/opt/homebrew/bin` and `/usr/local/bin` on macOS.
Set `COZYCLAY_NODE_BIN` to an absolute path for a custom installation. The portable app always uses its bundled Node.

Both layouts use one compressed WebAssembly module. Studio compiles it once and gives the document and viewport
separate memory. The launcher serves the original asset URL to the web view. The optional Auto Pose inference
runtime follows the model in `public/models/`. The first authenticated Claude subscription request may
[download Claude Code](../../docs/agent-cli.md) if it is absent.
Neither is needed to edit a project. For a standalone editor without a window, see the [scene core](../kernel/README.md).

## Window and launcher

`src/shell.rs` owns the window and system web view. `src/sidecar.rs` starts `bin/cozyclay.mjs` on loopback with
`--no-open --no-star --no-update-check`. The app checks the launcher's ready message, sets a host-only credential
in the web view and accepts IPC from the Studio origin. File downloads use the system download location.

The app reserves one origin so that reopening the app finds the same web storage. If the saved port is busy,
close the other instance or free the port and reopen the app. The app keeps `studio-port` and `window.json`
under `~/Library/Application Support/org.cozyclay.app` on macOS and `%LOCALAPPDATA%\org.cozyclay.app` on Windows.
The Windows WebView2 profile lives in that folder too. The live hub uses a separate port unless `COZYCLAY_LIVE_PORT`
is set. `COZYCLAY_KERNEL_BIN` overrides the packaged kernel.

The `--sidecar-guard` child watches a pipe from the window process. When the pipe closes it stops the launcher
and its children. macOS uses a process group and Windows uses a job object with kill-on-close.

## Rendering and export

The native stage is on by default. `src/kernel/app-stage.js` forwards document changes, input and stored assets
to a second viewport session. The page keeps its session for immediate reads and thumbnails. The render thread
in `src/shell/stage.rs` applies commands in order and presents the latest state of a batch. Pointer events stay
with the page. Right drag looks around and Alt plus left drag orbits.

While steering the editor camera on a high-density display, the native renderer targets 1.44 million pixels
for the 3D image, with a minimum of one pixel per logical pixel. It draws the full image again on release or
focus loss. Overlays, picking, pose edits, shot recordings and exports keep their full resolution.

When the input handler confirms a held camera move, the stage keeps the scene at the current frame. It updates
its camera and rebuilds the editor handles, labels and crop for every draw. Releasing the button, sending other
input, resizing or changing an asset discards the retained scene. The renderer owns the reusable pipelines,
samplers and render targets for its device. A target stays out of the pool while a picture still uses it.

If native rendering fails, the page resumes drawing its canvas. Set `COZYCLAY_APP_STAGE=web` before starting the
app to use this path from launch. The canvas path needs WebGPU in the system web view.

The File menu uses `src/kernel/app-pictures.js` for captures and export. The kernel draws stills and video frames
on both platforms. During a native video export it submits the next frame while the previous one is still in
flight. It prepares the project once and reuses two GPU readback buffers. A dedicated thread hashes and
encodes the images in timeline order, passing each pixel buffer back for reuse. The two stages overlap,
so the reported draw and encode times can add up to more than the elapsed time.
The app encodes H.264 with VideoToolbox on macOS and Media Foundation on Windows. Windows
loads the media libraries at export time, so an edition without the Media Feature Pack can still open the Studio.
Decorated video and a refused native export use the page path, which needs WebGPU and a WebCodecs H.264 encoder.
The export waits for active imports. The stage shares a snapshot of the models and decoded pictures with the
export worker, so replacing or deleting a file during export cannot change later frames. No separate browser
window opens.

| Request | Purpose |
|---|---|
| `app.info` | App and Studio versions, capabilities and web view GPU status |
| `stage.hello` | Availability and adapter details |
| `stage.calls` | Ordered viewport requests and asset transfers |
| `stage.show` | Stage bounds in physical pixels, or `null` to hide |
| `stage.times` | Drawn frames, timing statistics and message sizes, with optional reset |
| `native.info` | Native export device and encoder |
| `native.still` | One PNG and its capture record |
| `native.video` | MP4 and encoding details on macOS and Windows |

The page sends JSON `{ id, method, params }` via `src/kernel/app-host.js`. The shell calls
`window.__cozyclayAppAnswer(id, ok, value)` with the answer or error. Only the command-line `--native` entry point
can write a picture or video to a path supplied in a request file.

## Checks

Run `node test/verify-app-package.mjs` for replacement and licence checks. Append the path to `dist-app/CozyClay.app`
or `dist-app/CozyClay` to check an assembled package. Run the Rust tests with
`cargo test --locked --manifest-path native/app/Cargo.toml --all-targets`.

`stage.times` reports milliseconds for building the draw list (`list`), submitting (`submit`) and waiting for
a surface (`acquire`). The `total` field excludes that wait and `wall` includes it. These measure the render
thread, so they do not include the whole time from input to display. `scaled` counts reduced-resolution frames
in the timing sample and `lastScaled` describes the most recent one. `overlayBytes` counts the bytes uploaded for
editor overlays in the sample. The stage uploads the rectangle containing their full-resolution pixels and
skips the upload when no overlay is visible. Send `{ "reset": true }` to clear the sample after reading it.

To time camera input on a machine with a display, run the following from the repository root.
Omit `--right-drag` to measure orbit. Add `--ruler` to pick two points and include the measurement labels.
The first 20 frames warm up the renderer.

```sh
cargo run --release --locked --manifest-path native/app/Cargo.toml --example stage-window -- native/kernel/fixtures/01-sit-walk.cclayproject --right-drag
```

## Dependency notices

`tools/app/notices.mjs` reads the locked Cargo graphs for the target system and writes
`Resources/THIRD_PARTY_NOTICES.txt` with versions, source links and licence texts. The Studio ships its own
`THIRD_PARTY_NOTICES.md`. The desktop allowance for `MPL-2.0` covers only `option-ext 0.2.0` on macOS.
That bundle includes the unmodified crate under `Resources/sources/option-ext-0.2.0`. Both platforms include
the `Unicode-3.0` notices for the URL and internationalization dependencies.
