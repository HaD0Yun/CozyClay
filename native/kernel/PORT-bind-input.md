# bind-input: the page on the kernel (events, the kernel canvas, three.js not mounted)

Lane bind-input of PORT-BIND.md. Under the page switch `COZYCLAY_KERNEL_VIEW=1` the Studio page no longer mounts the
three.js canvas or react-three-fiber: the kernel's viewport canvas stands where it stood and takes the pointer, the
viewport session (cc-view) opens on the page by itself and makes its own cameras, and the page's QA hooks are answered
from the session. With the switch off nothing changes.

```
DOM (kernel canvas: pointer capture, wheel passive false, contextmenu; window: keys, blur; pointer lock)
  -> src/kernel/view-events.js   viewEvent (typing keys left out; locked moves = last position + movementX/Y)
  -> src/kernel/view-shadow.js   view.event [frame?, resize?, event]  (cc-viewport web.rs call)
  -> cc-view page/slots/input.rs  frame | resize | blur | select | pointer, wheel, key -> Studio::input, settle
  <- { state, moves, navigating }
       canvas cursor = state.cursor; selection -> App selectHierarchy; gesture edit -> page-adapter apply (one entry)
       window.__cozyclay editorCam/activeCam/shotCam/planCam, __gizmoHandles, __characterGizmoHandles, __objectPick
  open: view.open with a state without cameras -> Studio::fresh (session.rs): editor at App.jsx's props, EditorCamSeed
        on the active character, visible view offset from the chrome; shot camera ShotRig seed, settled; plan camera
        applyPlanView; then installAll(ctx) of src/kernel/bind/index.js
```

| file | what |
|---|---|
| `crates/cc-view/src/page/slots/input.rs` | `view.event`: the page's events (table in the file), `page_start`, `pick` |
| `crates/cc-view/src/page/session.rs` | `Studio::fresh` (cameras made by the session), `resize`, `blur` (FlyControls `endGesture()` without a pointer) |
| `crates/cc-view/src/page/surface.rs` | `view.open` without cameras opens `fresh`; `view.pick` (`__objectPick`) |
| `src/kernel/view-shadow.js` | the kernel viewport: listeners, open, answers into the page, hooks, bind slots |
| `src/kernel/view-canvas.js` | the viewport canvas in App's host (`data-engine="cc-viewport"`), drawing buffer = box x dpr |
| `src/kernel/view-events.js`, `view-page.js` | DOM to events; the page read for the open (setup, chrome, state without cameras) |
| `src/App.jsx` | `KERNEL_VIEW`: no `<Canvas>` (a host div of the same box), no WebGL probe, cameras of `__cozyclay` from the session, selection both ways |
| `tools/oracle/bind/input-mount.mjs` | per project: GL contexts by kind, three.js canvases, element under given points |

Measure and counts: `notes/024e/fix-bind-input-diff.md` (not in the repository).

Not done here (listed): pose and IK editing, the poser camera, look-through and plan navigation, playback (other
lanes' slots); `studio.mjs open()` waits 20 s for cast rigs that no longer mount (screen tools, not this lane's).
Deletions: none in this change. `controls.jsx`, `gizmo-claim.js`, `floor-raycast.js`, `line2-raycast-guard.js`,
`gl-context-recovery.jsx`, `gl-recovery-machine.js`, `stage-scene-probe.jsx`, `dualview.jsx`, `app-stage.jsx` are
still imported by the mount the page keeps with the switch off (and by `editor-view-frame.js`, `planview.jsx`,
`stage-canvas-rigs.jsx`, `domains/shots.js`, `object-gizmo.jsx`, `context-chip-tools.jsx`, `annotate-hits.js`,
`main.jsx`): the join deletes them with the mount and the switch.

Review repair: `Studio::fresh` seeds the shot camera as the JS page leaves it before any shot's rig moves it: ShotRig's
seed on the empty start stage (the subject at the origin, as at mount before a project is read) for the rotation, at
App.jsx's prop position [0.97, 1.62, 2.39]. Before it, the seed used the project's first character, which differed
from every recorded JS run in the one shotless case of the screen corpus.
