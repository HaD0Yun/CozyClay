# CozyClay scene kernel

The standalone core edits `.cclayproject` files locally. It runs as a single executable or a WebAssembly module
with no imports. It has no window, renderer, pose solver, motion generator or model client. A script can set
positions and timing, attach objects, place people, animate a camera, cut between shots and measure the result.
Existing projects keep their saved takes. Studio can still edit them and generate new ones.

## Build

Run these commands at the repository root with a stable Rust toolchain. The build scripts use Node.js and Cargo.
The native executable runs on its own. Override the output directory with `CARGO_TARGET_DIR`.

| Command | Output under `native/kernel/target` | Purpose |
| --- | --- | --- |
| `npm run build:core` | `compact/cozykernel` or `compact/cozykernel.exe` | Script authoring, measurements and the JSON protocol |
| `npm run build:core:wasm` | `wasm32-unknown-unknown/compact/cc_wasm.wasm` | The editing core in a web page or worker |
| `npm run build:kernel` | `release/cozykernel` or `release/cozykernel.exe` | Full CLI with motion tools and rendering |
| `npm run build:kernel-wasm` | Updates the checked-in files in `src/kernel` | Full Studio and viewport |

Install `wasm32-unknown-unknown` with `rustup target add wasm32-unknown-unknown` for web builds.
The [desktop guide](../app/README.md) lists the binding generator version for the full Studio.
The compact build uses `--no-default-features`. A direct Cargo build also works without Node or npm.

```sh
cargo build --locked --profile compact --manifest-path native/kernel/Cargo.toml -p cc-cli --no-default-features
```

## Author a ten-second scene

With `cozykernel` on your path, run the commands below from the repository root. The [scene script](examples/platform.script)
moves a loaded cart, seats a character on a bench and cuts to a second camera after five seconds.
Change the positions or frame numbers in the script and run it again. Open the saved project in Studio.

```sh
cozykernel eval native/kernel/examples/platform.script --frames 240 --out platform.cclayproject
cozykernel measure platform.cclayproject --frames 0,96,120,239
```

`eval -` reads a script from standard input, so an editor or another program can supply the entire scene.
A new project defaults to `--form box`. Set its length with `--frames` at 24 fps. Use `--doc` to edit an existing project.
A rejected script exits with code 1 and leaves the output file untouched.

For rigged characters, the [counter script](examples/counter.script) stages two actors, slides a parcel between
them and sets the timing of three shots. It leaves both actors available for the user's own poses or recorded takes.

```sh
cozykernel eval native/kernel/examples/counter.script --form human --frames 240 --out counter.cclayproject
cozykernel summary counter.cclayproject
```

For multiple edits, keep `cozykernel serve` open and send one JSON request per line. Start with `new` or `open`,
then use `eval`, `inspect`, `patch`, `measure`, `tx` and `doc`. The caller owns how a requested motion is made.
The compact build returns `UNSUPPORTED` on Studio-only calls such as `motion`, `pose` and `render`.
See the [scene protocol](CONTRACT.md) and [human projects](CONTRACT-HUMAN.md) for script syntax and operations.
The web module exposes `cc_alloc`, `cc_handle` and `cc_free` with the [same byte interface](crates/cc-wasm/src/lib.rs).
