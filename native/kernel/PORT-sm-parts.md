# Sculpt mode: part pick and part gizmo on the kernel

The JS original is at 148f70a2: `src/sculpt-stage.jsx` (the part pick of a still left click), `src/sculpt-part-gizmo.jsx`
(the selected part's gizmo), `src/sculpt-part-edit.js` (the gizmo's arithmetic) and three.js r187
`examples/jsm/controls/TransformControls.js` (MIT), which the gizmo drives.

## Where each part is

| JS | Rust |
|---|---|
| sculpt-part-edit.js | `crates/cc-view/src/sm_parts/edit.rs` |
| TransformControls.js (pickers, drag plane, pointer handlers, layout) | `crates/cc-view/src/sm_parts/controls.rs` |
| sculpt-pick.js `pickSculptPart` | `crates/cc-view/src/handles/sculpt_pick.rs` (already ported) over `handles/raycast.rs` |
| sculpt-stage.jsx part pick, sculpt-part-gizmo.jsx | `crates/cc-viewport/src/sm_parts.rs` (`sculptParts.*` methods, `decorate`) |
| the components' React glue | `src/use-sculpt-parts.js` (called from App.jsx) |

## How the page uses it

- `sculptParts.open` / `sculptParts.close` follow Sculpt mode. `sculptParts.sync` takes the target, its recipe, the
  selected part and the tool, as the components took them as props.
- The hook listens on the kernel canvas in the capture phase, so the parts see each pointer event before the
  turntable's orbit. `sculptParts.event` answers `orbit` (false: the gizmo has the orbit off, and the event stops
  there), `select` (the part a still click picked, or null) and `edit` (the one `object.sculpt` edit a drag finished).
- The hook commits an edit through the panel's `parts.commit` (one bus run, one undo) and reports it with
  `sculptParts.committed { ok }`. A refused edit puts the part back.
- The paint (`web.rs`) calls `sm_parts::decorate` after the picture's list is made: the dragged part's items stand
  where the preview has them, and the gizmo's handles are drawn over the picture (viewport layer only).

## Not ported

Snapping, the orthographic camera branch, the pointer-lock pointer, `reset`, `setColors` and `setSpace` of
TransformControls (the page used none of them).

The SIGN is `SM-PARTS-KERNEL` (the `sign` of every `sculptParts.*` state, and the edit test's output lines).
