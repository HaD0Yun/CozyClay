# The launch look everywhere (lane looks)

The JS original is `src/lowvis/studio/figure.js`: a Studio is launched with one figure look (`COZYCLAY_FIGURE`; nothing
names `cube`, `block` the block look) and draws every rig character (`x-bot-tpose`) in it, at that look's body
(`lookBody()`: 0.943 for `cube`, 1 for every other look). The kernel port of the look and its body is cc-view
`scene/figure.rs`; this lane makes every drawing path read it.

## Where the look comes from

| host | how it gets the look |
|---|---|
| a process (`cozykernel`: video, frames, serve) | its environment, `COZYCLAY_FIGURE` / `COZYCLAY_MOTION_ENGINE` (figure.rs `launched`) |
| the page's view session | `view-shadow.js` sends `view.launch` with `src/kernel/bind/launch.js` `launchValues()` before `view.open` |
| the page's export and capture module | `src/kernel/bind/export.js` `loadExport` sends the same `view.launch` when it loads the module |

`launch.js` imports only `figure.js`, so a page that loads `export.js` alone (a tool's blank page) loads nothing else.
`export.js` imports the viewport glue statically, so a built page holds one module instance for the view and exports.

## What reads the launched look's body

figure.js `bodyScale(character)` sizes a rig character by the launched look's body. In the kernel these now read
figure.rs `launched()` instead of the cube look's fixed 0.943:
- cc-view `camera/framing.rs` `launched_look_body` (framing, shot rigs: `camera/stage_canvas_rigs.rs carried_over`),
- cc-view `handles/stage_gizmo.rs` `body_scale` (the character gizmo).

## Check tools

| tool | look |
|---|---|
| `tools/oracle/bind/video-frames.mjs` (the stills measure) | one `cozykernel serve` per look, launched with the look the plan says the JS reference was launched with; `--look` forces one |
| `tools/oracle/bind/video-range.mjs` | the plan's look as the kernel's `COZYCLAY_FIGURE`; `--look` forces one |
| `tools/oracle/bind/export-frames.mjs` | the plan's look as the page's `window.__COZYCLAY_FIGURE__`, handed to the module with `view.launch` per document; `--look` forces one |

Per-model code of the JS ported as it is (rules 1, 2): the look rig `x-bot-tpose` and `BODY.cube`.
