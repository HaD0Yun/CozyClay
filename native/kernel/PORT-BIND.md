# Binding the ported parts: the picture into a real video, the viewport into the Studio page

The four port rounds left the parts of the kernel side by side: the document, the motion engine, the shape maker, the
picture's calculations and a GPU device (cc-gpu), the viewport's logic (cc-view), the motion answer text (cc-told).
This file binds them into two chains and cuts the binding into lanes that run at once. **Binding is the pass line of
every lane**: a lane is done when its part is drawn or driven in the real chain and checked against the JS original.

The JS original stays the reference; each measure is a comparison with it over a corpus, reported as counts. Where
exact sameness is blocked by something incidental (the last bits of a float, a browser's fonts, a library's internal
order, an interface that cannot exist outside three.js), a lane may take the Rust behaviour, provided it is no worse
by a general measure the lane states, every text a model reads stays true, and the change is listed in the lane's
handoff. When a lane's part passes and is bound, the lane deletes the JS it replaces and that part's switch in the
same change, unless code not yet ported still imports it: then the lane lists who (table "Deletion list").

## The two chains

```
VIDEO (kernel arm: no browser, no JS engine, shape, told or picture code)
  project document at frame f
    -> cc-view scene::draw_at (export camera of f, Layer::PictureOnly, no furniture)      cc-viewport picture.rs
    -> bound (cc-viewport list.rs): looks (cc-gpu material_look, looks, skin_pose), sculpt
       meshes (cc-shape), lights and shadows (cc-gpu lights), stage set, effects, text cards
    -> Look::passes from the stage's finish (cc-view scene/finish_look.rs)
    -> cc-gpu pass graph (graph/mod.rs):
         shadow_maps -> environment -> scene -> effects -> prepass -> marks -> toon
         -> occlusion -> composite -> read back -> overlays (none in a picture)
    -> RGBA frames in order (Renderer::render_range, capture.rs RawSink)
    -> ffmpeg rawvideo pipe (cozykernel video) -> the kernel arm's video

PAGE (Studio, COZYCLAY_KERNEL_VIEW=1 until the join removes the switch)
  DOM pointer, wheel, key, resize, pointer lock        page clock / panels / export menu
    -> src/kernel/view-canvas.js, view-events.js         -> src/kernel/bind/*.js slots
    -> cc-viewport web.rs call (view.* JSON)
    -> cc-view page/entry.rs:  view.event -> slots/input.rs     (camera, picking, handles,
                                                                edits as kernel transactions)
                               view.tick  -> slots/playback.rs
                               view.mode  -> slots/navigation.rs (editor, look-through, plan, poser)
                               view.camera-> slots/camera_modules.rs
                               view.commit-> slots/commits.rs
    -> session draw (cc-viewport paint.rs session_list)
         + furniture (cc-view furniture/: gizmo and pick proxies, key-light puck, sculpt part gizmo,
           held-object edit, measurement, plan board, shot ghost, shot inset, crane marks, route
           and rail handles), merged after the document's items, Layer::ViewOnly
    -> cc-gpu pass graph on the browser's WebGPU device (start_gpu, paint)
    -> read back, overlays laid on (graph/overlays.rs) -> the kernel canvas
  three.js not mounted; the React panels unchanged; export and thumbnails through the same renderer
```

Pose and IK editing (finish line C) is cut by its own map (the pose plan), not here. The motion answer text (cc-told)
and the transcendental functions of cc-motion are their own nodes.

## Slots (committed by the map; each lane writes only its own)

| slot | file | owner | today |
|---|---|---|---|
| pass `shadow_maps` | `crates/cc-gpu/src/graph/shadow_maps.rs` | bind-shadow | nothing: the lit programs read a 1 x 1 cleared layer |
| pass `environment` | `crates/cc-gpu/src/graph/environment.rs` | bind-surface | nothing: a white 1 x 1 environment |
| pass `scene` | `crates/cc-gpu/src/graph/mod.rs` -> `device.rs draw_scene` | map (device.rs: bind-surface) | the device's colour draw, its colour and depth now stored for later passes |
| pass `effects` | `crates/cc-gpu/src/graph/effects.rs` | bind-effects | nothing: effect programs drawn around, named in `skipped` |
| passes `prepass`, `marks`, `toon`, `occlusion`, `composite` | `crates/cc-gpu/src/graph/{prepass,marks,toon,occlusion_pass,composite_pass}.rs` | bind-finish | `toon` refuses a list with screen passes (as before); the rest nothing |
| after read-back `overlays` | `crates/cc-gpu/src/graph/overlays.rs` | bind-export | `overlay::composite` (lines, points, fills) |
| lettering | `crates/cc-gpu/src/graph/lettering.rs` | bind-export | no card |
| program slots 0..2 (deck grid, grid floor, pattern) | `crates/cc-gpu/src/graph/programs.rs` | bind-stage | no slot claims a program |
| program slots 3, 4 (glow halo, effect programs) | `crates/cc-gpu/src/graph/effect_programs.rs` (programs.rs calls it) | bind-effects | as above |
| list extras | `crates/cc-gpu/src/frame.rs Extras` (`DrawList::ext`), one field per need, owner named on each | map (fields fixed) | empty |
| finish look of a list | `crates/cc-view/src/scene/finish_look.rs` | bind-finish | no pass |
| furniture kinds | `crates/cc-view/src/furniture/{gizmo,key_light_puck,sculpt_part_gizmo,held_object,measurement}.rs` | bind-furniture-edit | nothing |
| furniture kinds | `crates/cc-view/src/furniture/{plan_board,shot_ghost,shot_inset,crane_marks,route_handles,rail_handles}.rs` | bind-furniture-stage | nothing |
| entry `view.event` | `crates/cc-view/src/page/slots/input.rs` | bind-input | oracle-shaped events into `Studio::input` |
| entry `view.tick`, `view.mode` | `crates/cc-view/src/page/slots/{playback,navigation}.rs` | bind-playback | refused, naming the lane |
| entry `view.camera` | `crates/cc-view/src/page/slots/camera_modules.rs` | bind-camera | refused |
| entry `view.commit` | `crates/cc-view/src/page/slots/commits.rs` | bind-panels | refused |
| the picture chain | `crates/cc-viewport/src/picture.rs` | bind-video | refused |
| the page's export entry | `crates/cc-viewport/src/export.rs` | bind-export | empty |
| page bind slots | `src/kernel/bind/{playback,camera,export,panels}.js` (`index.js` is the map's) | the lane of the same name | install nothing |

Shared, the map's: `graph/mod.rs` (pass order, `Frame`, `Resources`, `SceneTargets`), `furniture/mod.rs` (`Kind`,
`Furniture`, `merge`), `page/entry.rs`, `page/slots/mod.rs`, `src/kernel/bind/index.js`, `frame.rs`. A lane that needs
one of them changed writes the need into its notes; the join changes them once. A lane adds new files freely inside
its scope (a new pass needs a row in `PASSES`: the join adds it).

Proof of the empty graph (measured 2026-12-09 on this tree): `cargo run -j 2 -p cc-gpu --example graph-frame` on the
Mac (Metal, Apple M4 Pro) runs all nine passes on an empty list (background only) and on a list with one unlit quad
and reads both back as drawn (corner blue, centre blue / red). `cargo build -j 2 --target wasm32-unknown-unknown -p
cc-viewport -p cc-gpu -p cc-view --lib` builds. The bound session still replays the 87 screen cases the same as the
JS (camera, selection, doc: 87 of 87 each, `cc-viewport --example session-replay`). The committed page module
(`src/kernel/viewport/`) is not rebuilt here: the stubs change no answer; bind-input rebuilds it.
Not caused here and left as it is: `cargo test -p cc-gpu --test picture-core picture_core_lit_interface` fails on
this tree because its test lit source lacks `by_inverse_view`, which env_light.rs calls (the test predates it).

## Corpora and references

| name | what | made by |
|---|---|---|
| `<picture corpus>` | 200 documents, the JS reference run `js-mac-b` (924 captures: 690 frames at 1920 x 1080 of the toon, plain and off looks, 234 depth and normal passes, recorded draws, pass read-backs of 50 traced documents), the floor `js-box` (912 of 924 pass) | picture group, round 4 |
| `<screen corpus>` | 87 projects, 87 recorded pointer and key sequences (1,392 steps), the JS answers `js-a` | screen group, round 4 |
| `<bind corpus>/furniture` | the JS viewport of 47 documents chosen by feature (routes 3, held objects 6, rail shots 8, crane 8, light objects 22, effects 12, text 6, camera moves 6, waypoints 2): 363 shows (rest 47, a selected object 81, the measure tool with two presses 47, look-through 47, the playhead at 25, 50 and 75 % 141), each `{ setup, state, draw }` and the main pane as PNG. Furniture seen in the draws (shows): gizmo pick proxies 308, key-light puck 316, shot camera ghost 316, crane marks 43, route handles 4, light marks 173, empty marks 150 | `tools/oracle/bind/furniture.mjs` (this map) |
| `<bind corpus>/camera` | cuts.js, camera-move.js and shot-lens.js called on the shots of 284 scenes of both corpora: 36,581 calls, 0 errors (`camera-modules-count.json` per function) | `tools/oracle/bind/camera-modules.mjs` (this map) |

Not recorded yet (a lane records them first, with the same tools, on its own ports): the plan board (railDraw,
pathDraw, waypoints mode), the sculpt part gizmo (sculpt mode), presses on route, rail and crane rings, held-object
edit presses, playback while playing, thumbnails (sculpt, made, project), panel commits after load.

## The pass line of a bind lane

1. Its part is drawn or driven in the real chain: the video chain (`cozykernel`) or the page (switch on, three.js not
   mounted where the lane's part runs), not only in a lane test.
2. Its measure against the JS (below, per lane) as counts, beside the base's counts on the same inputs (rule 10), and
   every case that differs listed with its cause. Pictures by PORT-FULL.md line 4 and video by line 5, beside the
   floor; interaction by line 6.
3. A picture lane also renders the frames its pass changes with the pass on and off (the same list) and reports, per
   frame, the mean difference to the JS both ways: no frame may move away from the JS beyond the floor
   (`CC_GPU_PASSES_OFF=<pass>,...` turns passes off natively, graph/mod.rs). Before the device lanes are merged a
   frame cannot pass whole, so this is the device lanes' working measure; the whole count is the video lane's.
4. Side by side sheets for the owner (JS left, Rust right, same frames) in `<sheets>/<node>/` (rule 0). Nothing is
   tuned to pass one scene (rules 1, 2).
5. Deletions done (or their importers listed), and the change list of behaviours taken from Rust (policy above).

## Lanes

| node | title | scope (writes only) | depends on |
|---|---|---|---|
| bind-shadow | Shadow maps in the device | `crates/cc-gpu/src/graph/shadow_maps.rs`, `crates/cc-gpu/src/{shadow,shadow_fit,lights}.rs`, `crates/cc-gpu/tests/bind-shadow.rs`, `crates/cc-gpu/port/bind-shadow.md` | - |
| bind-surface | Environment light, materials and transparency in the device | `crates/cc-gpu/src/graph/environment.rs`, `crates/cc-gpu/src/{device,lit,env_light,pmrem,transmission,surface_look,material_look,unlit,order}.rs`, `crates/cc-shape/src/run.rs` (`preset_transmission` only), `crates/cc-gpu/tests/bind-surface.rs`, `crates/cc-gpu/port/bind-surface.md` | - |
| bind-stage | Stage set: deck grid, grid floor, patterns, sky and background, scatter colours, the viewport's stage list | `crates/cc-gpu/src/graph/programs.rs` (slots 0..2 and the table), `crates/cc-gpu/src/{stage_set,hdr,background}.rs`, `crates/cc-view/src/scene/{build,room,grid_floor,sculpt_parts,object_colors,part_colours,coplanar_depth}.rs`, `crates/cc-viewport/src/list.rs`, `crates/cc-gpu/tests/bind-stage.rs`, `crates/cc-gpu/port/bind-stage.md` | - |
| bind-effects | Effects, particles and glow in the device | `crates/cc-gpu/src/graph/{effects,effect_programs}.rs`, `crates/cc-gpu/src/{effects,effect_meshes,glow,passes}.rs`, `crates/cc-view/src/scene/object_glow.rs`, `crates/cc-gpu/tests/bind-effects.rs`, `crates/cc-gpu/port/bind-effects.md` | - |
| bind-finish | Toon finish, outline, occlusion and composite on the GPU | `crates/cc-gpu/src/graph/{prepass,marks,toon,occlusion_pass,composite_pass}.rs`, `crates/cc-gpu/src/{finish,occlusion,composite,output}.rs`, `crates/cc-view/src/scene/finish_look.rs`, `crates/cc-gpu/tests/bind-finish.rs`, `crates/cc-gpu/port/bind-finish.md` | - |
| bind-video | Document to colour frames to ffmpeg: the kernel arm's video | `crates/cc-viewport/src/picture.rs`, `crates/cc-viewport/examples/picture-*.rs`, `crates/cc-cli/**`, `crates/cc-kernel/src/lib.rs` (render, frames, video methods), `crates/cc-render/**` (deletion), `Cargo.toml`/`Cargo.lock` (cc-cli's dependencies), `tools/oracle/bind/video*.mjs`, the harness | bind-shadow, bind-surface, bind-stage, bind-effects, bind-finish |
| bind-input | The page on the kernel: events, the kernel canvas, three.js not mounted | `crates/cc-view/src/page/slots/input.rs`, `crates/cc-view/src/page/{session,surface}.rs`, `crates/cc-view/src/handles/{mod,keys,edits,raycast,line2_raycast_guard}.rs`, `crates/cc-viewport/src/{web,paint}.rs`, `src/kernel/view-*.js`, `src/kernel/viewport/**`, `src/App.jsx`, `src/app-stage.jsx`, `src/main.jsx`, `src/controls.jsx`, `src/dualview.jsx`, `src/gizmo-claim.js`, `src/floor-raycast.js`, `src/line2-raycast-guard.js`, `src/gl-context-recovery.jsx`, `src/gl-recovery-machine.js`, `src/stage-scene-probe.jsx`, `vite.config.js`, `tools/oracle/bind/input*.mjs` | - |
| bind-furniture-edit | Editor furniture on objects: gizmos and pick proxies, key-light puck, sculpt part gizmo, held-object edit, measurement | `crates/cc-view/src/furniture/{gizmo,key_light_puck,sculpt_part_gizmo,held_object,measurement}.rs` and new files `furniture/edit_*.rs`, `crates/cc-view/src/handles/{object_gizmo,object_gizmo_parts,stage_gizmo,sculpt_part_gizmo,sculpt_pick,held_object_edit,viewport_measurement,viewport_tools,gizmo_claim,three}.rs`, `crates/cc-view/src/scene/sculpt_part_outline.rs`, `tools/oracle/bind/edit*.mjs`, the JS files of its deletion row | - |
| bind-furniture-stage | Editor furniture of the stage: plan board, shot ghost and inset, crane marks, route and rail handles | `crates/cc-view/src/furniture/{plan_board,shot_ghost,shot_inset,crane_marks,route_handles,rail_handles}.rs` and new files `furniture/stage_*.rs`, `crates/cc-view/src/handles/{planview,plan_cast_ring,crane_turn_rings,rail_dot_drag,route_owner,stage_editor_gizmos,scene_bridge}.rs`, `tools/oracle/bind/stage*.mjs`, the JS files of its deletion row | - |
| bind-playback | Playback, look-through, plan and poser camera navigation | `crates/cc-view/src/page/slots/{playback,navigation}.rs`, `crates/cc-view/src/handles/plan_navigation.rs`, `crates/cc-view/src/camera/{mod,controls,dualview,editor_view_frame,fly_speed,dolly_spring,stage_canvas_rigs,viewport_visible_rect}.rs`, `crates/cc-view/src/scene/character_playback.rs`, `src/kernel/bind/playback.js`, `tools/oracle/bind/playback*.mjs`, the JS files of its deletion row | - |
| bind-camera | The camera modules: cuts editors, lens, slates, presets, framing capture, travel, rail recording, sculpt-stage orbit, pointer lock | `crates/cc-view/src/page/slots/camera_modules.rs`, `crates/cc-view/src/camera/{cuts,shot_lens,camera_move,camera_travel,use_rail_recording,sculpt_stage,shot,shot_frame,camera_block}.rs`, `src/kernel/bind/camera.js`, `src/domains/shots.js`, `src/commands/shot*.js`, `tools/oracle/bind/camera*.mjs`, the JS files of its deletion row | - |
| bind-export | Final picture, video and thumbnails from the page through the kernel's renderer; lettering | `crates/cc-gpu/src/graph/{overlays,lettering}.rs`, `crates/cc-gpu/src/{text,capture,overlay}.rs`, `crates/cc-viewport/src/export.rs`, `src/kernel/bind/export.js`, `src/offscreen-export.js`, `src/stage-capture.jsx`, `src/render-passes.js`, `src/depth-plate.js`, `src/sculpt-thumb.js`, `src/made-thumb.js`, `src/project-thumbs.js`, `src/text/text-object.jsx`, `src/auto-flat.js`, `tools/oracle/bind/export*.mjs` | bind-video |
| bind-panels | Panel commits after load as kernel transactions; ghosts and overlays the panels drive | `crates/cc-view/src/page/slots/commits.rs`, `crates/cc-view/src/page/{kernel_doc,kernel_link,page_adapter,scene_kernel,document_mirrors,ghost_set,view_ghosts,view_ghosts_draw,draft_ghost,draft_ghost_draw,physics_overlay,physics_overlay_draw}.rs`, `src/kernel/bind/panels.js`, `src/kernel/{kernel-doc,kernel-link,page-adapter,scene-kernel,human-kernel,box-kernel}.js`, `tools/oracle/bind/panels*.mjs`, the JS files of its deletion row | - |

A path in two rows is a mistake of this file: the first row in the table owns it. `src/App.jsx`, `src/dualview.jsx`
and `src/app-stage.jsx` are bind-input's alone: another lane that needs a line there writes it into its notes for
bind-input or for the join.

## Deletion list

"Mount" below means the three.js scene the page still mounts (`App.jsx`'s canvas, `app-stage.jsx`, `props.jsx`,
`room.jsx`, `dualview.jsx`, `stage-characters.jsx`): while it mounts, its imports stay. bind-input stops mounting it
under the switch; the join deletes the mount, the switch `COZYCLAY_KERNEL_VIEW` (`vite.config.js`, `App.jsx`,
`src/kernel/view-*.js`) and every file below marked "join" once all page lanes pass. A lane deletes a file in its own
change when no importer outside its row is left (tests of the deleted module go with it or are ported).

| lane | JS (and switches) it replaces | importers today besides its own row | who deletes |
|---|---|---|---|
| bind-shadow | `soft-shadows.js`, `stage-shadow-fit.js` | `room.jsx` (mount) | join |
| bind-shadow | `light-blockers.js` | `commands/objects.js`, `studio-made-assets.js` (the agent's tools read its numbers) | kept: model-facing facts |
| bind-surface | `stage-finish-surface.js`, `stage-sky.jsx` | `stage-finish.js`, `stage-finish-view.jsx` (bind-finish rows), `room.jsx` (mount) | join |
| bind-surface | `material-look.js`, `primitive-look.js` | `sculpt-geometry.js` (page sculpt meshes), `props.jsx` (mount) | join |
| bind-surface | `material-presets.js`, `stage-environment.js`, `stage-hdr*.js` | agent and project code (`object-look.js`, `sculpt-report.js`, `project.js`, `stage-lighting.js`, `effects/simulate.js`, HDR panel) | kept: they hold the document's vocabulary |
| bind-surface | cc-shape `run::preset_transmission` (a material named in code, rules 1, 2) | - | bind-surface |
| bind-stage | `room.jsx`, `grid-floor.jsx` | `App.jsx` (mount) | join |
| bind-stage | `material-textures.js` | `material-look.js` (bind-surface row, join) | join |
| bind-stage | cc-view `scene/sculpt_parts.rs` (a second copy of expandSculptParts, a leftover of round 4) | `scene/build.rs` | bind-stage (read cc-shape's) |
| bind-effects | `effects/EffectsLayer.jsx`, `effects/effect-meshes.js`, `effects/emitter.js`, `effects/attach-history.js`, `object-glow.js` | `props.jsx`, `App.jsx`, `scene-light-place.js` (mount) | join |
| bind-effects | `effects/simulate.js`, `effects/state.js` | `studio-app-binding.js`, motion tests | kept until the motion side reads cc-gpu effects |
| bind-finish | `stage-finish.js`, `stage-finish-view.jsx`, `stage-occlusion.js` | `stage-capture.jsx` (bind-export), `App.jsx`, `dualview.jsx`, `stage-sky.jsx` (mount) | join |
| bind-video | crate `cc-render` (the CPU box renderer) for `render --view shot|timeline`, `frames`, `video` | `cc-kernel` (the `render` method's plan and sheet views, which the agent's tools show the model), `cc-cli` | bind-video deletes the shot, timeline and video drawing; the plan and sheet diagrams stay until a lane ports them (listed) |
| bind-video | the measuring harness's `studio` video way (the Studio draws the video) | the old arm's runs (the reference video) | kept as the reference way, stated in the harness |
| bind-input | `controls.jsx`, `gizmo-claim.js`, `floor-raycast.js`, `line2-raycast-guard.js`, `gl-context-recovery.jsx`, `gl-recovery-machine.js`, `stage-scene-probe.jsx`; the switch `COZYCLAY_KERNEL_VIEW` | `domains/shots.js`, `editor-view-frame.js`, `planview.jsx`, `stage-canvas-rigs.jsx`, `object-gizmo.jsx`, `annotate-hits.js`, `context-chip-tools.jsx`, `main.jsx` | join (the mount and the switch) |
| bind-furniture-edit | `object-gizmo.jsx`, `object-gizmo-parts.js`, `stage-gizmo.js`, `sculpt-part-gizmo.jsx`, `sculpt-part-outline.jsx`, `held-object-edit.jsx`, `viewport-measurement.jsx` | `App.jsx` (mount), `sculpt-stage.jsx` (bind-camera row) | join |
| bind-furniture-edit | `sculpt-pick.js` | `use-sculpt-mode.js` (sculpt mode panel) | kept until sculpt mode calls the kernel |
| bind-furniture-stage | `planview.jsx`, `plan-cast-ring.jsx`, `crane-turn-rings.jsx`, `rail-dot-drag.js`, `stage-editor-gizmos.jsx` | `App.jsx`, `app-stage.jsx` (mount) | join (`plan-cast-ring.jsx`, `rail-dot-drag.js`: no importer, the lane deletes them) |
| bind-furniture-stage | `route-owner.js` | `object-travel.js` (motion of objects) | kept |
| bind-playback | `plan-navigation.js`, `stage-canvas-rigs.jsx`, `editor-view-frame.js`, `fly-speed.js` | `App.jsx`, `planview.jsx`, `app-stage.jsx` (mount), `shell/FlySpeedPill.jsx` | join |
| bind-playback | `character-playback.js`, `dolly-spring.js` | motion domain, ghosts, imported characters, `camera-follow.js` | kept until those call the kernel |
| bind-camera | `use-rail-recording.jsx`, `sculpt-stage.jsx`, `camera-performance.js` | `App.jsx` (mount) | join |
| bind-camera | `cuts.js`, `shot-lens.js`, `camera-move.js`, `camera-travel.js` | panels, commands and agent code (`domains/shots.js`, `commands/shot*.js`, `shot-authoring.js`, `studio-agent-commands.js`, `sample-at.js`, ...) | bind-camera moves the callers it owns (`domains/shots.js`, `commands/shot*.js`) to `view.camera`; the rest is listed, kept |
| bind-export | `offscreen-export.js`, `stage-capture.jsx`, `render-passes.js`, `depth-plate.js`, `sculpt-thumb.js`, `made-thumb.js`, `text/text-object.jsx` | `App.jsx`, `app-stage.jsx`, `props.jsx` (mount), `sculpt-shelf.js`, `made-autosave.js`, `effects/effect-meshes.js` | join, except the thumbnail callers the lane moves |
| bind-export | `mp4-muxer.js` (WebCodecs in the page) | `offscreen-export.js` | kept: the page's encoder (ffmpeg cannot run there) |
| bind-panels | `document-mirrors.js`, `view-ghosts.jsx`, `draft-ghost.jsx`, `physics-overlay.js`, `physics-overlay.jsx` | `App.jsx` (mount) | join |
| bind-panels | `ghost-set.js`, `draft-ghost.js`, `src/kernel/kernel-doc.js`, `src/kernel/page-adapter.js` | `studio-motion-visual.js`, `shell/GhostsMenuGroup.jsx`, `workflow/AgentProgressCard.jsx`, `box-kernel.js`, `human-kernel.js` | kept until those call the kernel |

## Rules (RULES.md) this plan touches

- 0: every picture lane writes sheets for the owner; numbers are not the judgement.
- 1, 2: the slots are kinds of the page (passes, furniture, entry points), not objects, motions or scenes; nothing is
  tuned to a scene. Per-case JS met on the way is ported as it is and named by rule number in the lane's handoff
  (known: LIGHTING_RECIPES rules 2, 3; FINISH_LOOKS rule 0; effect presets rule 2; CUBE_SHAPE rules 1, 2; camera
  presets `mocapLocomotion`, `mocapInteraction` of camera-move.js rule 2).
- 3: the deletion list above; the join removes the mount and the switch.
- 7: the camera modules give text a model reads (`moveSequencePhrase`, slates): byte for byte, or listed and true.
  The kernel's pictures the agent sees change when cc-render's views move to cc-gpu: listed by bind-video.
- 10: every lane reports its counts beside the base's on the same inputs; the 87 screen cases stay 87 of 87.

## Lane bind-furniture-stage: what it binds and what the join wires

Drawn by cc-view (furniture/): `shot_ghost`, `crane_marks` (CraneHandles and CraneTurnRings), `route_handles`
(ObjectPathHandles), `rail_handles` (CameraRailScenePreview; ShotPathPreview waits for the waypoints toggle),
`plan_board` (PlanBoard with CastRing), `shot_inset` (the inset as a second draw). Shared parts are declared from
`shot_ghost.rs` by `#[path]` (`stage_graph`, `stage_ctx`, `stage_oracle`); the join moves them to `furniture/mod.rs`.
Measure: `tools/oracle/bind/stage-compare.mjs` (draws), `stage-record.mjs` (presses and drags, vite and CDP),
`stage_replay` (cc-view test), `stage-sheet.mjs` (sheets).

Wiring left to the join (files the lane does not own):
- handles/mod.rs `pointer` and `key`: call `stage_editor_gizmos::route_down/route_move/route_double/route_delete` and
  `crane_down/crane_move/crane_double/crane_delete` before the canvas camera, in the DOM order the lane's replay uses
  (furniture/stage_oracle.rs `replay_case`); `Handles` gains `crane_selected_index`; `dot_claims` asks the route and
  crane marks too. A crane Delete that removes a mark ends the key (the page then deletes no selected object).
- The crane patch goes through the shot store's `shot.setCamera` (bind-camera); the replay writes the fields directly.
- paint.rs: draw `plan_board::stages` when the session shows the plan pane (bind-playback's `view.mode`), and the
  inset (`shot_inset::inset`) as a second draw of the same graph laid as `Overlay::Image`.
- Deletions: `plan-cast-ring.jsx` (imported by `planview.jsx`) and `rail-dot-drag.js` (imported by
  `stage-editor-gizmos.jsx`) go with their importers at the join; `planview.jsx`, `crane-turn-rings.jsx`,
  `stage-editor-gizmos.jsx` with the mount; tests `test/verify-layout.mjs` and `test/verify-object-path.mjs` read the
  two small files' text and are changed with them. `route-owner.js` stays (`object-travel.js`).

## Lane bind-camera: what is bound (2026-12-09)

- `view.camera` (`crates/cc-view/src/page/slots/camera_modules.rs`): `{ op, args, stamp? }` -> `{ value }`, ops by the JS
  name: cuts.js (15 functions), shot-lens.js `shotWithLens`, camera-move.js (`cameraPresetFraming`, `captureFraming`,
  `classifyMove`, `moveSlate`, `cameraMoveAt`, `interpolateFraming`, `moveSequenceSlate`, `moveSequencePhrase`,
  `shortestArc`, `easeInOut`), camera-block.js `createCameraBlock`, `updateCameraBlock`. Over the document's JSON values,
  key for key. Generated ids: the ones the caller hands with the call first (`ids`: the page makes them with
  stable-items.js, so the page keeps one id counter), then `<collection>-<stamp>-<n>` with the caller's clock as the
  stamp.
- Measure 1 (`<bind corpus>/camera`, 36,581 calls over 284 scenes): 36,581 same natively (`cargo test -p cc-view --lib
  camera_modules_corpus` with `CC_CAMERA_MODULES=<jsonl>`) and 36,581 same through the page's chain
  (`tools/oracle/bind/camera-replay.mjs <jsonl> <viewport dir>`: src/kernel/bind/camera.js -> WASM `view.camera`); key
  order the same in all 36,581. Base: 0 (the slot refused every op). The 87 screen cases stay 87 of 87 (camera,
  selection, doc).
- The page: `src/kernel/bind/camera.js` loads the viewport module at import and answers `shotIndexAtFrame`,
  `shotAtFrame`, the cuts editors and `shotWithLens` for `domains/shots.js`, `commands/shot.js`,
  `commands/shot-travel.js`, `commands/shot-held.js`; untouched parts of an answer come back as the caller's own objects.
- Needs of the join: (1) rebuild the page module `src/kernel/viewport/` (the committed one has no `view.camera`; until
  then camera.js answers from the JS modules and says why in `cameraKernelState()`), then delete that fallback in
  camera.js; (2) `view.camera` needs no session: surface.rs could route it without `view.open` (camera.js opens a
  session `camera-modules` for it today).
- Not bound: camera-travel.js (needs motion3 sightline; cc-view does not depend on cc-measure, which has one),
  use-rail-recording.jsx, camera-performance.js, sculpt-stage.jsx orbit, the pointer lock of controls.jsx: their
  recordings (measure 2) were not made. cuts.js, shot-lens.js, camera-move.js, camera-travel.js stay: imported by
  bus-task-scopes.js, camera-direction.js, camera-readout.js, domains/scenes.js, motion/playback-frame-store.js,
  plan-diagram.js, shot-authoring.js, studio-agent-commands.js, sample-at.js, ai-reference-export.js and others.
- Review (2026-12-09): a widened corpus (`tools/oracle/bind/camera-widen.mjs <out> 1500 24`: 41,921 seeded calls over the
  ends of ranges and the fields the recorded documents lack, arguments as the page sends them) found seven kinds of
  difference, ported: a missing key list throws as in the JS (cut, reorder, duplicate), a null framing or subject throws
  with "of null", `resizeShot` keeps the unmoved edge's own value, `shotWithLens` with no `focalMm` clears a rail's lens,
  `deriveShot` keeps NaN through `Math.max`, a non-finite number prints as JS writes it in a slate, and
  `cameraPresetFraming` finds what `Object.prototype` gives. Left (listed): a frame written as text is read as its
  number where the JS concatenates (13 of 41,921; 0 in the recorded documents) and the sign of a yaw at exactly ±pi
  (3 of 41,921: the shared math's last bit). Through the page a non-finite number in an answer arrives as null (JSON).

## Lane bind-panels: what it bound and what the join does

- `view.commit` (`crates/cc-view/src/page/slots/commits.rs`) takes the page's document after every settled store edit
  as transactions of the session's own store (scene-kernel.js `syncNow`, `followStep`, `adopt`; kernel_doc
  `scene_ops` and `apply_delta` as ported), carries the fields the ops do not reach (scene fields other than objects,
  stage and shot document; shot document fields other than shots and the length; the stage's kernel block; whatever
  the patch still leaves different from the page's scene), adopts on a refusal of the ops' reading too, takes the
  page's hierarchy selection, and keeps the owners' history depths as the page does. Answers `{ state, how, ops,
  revision, reason? }`.
- `src/kernel/bind/panels.js` sends it: `install(ctx)` listens to `appContext.onDocumentSettled` (commit, undo, redo;
  a load stays view-shadow.js's `view.doc`) and to the tree's `aria-selected`.
- For the join (files of bind-input and the map): view-shadow.js calls `installAll({ call: (m, p) =>
  Promise.resolve(kernel.view(m, { view, ...p })), view, appContext })` once the session is open (index.js says so;
  nothing calls it on this tree); surface.rs `view.close` calls `slots::commits::forget(view)`; the page module
  (`src/kernel/viewport/`) is rebuilt with this lane's commits.rs.
- Not done here: the ghosts and overlays (view ghosts, draft ghost, physics overlay) are not drawn by the session; see
  the lane's fix-bind-panels-diff.md.

## The join: what it bound and removed

- The page modules `src/kernel/cc-kernel.wasm` and `src/kernel/viewport/` are built from the joined crates (cargo 1.96,
  wasm-bindgen 0.2.130). The kernel module now links the pose crate and through it the GPU layer, whose generated
  imports get throwing stubs (kernel-wasm.js; the determinism test's runner the same).
- `src/kernel/bind/camera.js` no longer answers from the JS modules when the viewport module does not load: each call
  throws the load's reason. cuts.js and shot-lens.js keep their other importers (lane bind-camera's list).
- The picture chain draws the document's effects (`effect_meshes::document_effects` in `picture.rs`), a glow halo
  sprite carries the halo map (`list.rs`), and cozykernel's stills and video take `export::export_list` (the lettering
  of text cards). Stills of the picture corpus against the JS (box, Vulkan, 690 frames): pass 47 before and after,
  mean of means 30.30 to 29.42, 151 frames closer, 15 farther by at most 0.34.

## Lane view-subjects (round 024f): camera aim over moving subjects, coplanar depth, look-dependent fill lights

- Bound: the picture chain (`cc-viewport` `picture::shot_scene`) and the session (`page/session.rs` `shot_scene`,
  bind-playback's `session-shot-scene.patch`) read the shot envelope of `camera::stage_canvas_rigs::playback_shot_scene`:
  the cast where its takes, placements, routes and carries put it (`castAimPoint`, `castBodyPoints`). Before, both read
  placements only, so rail and follow shots over a moving cast aimed at the placement.
- The cast the shot rigs read is carried as the page carries it on open (`stage_canvas_rigs::carried_over`, figure.js
  `carriedOver` with scenes.js `createSceneStage`): a rig character of a stage stored without `figureBody` (or with
  another body) gets the scale that stands it as large as before in the launched look.
- `scene/coplanar_depth.rs` is ported (was a stub): `depth_ranks` (coplanarDepthRanks) and `conflicts`
  (coplanarConflicts). SetProps (`scene/props.rs`) gives a ranked primitive and every part of a ranked sculpt the
  polygon offset `-rank` (depthRankProps, tintSculpt); `cc-viewport` `list.rs` keeps it on a sculpt part's look. This
  supersedes the line "coplanar-depth.js ranks" under "Not ported" in `crates/cc-view/src/scene/PORT-scene.md`.
- `scene/room.rs` `stage_lights` aims the fill and rim by the finish look's bands (stage-finish-surface.js
  `aimFillLight`): at themselves under bands, at the origin otherwise; `scene/build.rs` passes the bands of the look its
  passes draw (the view setting's default, toon), so the viewport's list is unchanged until the session knows the form
  and the setting; `picture.rs` still aims them for its own look (`aim_fill_lights`).
- Measures and limits: `024f/fix-view-subjects-diff.md`.

## Figure looks in the list and the rig skin (lane view-looks)

- `crates/cc-view/src/scene/figure.rs`: figure.js (launchValue, launchLook, LAUNCHED, BODY, lookBody, bodyScale) and
  scene-form.js isSlab. A process reads `COZYCLAY_FIGURE` from its environment (the motion engine switch is gone); a host
  without one (the page's module) hands them over with `figure::set_launch_value` (not yet called by the page).
- `scene/skin.rs` `lowvis_skin_look`: skin.jsx's `(LOOKS[look] ?? LOOKS.block)({ tint, colour })` for every look; the
  cube look by cc-view's own port, the others by cc-gpu `skin_pose::posed_look`, taken node for node into the graph.
  `stage_characters.rs` hands each X Bot its look (SLAB_LOOK for a box person, else the launched look), tint and
  colour (defaultCharacterColour), and the body scale of the launched look.
- cc-pose `m/rig_model.rs`: buildRigModel's skin for every look (`figure::look_meshes` walks the posed look as
  drawnParts does); no look is refused; the default look is the launched one.
- `scene/build.rs` draws the cast as scenes.js `createSceneStage` opens it: each row carried over from the stage's
  figureBody to the launched look's body (`figure::opened_cast`, figure.js `carriedOver`). A stage the page has
  opened already holds that body, so its rows come back as they are.
- Not bound: a Y Bot's own skinned mesh is not drawn by cc-view (no corpus frame has one); the camera's
  `framing::LAUNCHED_LOOK_BODY` and `stage_gizmo::body_scale` keep the cube body and read the stored rows without the
  carry-over; the page's module does not call `figure::set_launch_value` (a page launched with another look draws
  the cube look in the kernel view, at the right size).
- Stills of the picture corpus against the JS (box, Vulkan, 690 frames, stored documents, each drawn under the look
  its reference was launched with): pass 47 to 52, mean of means 29.42 to 28.87, 233 frames closer, 8 farther (all of
  the camera rotation class, by at most 1.53).

## Lane page-session: the furniture, the stage marks and the ruler in the session (2026-12-09)

- `furniture::mounted` (furniture/mod.rs) answers what the session's viewport mounts, in App.jsx's order, each piece
  with the oracle's records of its items: the key-light sun before the document's parts; after them the character's
  pick-only gizmo, the plan board, the held-object trail, the primary gizmo, the rail preview, the route handles, the
  crane rings and marks, the ruler, the shot camera's ghost. `Studio::draw` (`view.draw`) lays the records where the
  scene's traverse meets them; `session::pick_draw` adds the pieces to the draw the pickers cast
  (`furniture::add_to_draw`: the sun, the ghost and the gizmos' proxies are hit as in the JS); `furniture::all` (paint.rs)
  is every piece but the plan board (PLAN_LAYER: only the inset's plan camera draws it).
- handles/mod.rs: `Handles::primary_gizmo_at(doc, frame)` (the drawn record and the held pose, for the pickers, the drags
  and the draw); `pointer_with` / `key_with` / `stage_key_capture` take the session's `StageInput` and run the route and
  crane handlers in the DOM's order (press: the gizmos and the ruler on the window's capture phase, then CraneHandles on
  the canvas's capture phase, the sun, ObjectPathHandles; release with a second click: the route's dblclick, else the
  crane's; Delete: the route's capture listener before the camera, the crane's after it); `dotClaims` and `claimsPress`
  ask the route and crane marks; `Handles` holds the selected crane mark (`crane_selected`, read through
  `crane_selected_index(doc, frame)`: App.jsx releases it when the focus leaves the camera and when the active shot or
  its crane changes), the stage drag, the character gizmo's own hover and the ruler (`measure`). `Studio::set_viewport_tool` sets the tools (the page side is a patch, below).
- `Studio::shot_scene` reads the cast through `stage_canvas_rigs::playback_shot_scene` (bind-playback's
  `session-shot-scene.patch`, applied).
- Measures (`tools/oracle/bind/session-compare.mjs`; examples `page-list`, `stage-replay`, `session-replay`):
  screen 87 cases: furniture in `view.draw` same 87 of 87 cases, 368 of 368 draws (base: none drawn); camera,
  selection, doc 87 / 87 / 87; cursor 1,392 of 1,392 steps (base 1,391). Furniture corpus, 363 shows in `view.draw`:
  363 of 363 (the measure show's two presses given to `Studio::input`); edit-gizmo corpus, 523 shows: 523 of 523.
  Route and crane presses through `Studio::input` alone: 8 of 8 and 31 of 31 cases (base 0 of 8, 0 of 31).
- Left for the page lanes (patches in the lane's notes): `view.event` type `tool` (slots/input.rs) and view-shadow.js
  sending the viewport tools' changes (nothing in the page turns the measure tool on today); `slots/input.rs pick` could
  use `session::pick_draw` (`view.pick` does not cast the furniture). Not drawn by the session: the view ghosts, the
  draft ghost and the physics overlay (motion3's rig, skin and physics numbers), the inset's second draw, the sculpt
  part gizmo (no sculpt mode in the session), the waypoint path preview (the timeline's waypoint toggle).
- Removed with the wiring: each slot's own `draw` (the session reads `furniture::mounted`), `crane_marks::join`, the
  empty `furniture/sculpt_part_gizmo.rs` slot and the `SculptPartGizmo` and `ShotInset` kinds (nothing drew them).

## Lane page-app: the page's switch, timeline, export menu and card pictures

- `src/kernel/bind/app.js`: what App.jsx loads by the page switch (the three.js stage's components, the human
  project's kernel, the viewport's session, the kernel's export), so App.jsx names no dynamic import itself.
- `src/viewport-three-mount.js`: the components App.jsx draws only inside the three.js stage (the Canvas subtree:
  Canvas, the drei cameras, room, grid, plan board, ghosts, sketch, physics overlay, skin, crane rings, measurement,
  context chips, the sculpt turntable, the scene probe). App.jsx takes them by a top-level await when the switch is
  off and not at all when it is on. three.js itself still loads with the switch on: App.jsx and 113 other modules
  of its static graph import it (the lane's fix-page-app-diff.md lists them by owner).
- App.jsx publishes `playing`, `lookThroughShot` and `cameraPreviewEnd` in its live state under the switch, which the
  playback slot (`bind/playback.js`) sends to `view.tick` and `view.mode`: the session plays with the page's
  timeline and shows Look Through when the page does.
- The Export menu's video under the switch (`runKernelShotExport`): every frame drawn by `export.rs` from the page's
  project document at the frame's own shot camera (`timeline`), encoded by `offscreen-export.js`; render passes are
  refused with the reason. The other exports (frame, keyframe pack, AI reference, storyboard, depth) still need the
  three.js capture.
- `crates/cc-viewport/src/thumb.rs`: `thumb_png(kind, input)` draws `export.rs`'s `sculpt_thumb_list` or
  `thumb_list` on its own WebGPU device and answers PNG bytes (`thumb_last()` the record, sign
  `kernel-thumb-cc-gpu`). `bind/export.js` `renderSculptThumb` / `renderMadeThumb` make the data URL; App.jsx hands
  them to the sculpt shelf and the made shelf under the switch.

## Lane page-camera: travel, walked performance and the rail take on the kernel (2026-12-09)

- `view.camera` answers, through `crates/cc-view/src/camera/page_ops.rs` (the one fallback arm of
  `page/slots/camera_modules.rs`): camera-travel.js `travelSpan`, `planTravel`, `travelTrack`, `travelChecks`
  (`camera/camera_travel.rs` over `camera/sightline.rs`, the port of motion3/sightline.js `blockersAt`);
  camera-performance.js `framingFromCamera`, `cameraPerformanceKeys` and the recorder of `createCameraPerformance`
  (`camera/camera_performance.rs`, op `cameraPerformance` by id); the take of use-rail-recording.jsx (target, filter on
  production time, filled skipped frames, save at the last frame: `camera/use_rail_recording.rs`, op `railTake` by id).
- Callbacks cross as data: a compile `out` as `{ f0, frames, boxes }`, `opts.aimAt` and travelTrack's `aimAt` as tables
  the page fills. A body's own solid (src/solid-shape.js) stays the page's: the kernel answers `{ $needs: [[id, frame,
  eye, p]...] }` for sight lines through such a box it has no answer for, and `src/kernel/bind/camera.js` answers them
  with `solids[id].hits` and calls again.
- Callers moved: `commands/shot-travel.js`, `commands/shot-held.js`, `use-rail-recording.jsx` (walk recorder and the
  rail take). Deleted: `src/camera-travel.js`, `src/camera-performance.js` (no importer left; the recorders read them
  from a base checkout, `CC_JS_ROOT`). The page module `src/kernel/viewport/` is rebuilt with these ops (the join
  rebuilds it again after merging).
- Measure: recorded corpus (`tools/oracle/bind/camera-page-record.mjs`, 184 scenes of the screen and picture corpora,
  12,205 calls): 12,205 same natively (`CC_PAGE_CAMERA=<dir> cargo test -p cc-view --lib page_camera_corpus`) and
  12,205 same through the page (`tools/oracle/bind/camera-page-replay.mjs <dir>`); base 0 (the slot refused the ops).
  Widened (`camera-page-widen.mjs <dir> 40 7`, round primitives beside the walks, 244,616 solid sight lines): 358 of
  358 natively with the JS's solid answers and through the page with the real solids; box-only sight lines would change
  179 of them.
- Not ported: the sculpt-stage orbit (OrbitControls, autoRotate, the grab that stops it) and the navigation pointer lock
  of controls.jsx (request at press, one retry on move, release on end, lock change ending a hold); view-shadow.js
  keeps its own lock. use-rail-recording.jsx and sculpt-stage.jsx stay mounted by App.jsx (three.js `useFrame`).
- Review: widened takes (`tools/oracle/bind/camera-page-widen-takes.mjs <count> <seed>`, `CC_JS_ROOT` a base
  checkout): generated `cameraPerformanceKeys` (long takes past the 600-key retime, bad ranges and fps),
  `framingFromCamera` (null and non-finite), the walk recorder step by step (start twice, stop and cancel out of order,
  clock going back) and the rail take (no or negative smoothing, fps 0 and missing, repeated, skipped and backward
  frames): 6,000 of 6,000 same per seed through the page (seeds 3, 5; 1,500 of each function).

## Lane flip (round 024f): the kernel view is the Studio's viewport

- Merged the twelve lanes of round 024f; where they met: `cc-pose` `bind/rigs.rs` read `stage_characters::CUBE_BODY`,
  which lane view-looks replaced by `figure::look_body` (now the launched look's body, the cube by default); the
  notes' patches applied (dev-finish join, dev-shadow device, dev-surface producers, page-session's tool event and
  view-shadow's measure toggle); both page modules (`src/kernel/cc-kernel.wasm`, `src/kernel/viewport/`) rebuilt once.
- The switch `COZYCLAY_KERNEL_VIEW` is gone (`vite.config.js`, `App.jsx`, `src/kernel/*`): the page always opens the
  kernel's viewport (`view-shadow.js`), every project kind runs on the scene kernel in the page, and the export menu's
  video, the card pictures and Pose mode are the kernel's. The three.js mount is deleted: App.jsx's Canvas subtree,
  `src/viewport-three-mount.js`, `loadThreeMount`, and the modules only the mount imported (`context-chip-tools.jsx`,
  `crane-turn-rings.jsx`, `draft-ghost.jsx`, `fix-original-ghost.jsx`, `lowvis/studio/skin.jsx`, `physics-overlay.jsx`,
  `sculpt-sketch.jsx`, `sculpt-stage.jsx`, `stage-scene-probe.jsx`, `use-webgl-available.js`,
  `viewport-measurement.jsx`, then `pose-key-ghosts.jsx`, `sculpt-part-gizmo.jsx`, `sculpt-part-outline.jsx`).
- Changed from the JS (policy): `picture.rs` draws a timeline with no shot through the seeded shot camera
  (`seed_shot_camera`, ShotRig's medium preset around the active character), where it refused before; the JS page draws
  it through the seed it made before the project opened (around the startup subject). `contact_gaps` answers "not
  measured" (it measured the three.js meshes, which are not mounted); `describe` answers without `tops` / `parts` (its
  readers count those objects as not measured).
- Still loaded: three.js (`window.__THREE__` 187): App.jsx's static graph reaches 118 modules that import it (the
  motion domain, the agent binding, app-stage.jsx, the stage furniture's helpers). Who imports each file and which
  delete lane takes it: the lane's `delete-list.json`.
- Not ported, shown plainly on the default page: the still, keyframe pack, AI reference, storyboard, render pass and
  host stage exports (they read the three.js capture: "The shot renderer is not ready"), `capture_frame` ("No renderable
  shot camera is available"), the lighting check, rail recording and the walk recorder, sculpt mode's turntable, view
  ghosts, the draft ghost and the physics overlay, the rig bounds a model's placement and framing checks read.

### Lane flip, review: the three.js picture rig

- The stills, captures, render passes and drawn-shape measures the kernel does not do in the page yet draw from a
  three.js picture rig again: `src/viewport-three-mount.js` (loaded by `loadThreeMount` after the first render) is
  mounted hidden in a 4 x 4 px box with no pointer input and no editor furniture: the stage atmosphere, finish, lights,
  scene probe, room, set props, the cast (rigs and figure skins), the shot camera and the two capture rigs. The kernel's
  session moves the shot camera; the rig's copy takes its place and lens before each capture
  (`syncShotCameraFromKernel`). `lowvis/studio/skin.jsx` and `stage-scene-probe.jsx` are back for it.
- Back on the default page, the same answers as the three.js page: `capture_frame`, `capture_framing_png` (playhead and
  a named frame), `describe` with tops and parts, `contact_gaps`, the lighting check, closeups, `v4_render`, the plate,
  the depth and normal stills, the keyframe pack and the depth video, on 23 saved projects; the storyboard, the AI
  reference and the host stage pictures draw through the same frame path (not run one by one); the rig character
  bounds wait for the rig again.
- The export menu's video stays the kernel's; a retry draws the document the first attempt drew (the JS redraws the
  request's snapshot), and a frame the kernel cannot draw fails as a render failure.
- Kept from the flip: no switch, the kernel viewport, the kernel's video, Pose mode and card pictures. three.js is
  loaded and one WebGL context is open (the rig); the viewport's furniture the kernel does not draw (ghosts, draft ghost,
  physics overlay, sculpt turntable, rail recording, walk recorder) is still not drawn.

## Lane del-picture: deleting the picture lane's JS

The picture rows of the delete list (92 files) were checked for who still reaches them from a non-test entry (the page
html, `bin`, `mcp`, `tools`, `workers`, `native/kernel/tools`). Ten had only tests left as importers and are deleted:
`annotate-drawing.js`, `annotate-hits.js`, `floor-raycast.js`, `gizmo-claim.js`, `grid-floor.jsx`,
`object-gizmo-parts.js`, `object-gizmo.jsx`, `plan-cast-ring.jsx`, `planview.jsx`, `store/runtime-adapters.js`
(the kernel view draws the plan board, the grid and the gizmo; cc-view `handles/`, `furniture/`, `scene/grid_floor.rs`).
Tests only of those modules went with them (`verify-annotate-drawing`, `verify-gizmo-claim`,
`bus/verify-objects-gesture-undo`, `bus/verify-document-store-runtime`); the source pins of the others were dropped.
`App.jsx` lost the bindings the flip left unread (the character, camera and light gizmo proxies, the follow-camera
flag, the rail recording alias, the plan zoom fit and others) and `stage-gizmo.js` the exports nothing imports now.

Kept, with who needs them: `shot-lens.js` (oracle tools `bind/camera-*.mjs` only); the hidden three.js picture rig
(`viewport-three-mount.js` and the stage, light, finish, room, sky and capture files it mounts) for `capture_frame`,
`capture_framing_png`, the render passes, the keyframe pack, `renderFrameBuffer` and `contact_gaps`, which have no
kernel replacement in the page yet; and every file `App.jsx` still calls at run time.

Review: `stage-gizmo.js` also lost `characterGizmoView` (only `test/verify-root-path.mjs` called it; the page draws the
character gizmo from cc-view `handles/stage_gizmo.rs`), with that test's gizmo section; `test/bus/verify-objects-metrics.mjs`
no longer reads the deleted `object-gizmo.jsx` (it held 0 of the 22 handler sites it counts).

## Lane plan-picture: the agent's tool pictures on cc-gpu, the CPU box renderer deleted

- The plan (`render { view: "plan" }`, `frames` and `video --view plan`, `eval look=plan`) is the Studio's picture of
  the document drawn from above by cc-gpu: the same chain as a shot picture (`cc-viewport/src/picture.rs`, the
  capture's layers, looks, sculpt meshes from cc-shape, effects, lights and shadows, the finish look) through an
  orthographic camera turned as the Studio's plan camera is (+x right, +z toward the bottom), 24 m up (higher when
  something stands higher), no fog. `cc-viewport/src/tool_picture.rs` makes the camera; it is framed on the floor the
  kernel's plan framed (`cc-kernel/src/plan.rs` `plan_frame`: the measured set, box people, movers and rig part boxes
  at the frame, a 10 % margin, at least 2 m), so a plan frames what it framed before and now draws each sculpt with
  its parts, each effect, each figure and every page-made record.
- A given camera (`render { view: "camera", camera: { eye, quaternion, fovDeg, near?, far? }, fade?, only? }`):
  renderFrameBuffer's view (stage-capture.jsx `renderView`: the frame's shot camera cloned and placed; `fade` as
  capture-fade.js `withFaded`, 0.18 of the opacity, no depth write; `only`, the closeup's staging, draws those records
  alone). The page module has the same entry, `picture(doc, picture)` in `web.rs` (async, the page's WebGPU device);
  the page does not call it yet: `renderFrameBuffer` (closeups, lighting check, verify_result's own cameras, the v4
  render tool) still draws on the hidden three.js rig.
- The sheet's layout (`sheet`, its digit font) and the PNG writer moved unchanged into cc-kernel (`sheet.rs`,
  `png.rs`). Crate `cc-render` (the CPU box renderer, its `coverage` and `check_views` example, its figure boxes) is
  deleted: nothing else used it. A kernel without installed pictures (the WASM module, the kernel's tests) now refuses
  the plan as it refuses a shot ("this build of the kernel draws no pictures ...").
- `COZYKERNEL_PICTURES_LOG` lines carry `tool: "kernel-plan-cc-gpu"` for a plan and `tool: "kernel-camera-cc-gpu"` for
  a given camera (cc-cli `pictures.rs`). The binary keeps its GPU renderer to the end of the process (dropping a Metal
  queue while thread locals were torn down aborted `cozykernel render` with exit 134 after the file was written).
- Texts a model reads (rule 7): the notMeasured rows (`cc-measure/src/drawn.rs`, `body.rs`) and the human project's
  instruction (`bin/agent/box-script-spec.mjs`) say the plan draws sculpt parts, effects and figures; the row of a shot
  with no key names only the pictures through a shot.
- Measures: `crates/cc-cli/examples/plan-drawn.rs` (the plan's draw list against the timeline picture's: records,
  sculpt meshes, particles, ribbons) and `camera-same.rs` (a given camera at the export camera against the frame's
  picture).
- Review: `fade` matches scene object ids only (`withFaded` reads `userData.sceneObjectId`; a figure was faded before),
  and `only` keeps a figure's items only when it lists the word "character" (`within`'s `ownerOf`; before, by the
  figure's id). `camera-same.rs` also draws `only` with every object and "character" (same bytes as no `only`) and
  `fade` of every object; `plan-drawn.rs` also lists the records drawn wholly outside the plan's floor rectangle and
  those its edge cuts (kernel-arm documents: 0 of 600 frames; Studio documents of 024d: 190 of 453 frames, a limit).

## Lane page-capture (round 024g): the page's stills and captures from the kernel

- `crates/cc-viewport/src/capture.rs` (new): a still is the export's list (`export.rs export_list_cam`, the picture chain of
  `picture.rs picture_draw_cam` with the cards lettered) of the page's project document at a frame, drawn through the
  export camera of the frame (`view` "shot" / "timeline", `shotId`) or a camera the page gives (position, quaternion,
  fov, near, far: the shot camera as the viewport's session holds it, a framing record, a verify view's eye), at the
  output's aspect; `fade` draws scene objects see-through (capture-fade.js `withFaded`, opacity x 0.18, no depth
  write); `pass` "normal" / "depth" (`depthCurve`, `depthRange`) draws cc-gpu's data passes (`GpuRenderer::pass_texture`,
  new beside `color_texture`: the page reads a texture back with the browser's asynchronous map). The probe is
  stage-capture.jsx `captureMcpFrame`'s assertions measured on that draw: each character's drawn box (items cc-view
  marks with its `characterPick`), camera-plane and floor numbers, and a 32-pixel grid of rays (three's
  `Ray.intersectTriangle`, the material's side) against the drawn scene objects. Entry points: `capture_draw`,
  `capture_probe`, `capture_last` (sign `kernel-capture-cc-gpu`), on the export's device and its open documents.
- `picture.rs` and `export.rs` are split at the camera (`picture_draw_cam`, `export_list_cam`, `draw_owners_cam`): the
  export camera of a frame is one caller of the same draw.
- `src/kernel/capture-kernel.js` (new): `openCapture` / `withCapture` / `captureStill`, `sessionShotCamera`,
  `framingCamera`, `rowsToPng`, `captureMcpFrame`; QA hook `globalThis.__cozyclayKernelCapture` (draws by pass, probes,
  redrawn). Rows come back bottom first (half floats for the curve "ratio"), as the rig read them, so the page's
  encoders and depth-plate.js take them unchanged. A colour picture with no opaque pixel (a device the browser lost:
  seen on Vulkan after a video export ran the GPU out of memory) is drawn once more on a new device (`export_reset`,
  new in export.rs), then refused. wgpu's WebGPU backend frees nothing on drop: a capture's picture and read-back buffer
  and an exported frame's texture are destroyed once read; the pass graph's own targets are not (cc-gpu `graph/`).
- Moved to the kernel in App.jsx: `capture_frame`, `capture_framing_png` (playhead, named frame, hidden tab),
  `captureShotFramePng` (keyframe pack ends, storyboard, AI reference beats, live `--frames`), the render pass stills
  and the plate, the depth (and other pass) video with its surveyed plate, the host app's pictures and videos, the
  Send-to-AI frames (`generate`), the embed's framing capture, the `v4_render` cells. An export draws the request's
  document (`captureDocument`: a retry draws what the first attempt drew) through the camera `applyExportFrame` used
  (`exportFrameRequest`: the shot that owns the frame, else the request's framing, else the shot camera now). The
  shelves' card pictures default to the kernel's (`sculpt-shelf.js`, `made-autosave.js`).
- Deleted: render-passes.js `renderPass` and its three.js materials (the pass is cc-gpu's `passes.rs`), stage-capture.jsx
  `captureMcpFrame`, depth-plate.js's 8-bit still branch (the kernel reads half floats back), the export jobs' rig
  targets (`createExportCapture` per export). render-passes.js no longer imports three.
- Still on the rig (it stays mounted; lane flip removes it): `renderFrameBuffer` for the lighting check (its light facts
  read the rig's scene), closeups (`within` stages the rig's scene) and the contact sheets of `studioVisual` (synchronous
  callers in the verify path), and Pose mode's image (`capturePoseImage`, a view offset and the pose fade, read at once
  by the pose panel). The rig's draws are counted on `globalThis.__cozyclayRigCalls`.

## Lane page-overlays: the motion overlays and the figure looks in the kernel view

The viewport's overlays of the active character's motion are drawn by the session (cc-view `page/overlays.rs`), as
furniture kinds laid last in the draw (`furniture::Kind::{ViewGhosts, DraftGhost, PhysicsOverlay}`, no ray):

| overlay | JS original | port |
|---|---|---|
| view ghosts | `view-ghosts.jsx`, `ghost-set.js` GhostSet (slots, depth twins, carried records) | `page/view_ghosts_draw.rs` (the skin: cc-pose `rig_model`, handed over by cc-viewport `overlays.rs`) |
| draft ghost | `draft-ghost.jsx` (one slot on the draft's clock, the label over the head) | `page/overlays.rs` `draft_drawn` |
| physics overlay | `physics-overlay.jsx`, `physics-overlay.js`, `motion3/physics-view.js`, `physics-trail.js` and the motion3 QA they call | `page/physics_overlay_draw.rs`; the numbers in cc-viewport `physics_view.rs` (over cc-pose's motion3 skeleton) |

The page hands its settings over with the `view.event` type `overlays` (`page/slots/input.rs`): the bind slot
`src/kernel/bind/overlays.js` sends the ghost setting (view-ghosts.js), the physics setting
(physics-overlay-settings.js), the draft ghost's switch, the latest draft (agent-progress.js, its compiled take as
numbers and draft-ghost.js `draftLabel`), the page's clock while a draft shows, and the active character. The launch
look: view-shadow.js calls `view.launch` (cc-viewport `overlays.rs`: figure.rs `set_launch_value` and
`set_page_figure`, the page's `?figure=`) before `view.open`. The matcap material without a texture is cc-gpu program
slot 5 (`graph/programs.rs`).

Measure (`tools/oracle/bind/overlays-record.mjs` on a three.js tree, `overlays-list` example, `overlays-compare.mjs`,
`overlays-sheet.mjs`, `overlays-page.mjs`): see the lane's diff report. Deleted: `src/motion3/physics-view.js`,
`src/motion3/physics-trail.js` (only a test imported them; its setting section kept). Kept: `ghost-set.js`
(`studio-motion-visual.js` renderWithGhosts, the contact sheet's ghosts on the hidden picture rig), `view-ghosts.js`,
`draft-ghost.js`, `physics-overlay-settings.js` (the settings the page and the commands keep; the slot reads them).

Review of lane page-overlays: `physics-trail.js` (springTips, tipTrails) is ported in cc-viewport `physics_view.rs`, so a
spring object's trail is drawn. The example `physics-all` writes the physics view's numbers (comAt, supportAt,
tipTrails, airArcs) of every character take of a folder of documents at every frame, for a comparison with the JS
original on the same documents.

## Lane page-modes: Sculpt mode's turntable, the rail take and the walk recorder on the kernel view, the lock retry

What page-camera left unbound now runs on the kernel view (cc-view `camera/page_modes.rs`, through `view.camera` on the
viewport's own session; `src/kernel/bind/camera.js` `modeCall` and its named calls, the session given by `install`).

| mode | Rust (cc-view `camera/`) | page |
|---|---|---|
| Sculpt mode's turntable camera: orbit (three-stdlib OrbitControls as sculpt-stage.jsx mounted it: min 0.3, max 40, no damping), the spin while a run works until the first grab, the refit on target / view button / size step, `fitVisiblePane` each frame | `orbit_controls.rs`, `sculpt_turntable.rs` (`sculpt_stage.rs`'s fit) | `src/use-sculpt-turntable.js` (App.jsx mounts it): the turntable's camera stands in the main pane for the editor eye while the mode is on, its orbit takes the canvas's pointer and wheel, the editor eye is given back on leaving |
| the rail take (use-rail-recording.jsx) | `use_rail_recording.rs` (page-camera) | ticks on the page's animation frame while the take runs (no `useFrame`, `RailRecordingRig` deleted), shows its angle on the kernel's shot camera (`shotShow`), held from the shot rigs (`shotHold`: the session's `interrupted`, App's `isInterrupted()`); the viewport's navigation is off for the take |
| the walk recorder | `camera_performance.rs` (page-camera) | samples the kernel's shot camera (`shotLook`: position, lens, YXZ look); during the take the canvas's input flies the shot camera (`walkEye`: FlyControls on the shot camera, WASD with the frame's real delta) and the rigs leave it |
| FlyControls' navigation pointer lock: at most two requests per hold, the retry on the first move after a denial, a capture lost while a lock is pending or held ignored, a late grant handed back, the lock going ends the hold, Escape during a hold stopped from the App | `nav_lock.rs` | `src/kernel/view-shadow.js` asks the kernel on press, move, release, lock change and error, lost capture and Escape; `setMode({ divert, navigation })` lets a mode take the input or turn the navigation (and its lock) off |

Measure: `native/kernel/tools/oracle/bind/modes-record.mjs` records the JS in Node over the 87 screen cases (three
repeats each): three-stdlib's OrbitControls with sculpt-stage.jsx's props, grab and frame order for every case's
sculpt and recorded mouse gestures (261 runs, 35,775 steps), and the page's own `FlyControls` (controls.jsx, mounted
with stand-ins for React and react-three-fiber, `modes-hooks.mjs`) under seeded browser lock answers (261 runs,
39,746 steps). Native: `CC_PAGE_MODES=<dir> cargo test -p cc-view --lib page_modes_corpus` (75,521 of 75,521). Page:
`node native/kernel/tools/oracle/bind/modes-page-replay.mjs <dir>` (the turntable through the page's
`sculptTurntable` on a session, the editor eye read back each step; 75,521 of 75,521). The page itself: the lane's
page check (headless Chrome, a test double for the pointer lock).

Changed outside the new files: `page/session.rs` (`interrupted`, three lines), `page/slots/camera_modules.rs` (the
session handed to page_modes), `camera/mod.rs` (module lines), `src/kernel/viewport/` (rebuilt), `view-shadow.js`
(the lock and `setMode`), `use-rail-recording.jsx`, `App.jsx` (the hook mounted, the unused `camRef` option dropped),
`test/verify-camera-record-lifecycle.mjs` (the take's frame callback and shown angle from the kernel stand-ins).
Not ported: the turntable's picture (the sculpt alone, its floor disc and ring, its lights, the clay lump, the part
flash and outline: the main pane draws the whole scene from the turntable camera), the part pick and the part gizmo,
touch orbit, look-through navigation outside a walked take (the session's FlyControls still fly the editor eye then,
and the session's fly frames have no delta), the framing commit a look-through fly makes in the JS.

## Join of round 024g (lane flip): the lanes met, what still holds three.js in the page

- Merged on `22cbeb65`: dev-toon, dev-off, plan-picture, page-capture, page-measure, page-overlays, page-modes,
  pose-rest, lang-span. Where two lanes added at the same place, both parts are kept: the end sections of this file,
  `CONTRACT.md` and `CONTRACT-HUMAN.md`; `cc-viewport/src/lib.rs` (`tool_picture`, `overlays`, `physics_view`);
  `cc-view/src/page/session.rs` `Studio` (`overlays` and `interrupted`); `src/kernel/view-shadow.js` (`launchValues`
  and `navLock`, `name` and the camera modes). The generated page module (`src/kernel/viewport/`) and
  `src/kernel/cc-kernel.wasm` are rebuilt from the joined crates (cargo 1.96, wasm-bindgen 0.2.130).
- The off-look lane's producer patch (`cc-viewport` `list.rs`, `export.rs`: a record's preset, its tint, its opacity,
  the bare-stage reflections, the card pictures' minted looks) is applied. The toon lane's producer patch is not: it
  ported the same four JS behaviours (shared-sculpt.js tintSculpt, pose-fade.js applyPoseFade, primitive-look.js
  usePrimitiveLook, the sculpt clone's lost pattern) at the same place, and the two cannot both run (a record would be
  tinted and faded twice). The off-look lane's is the larger port (it adds reflectWhenBare and the card pictures).
  Measured on the joined tree (box, Vulkan): 600 of 690 stills pass (toon 484, off 83, plain 33), mean of means 0.974,
  every still's mean equal to the off-look lane's review run, 0 base passes lost.
- The page with the kernel view and no switch (Mac, headless Chrome, WebGPU): 87 of 87 corpus projects open, pick and
  orbit 87, playback 87, move 67 and Pose mode 54 (the 20 and 33 others fail the same way on the base page: the
  scripted press misses handles drawn off screen, box projects show no Pose tab), page errors 0. Pose edit on 8 pose
  projects: drag 7, K 8, Apply range 7, the saved document after the fixed drag equal to the base page's JS
  `ikPreviewApply` 8 of 8. Export video 7 of 7 by `kernel-export-cc-gpu`. Captures on 13 projects against the base
  page's three.js rig: stills pass 13 of 13 for every still kind, v4_render 8 of 13 (page-capture's faded cell).
- The hidden three.js picture rig stays, and only for these paths, measured by failing the rig module's request on
  the same 13 projects: verify_result's lighting check ("The shot frame could not be rendered: The shot renderer is
  not ready"), the closeup, the contact sheet, and Pose mode's image (the panel shows no frame). Their callers read
  the picture synchronously (`studio-lighting-check.js`, `studio-closeup.js`, `studio-motion-visual.js`,
  `panels/PoseImagePanel.jsx`) and the lighting check and closeup read the drawn three.js scene; the kernel's picture
  is asynchronous. Without the rig every other capture is the same image, byte for byte (117 of 117).
- three.js is still loaded: 82 files under `src` that the page imports statically import three (21,441 lines), with or
  without the rig; at open the page fetches 20 pre-bundled three chunks and 90 src modules importing three. Count of
  `src` files importing `three` itself: 93 before the round, 89 after (render-passes.js, first-hit.js, tops.js,
  gaps.js); counting `@react-three/*`, `three-stdlib` and `three-mesh-bvh` too: 100 before, 95 after (the same four, and
  use-rail-recording.jsx, which no longer imports `@react-three/fiber`).
  `024g/delete-list.json` lists each remaining file, who imports it, how the page reaches it and its delete lane.

## Picture deletions after the join

- Deleted: `stage-editor-gizmos.jsx` and `rail-dot-drag.js` (re-exported by `app-stage.jsx`, mounted by no component:
  the kernel view draws the editor furniture, cc-view `furniture/*` and `handles/rail_dot_drag.rs`), `made-thumb.js`
  (card pictures are drawn by `src/kernel/bind/export.js`, cc-viewport `thumb_list`), `shot-lens.js` (`shotWithLens`
  is answered by `view.camera`, cc-view `camera/shot_lens.rs`), `lowvis/engine-m3/engine.js` and its build tool. The
  oracle recorders no longer record made cards or `shotWithLens` from JS; the references already recorded stay.
- The built page's code is the same in 870 of 871 kept src modules; the other differs only in a worker file's hashed name, which carries the build folder's path. Export video on
  7 projects: the same frame counts by `kernel-export-cc-gpu`, 0 page errors.
- Left by this deletion, not on the delete list: `lowvis/engine-m3/{author,scene}.js` and `specs/*.js` import only
  each other.

## Lane undo (round 024h): undo and redo after kernel edits, on documents of any size

- Why undo failed after a kernel edit, three causes, each fixed in general:
  - `src/kernel/scene-kernel.js` `keepJournal` closed and opened the live kernel session again (its history gone)
    whenever the whole journal did not fit the room the browser's storage leaves it: room = min(2,000,000, 5,000,000
    - 2 x the page's own storage keys), in characters. A project whose own save takes 2.5 M characters or more has
    no room, so every edit started the history again (both large pose-corpus projects, 4.13 M and 2.15 M); a small
    one started again once its journal passed 2 M characters. Now the live history lasts until the page is closed,
    whatever the room. The storage keeps the whole journal when it fits, else a journal that starts at the document
    as it is now (made on a side session), else none (`journalKept()`); a reload continues from the same document.
    Once the journal has passed the room the page lets go of its copy (`journalChars()` still counts it); a patch
    the kernel's check refuses then starts the history again at the page's document.
  - `src/kernel/view-shadow.js`: Ctrl/Cmd+Z went to the viewport session as well, whose model of the page's history
    (cc-view `handles`: objects, cast and stage owners) has no motion owner; its step (often the move before a pose
    edit) was then written over the page's stores. Now the page's own history answers the key, as on the JS
    viewport, and the session takes the page's document through `view.commit` (bind/panels.js). A gizmo drag still
    held keeps the old path: the session settles it first, as object-gizmo.jsx did.
  - `src/kernel/pose-kernel.js` `showLayers`: the motion layers and the shots that follow a take were two page
    edits; one undo took back only the shots. They are one composed page edit now.
- Rust: the restart was the page's; cc-doc and cc-kernel are unchanged (`Store` keeps at most `UNDO_LIMIT` states).
  `cc-wasm` `journal {}` now hands over and drops the lines it wrote (it counts them in `written`): with the live
  history no longer closed, the module would otherwise hold every line of the page's life a second time (a pose edit
  on the largest corpus project writes about 6 M characters). The committed `src/kernel/cc-kernel.wasm` is rebuilt by
  the join.

## Old engine importers, third 2 of 3: the page's rig reads on the kernel

- The viewport module answers the rig reads the page's plain modules made through `src/motion3`: `rig.skeleton`
  (`skeletonFor`), `rig.fk` (`fk`, with `turns` the joints' quaternions by `quatFromMat`), `rig.register`
  (`registerRig`), `rig.baked` (`applyBaked` as the writes it makes) and `rig.file` (the shipped rig files), over
  cc-pose's ports (`cc-viewport/src/rig.rs`). `rig_points` (web.rs) is `fk`'s P without JSON, for readers that pose a
  take once a frame. The page's glue is `src/kernel/rig-kernel.js` (loaded with the viewport module, synchronous).
- Moved onto it: `camera-direction.js` (cast body points), `motion-v4/editor/install-action.js` (`motion.v4.install`,
  the lowvis install), `domains/motion.js` (a take's merged fixes), `effects/attach-history.js`, `rig-model.js`,
  `workflow/AgentHostedDemos.jsx`, `tools/motion3/extract-body.mjs`, `tools/tutorial/episodes/first-video.mjs`. The
  take reads (`commands/elements/take-read.js`, the spec id) and the agent's object tracks (`studio-agent-motion.js`)
  keep their few lines of take-format reading inline.
- Registered rigs: an imported character's rig is registered by `character-rig.js` through `src/motion3`; until it
  registers through `rig-kernel.js` `registerRig` as well, the kernel answers no skeleton for an imported model.
- Measured on the 98 saved takes of the pose corpus: skeletons, rig files and registered rigs equal; `fk` P and R
  equal on 28,680 of 28,680 frames; `applyBaked` equal on 588 of 588 patch sets; `quatFromMat` within 4.5e-16.

## Lane plan (round 024h): the plan is the Studio's plan diagram

- `render { view: "plan" }`, `eval look=plan`, `frames { view: "plan" }` and `cozykernel video --view plan` draw
  `src/plan-diagram.js` (`planDiagramLayout`, `drawPlanDiagram`: the picture behind `capture_plan_png` and
  verify_result visual "plan"), ported one to one in `cc-viewport/src/tool_picture/plan_diagram.rs` (with
  character-name.js `characterName`, studio-geometry-facts.js `shotCamera`, `primarySubjects`, `axisSubjects`,
  `sideOfAxis`) and painted by `tool_picture/canvas.rs`, the few 2D canvas calls it makes, on the CPU. The state is
  capturePlanPng's built from the document: the active scene's stored objects and cast, its shots, the frame, and the
  frame's export camera (`picture.rs export_camera`) as the live shot camera under the playhead. The installed
  pictures draw it (`cc-cli/src/pictures.rs draw_plans`, one frame a core), so a kernel without them refuses it as
  before; the GPU device is not opened for a plan.
- Deleted: the top view drawn on cc-gpu (`View::Plan`, `tool_picture::plan_camera`, its footprint fit and its
  orthographic projection in `picture.rs`), the frame it was fitted to (`cc-kernel/src/plan.rs plan_frame`) and its
  measure (`cc-cli/examples/plan-drawn.rs`). The page module's `picture` no longer takes `{ plan }`.
- The kernel arm asks its plan at 1280 x 720 (`bin/agent/box-kernel-tools.mjs`), the size `capture_plan_png` draws.
- The objects are read as the page holds them once it opens the document in the one field the plan reads that the page
  measures again: a text record's footprint (normalizeSceneObject -> text-record.js `textFields`).
- The occluder rows (blocked sight lines) are answered with the page's `ports` as `tool_picture/plan_occlusion.rs`
  ports them: studio-agent-commands.js `entityWorldBounds` over App.jsx `studioBounds` (a rig figure's posed rig
  through cc-measure `page_rig`, a capsule figure's box, an object's box on its route or the bone it rides),
  studio-geometry-facts.js `occludersOf`, solid-contact.js `contactBody`, motion3/sightline.js `entry`, and
  solid-shape.js `solidOf(record).hits` (a sculpt's drawn parts, the see-through ones left out, and the round
  primitives' geometries, each triangle tried as the page's ray test tries it). A loaded model hides by its box (the
  kernel loads no model file). The legend has the page's "blocked sight line" row again. The JS stays:
  `src/plan-diagram.js` is still imported by App.jsx `capturePlanPng`, which draws the page's own live state.
- Measure: `cc-cli/examples/plan-diagram.rs` writes each corpus frame's picture and its canvas calls; the lane's notes
  hold the recorder of the Studio's own captures and the comparison. Against the three.js Studio's captures of the
  picture corpus (200 documents x 3 frames, 597 compared): every canvas call the same (paths within 2e-4 px) on 583,
  the legend on 597. The 14 others: 11 where a figure playing a take has other posed bounds than the page's rig (the
  sight line ends elsewhere, or the share hidden crosses one half), 3 where the page kept the cast of the document
  before (it drew a person the document does not have).

## The hidden three.js rig removed (lane tr-rig, round 024h3)

- The page no longer mounts the hidden three.js rig (`src/viewport-three-mount.js` and the 28 files only it reached:
  props, room, stage sky and lights, the characters and their skins, the capture and camera rigs, sculpt geometry,
  material looks, effects, imported meshes and rigs). The kernel view already drew all of it.
- Its readers moved to the kernel: `rigs` holds `src/kernel/rig-kernel.js` `castRig(id, model)` records
  (`{ id, model, skeleton }`, the kernel's skeleton of the model; an imported character's adapted rig registered
  first), reported once per model or scene load as the mounted character reported its clone, so the rig-ready mark
  and the waits keep working. The shot camera is the viewport session's (`src/kernel/bind/camera.js` `shotCamera()`
  over `shotLook`, written by `placeShotCamera()` over `shotShow`). A carried prop's frame is `measure.attach`; where a
  prop is drawn is the new `measure.world` (cc-measure page.rs `object_world`: the matrixWorld of the group marked
  `sceneObjectId` in cc-view's `graph_at` at the session's playhead, props.jsx SceneObject `world()`).

## The motion compile on the kernel (node bind, round 024j)

- `motion.v3.*` gains the compile and the reads that compile (crate cc-kernel `motion_compile.rs`, over cc-motion v3
  with its real seams: `bound::Ports`, `bound::Compiled`): `compileJob` (compile-job.js runCompileJob; `flag` adds the
  QA flagged blocking or warning on the compile's own frames), `compileTake` (take-source.js compileTakeSource for a
  spec source), `ensureRig`, `describe`, `describeMany`, `keyObject`, `expandUse`, `normalizeCompileArgs`, `peopleOf`,
  `bricksCompile` (what a compile answers the MotionBricks fill), `solePoints`, `specStore` and `repairWatch` (their
  state per module instance, named by a handle). `src/kernel/motion-v3.js` wraps each; a take comes back with its
  typed arrays.
- The page's compile worker is `src/kernel/motion-compile-worker.js` (the kernel module loaded in the worker);
  `src/commands/motion3-compile.js` runs the same call on the calling thread where no worker runs.
- The browser module has a clock: cc-wasm imports `cc.now_ms` (kernel-wasm.js gives `performance.now`), so the
  compile's `ms`, repair, thinning and hint time limits are the page's, as the JS's were.
- compiler/seam `HoldHook` has `as_any`: the readers of the hook's own members (entry, attachAt, grips, curveIn) reach
  object_keys::HoldHook through `bound::hold::with_held`.
- The rig data the Rust reads moved from `src/motion3/rigs/` to `native/kernel/crates/cc-motion/rigs/`.
- Compared once in Node (the JS runCompileJob against `compileJob`): the four describe examples on both rigs, plain
  and with repair, and the foot-collide stairs fixture with and without its clear fix: tracks within 1e-12, the same
  QA groups, blocking flags, repair and thinning. The only differences are in observations text where frames tie to
  1e-14 (which frame of an all-zero gap, which frame a met goal names).

## Unreached page files, the ik capability, the annotated picture, the tour's navigation signal (lane tidy)

- `src/nav-signal.js` (announceNav; its caller, FlyControls, is cc-view `camera/controls.rs` since) -> cc-view
  `camera/nav_signal.rs`: controls.rs announces a fly, pan or orbit press, a newly held walk key (not shift) and a
  dolly; `view.event` answers them as `nav` and `src/kernel/view-shadow.js` dispatches each as the `cozyclay:nav`
  window event the first-open tour (studio-tour.jsx) finishes its steps on.
- The entity row's `capabilities.ik` (studio-app-binding.js; was `rig.userData.poseBind`, the three.js rig's bind
  stamp) -> cc-pose `bind::rigs::posable(model)` (Pose mode builds a rig for the model, and every rig it builds
  carries the bind), viewport method `rig.posable`; `src/kernel/rig-kernel.js` castRig carries it as `posable`.
- The annotated picture Send attaches with marks (context-chips.js `registerAnnotatedCapture`, whose three.js
  registrant went with the mount) -> cc-viewport `annotate.rs`, wasm `annotate_view`, registered by view-shadow.js
  through `src/kernel/annotate-kernel.js`: the main pane as last painted, the marks drawn in through the active
  camera, scaled to at most 1280 px wide, the numbers painted on. Changed: the editor furniture shows (the picture is
  the view as painted), the numbers are in the bundled typeface.
- Deleted, unreached and unused (their parts in the kernel already where any): `src/euler-xyz.js` (cc-view
  `handles/three.rs`), `src/lowvis/grip.js` (cc-viewport `lowvis_viewer.rs` `hand_grips`), `src/lowvis/engine-m3/`
  (author, scene, specs; no importer), `src/lowvis/kick-cc-free.js` with `tools/lowvis/kick-cc-free.mjs` (one scene's
  spec and its builder).

## What the device keeps between draws (lane fix-export, round 024k)

- cc-gpu `kept.rs`: the vertex and index buffers of a list's meshes (per vertex layout: the scene pass, the finish
  prepass, the shadow maps), its textures, its background cubes and the meshes' bounding spheres are kept under their
  content (a 128-bit hash of the bytes) and the device, and handed out again while the same content is drawn, as
  three.js keeps a geometry or a texture on the GPU and its bounding sphere on the geometry. Before, every pass of
  every frame uploaded, mip-mapped and measured everything again: the Export menu video of a scene of 30 made objects
  (184 sculpt meshes, 82 pattern textures) took about 1.9 s a frame at 1920 x 1080.
- A frame is `kept::frame(device, list, body)`: `graph::draw` and the device's non-graph draws (`draw_target`) open
  one. The list's keys are hashed once per frame; what a device's frame did not draw is destroyed when its next frame
  begins. Each renderer owns its uploads, pass objects and targets. Dropping it (including export_reset) drops them.
- Use `GpuRenderer::picture` for a stage, tiled preview or readback. Keep the handle through submission of the last
  command reading it, then drop the handle so the next frame can reuse the texture. Use `color_texture` or
  `pass_texture` to take ownership. A caller of `graph::draw` owns the full frame.
- A pass that draws a copy of the frame's list with other materials, items or look (glass panes, the depth veil, the
  finish's beauty list, the composite's furniture) wraps it in `kept::Copied::of(list, copy)`: the copy reads the
  frame's keys. A new pass that copies the list and changes its meshes or textures must not wrap it.
- The puff atlas of the effects (`effect_meshes::puff_atlas`, no inputs) is made once per thread.
- The pictures log (`COZYKERNEL_PICTURES_LOG`, cc-cli `pictures::log_line`) carries what drew a range on the line
  itself (sign, backend, adapter, driver, deviceType, or refused) and the frames the range drew, beside the whole
  record under `renderer`.

## The Studio's motion writer on the kernel (bin/agent motion-run, motion-refit, motion-engine, motion-left)

- The writer's tool of the Studio's motion run and of the refit is the kernel's `compile.*` (told.rs Tools, cc-told
  pi/compile_tool.rs), in one `cozykernel serve` process per sidecar that opens no session (motion-engine.mjs
  `writerKernel`, started when a tool opens); the host keeps the writer's model session (src/lowvis/pi/harness.mjs).
  Who owns the document does not change (COZYCLAY_KERNEL).
- Plain reads, no session, kernel module and process alike (told.rs `plain`): `told.off {}` -> `{ off }` (the engine
  steps a run can switch off, cc-told pi/prompt.rs OFF), `told.hasMissingLine { text }` -> `{ has }` (pi/placed.rs),
  `told.sceneShapes { scene }` -> `{ shapes }` (pi/shapes.rs). Node reads them through src/kernel/cc-kernel.wasm
  (motion-engine.mjs `toldRead`).

## The sculpt recipe, reports and compare on the kernel (lane sculpt, round 024m)

- cc-viewport `sculpt.rs`: the viewport module's `sculpt.*` methods, each one cc-shape function with the JS's answer
  shape: `constants` (shapes, shape keys, limits, mirror suffix, example parts, view weights), `normalize`, `patch`,
  `normalizeKeeping`, `patchKeeping`, `expand`, `bounds`, `standingBox`, `repeatCopies`, `refusalPath`,
  `refusalExample`, `buildReport`, `surfaceReport`, `viewPolygons`, `referenceMask`, `compare`, `bestView`,
  `scoreReference`, `scoreViews`, `rankingRow`, `outline`, `viewWeights`, `viewOfYaw`, `blueprintViews`, `cropPanel`,
  `framing`. Pictures cross as `{ width, height, rgba }` (base64); an answer's picture `data` and mask `mask` arrays
  come back as base64 text. Glue: `src/kernel/sculpt-kernel.js` (the page, the MCP server and the sidecar).
- cc-shape `blueprint.rs`: the picture half of `sculpt-blueprint.js` (`cropBlueprintPanel`, `cropBlueprintViews`);
  `sculpt.rs` `sculpt_framing` is `sculptFraming` of `sculpt-mode.js`.
- Deleted: the 20 engine files of `src/sculpt-*.js` (recipe, recipe-read, recipe-partial, shapes, shapes-curved,
  shapes-loft-convex, loft-rings, curve, noise, repeat, cutters, matrix, part-fields, surface-fields, scatter-shape,
  compare, views, report, refusal-path, shape-examples). Kept and calling the kernel: blueprint (prompt text),
  mode (panel state), run, run-text, shelf, shelf-file, sketch-state.
- Changed: a seed word is kept as written, not in NFC (cc-shape `read_seed`); a picture whose bytes are fewer than
  width x height x 4 is refused instead of read past its end; a negative report limit is 0.

## Lane rest: sheets, cutouts, the poser's input

| JS | Rust | page glue |
|---|---|---|
| `src/studio-contact-sheet.js` (sampling, grid, tile side, build) | cc-viewport `contact_sheet.rs` (`sheet.frames`, `sheet.grid`, `sheet.tileSide`, export `contact_sheet`), with `v4_sheet.rs` box filter, dots (export `sheet_dots`), tiling | `src/studio-contact-sheet.js` (same export names, each a kernel call) |
| `src/studio-closeup.js` (pane tiling, row turn, dividers) | cc-viewport `contact_sheet.rs` `closeup` (export `closeup_sheet`) | the labels stay canvas text (browser font, `measureText`) |
| `src/matte.js` (grown mask, paint, rim trim, feather, edge clean-up, bounds, crop, mask picture) | cc-viewport `matte.rs` (exports `matte_cut`, `matte_mask_rgba`, `matte_mask_of`) | `src/matte.js`: decode, PNG encode, asset record |
| `src/matte-editor.js` (preview base, violet composite, layer, strokes, history) | cc-viewport `matte.rs` `Editor` (`matte.*` methods, exports `matte_open`, `matte_view`, `matte_layer`, `matte_set_mask`, `matte_close`) | `src/matte-editor.js`: canvas, pointer, zoom, pan |
| `src/poser/encode.js`, `handles.js`, `mat3.js`, `ui/handle-state.js` | cc-pose `poser.rs` (`poser.handles` for the panel) | `src/poser/ui/PoserPanel.jsx` reads the handle table |

## The motion writer's session on the kernel (lane harness, round 024n)

- `src/lowvis/pi/harness.mjs` keeps the model session, the tool loop and the run record (with `audit.mjs`,
  `run-counts.mjs`, `wire.mjs`: bookkeeping of the session). Every text and table of the engine it used comes from the
  kernel module (src/kernel/cc-kernel.wasm through bin/agent/motion-engine.mjs `toldRead`): `told.variants`,
  `told.prompt { variant, off, body, look, assist }` -> `{ text, sections, features }` (cc-told pi/prompt.rs
  `system_prompt`, `sections_of`, `features`; `assist` is LOWVIS_BALANCE_ASSIST=1 of the session's process, as the JS
  read it), `told.manualParts { scene, spec, bodies, variant, off }` -> `{ names, lines }` (pi/manual_parts.rs),
  `told.manualPart`, `told.fieldsOf` (pi/placed.rs), `told.shapedIds` (pi/shapes.rs). Its motion tool is the caller's
  (`compileTool`, the kernel's `compile.*`); without one runScene throws (the JS tool fallback is gone).
- bin/agent/motion-facts.mjs `factsOf` and motion-sides.mjs `sidesOf`, `sideLine`, `travelsOf`: `told.factsOf`,
  `told.sidesOf`, `told.sideLine`, `told.travelsOf` (cc-told agent/motion_facts.rs, agent/motion_sides.rs), one
  synchronous call of the kernel module each (loaded with the file). `told.clip { spec, scene }`: the engine's clip as
  the motion tool writes it, for hosts and tests with no tool.
- The engine's manual (the SPEC FORMAT block and its ON USE paragraphs) moved from the header comment of the JS engine
  to `crates/cc-told/src/pi/engine-manual.txt`, line for line; the refusal templates the offender search ranks by to
  `crates/cc-told/src/pi/refusals.txt`; the looks' solids (`drawn-solids.js`) to `crates/cc-body/data/drawn-solids.txt`.
- Checked before the switch: the prompt, its sections, the features, every manual part, the report fields and the
  shaped ids of the JS and of the kernel, 5,021 inputs (every variant, every switch of COZYCLAY_MOTION_OFF alone, all,
  none, an unknown one, ten looks and bodies, the assist on and off, scenes with and without each part): equal.
- Changed: an engine refusal's answer no longer ends with the JS file and line of its throw site (" (src/lowvis/
  engine-simple/<file>.js:<line>)"): that file is gone; the module name is still what the offender search ranks by.
- Deleted: src/lowvis/engine-simple/** (61 files), src/lowvis/pi/*.mjs but harness, audit, run-counts and wire (27),
  src/lowvis/clip.js, demos.js, jumps.js, rig17.js, looks/solids.js; the tests of the JS engine (see the lane's handoff).

## Lane del-gen (dead generators and oracle tools)

cc-pose `poser.rs` keeps only the handle table and the tolerance bounds that `poser.handles` answers. Its input builder (effector lists, floor shift, network inputs, the sends of one drag, handle state) had no page caller and is removed (rule 3); the JS it was ported from can be read at commit 6926e9952f099847046a7478b5f5ad2ea05e84b1. The tools under `tools/oracle` that recorded JS which is now deleted (the three.js viewport, the camera, pose, shape and picture modules) are deleted with it; the corpora and fixtures they wrote stay, and the comparers and kernel replays that read them stay.

## Lane solver (the placement solver and the export framing's joints)

The arithmetic of `src/studio-agent-commands.js` (the agent's arrange_objects, arrange_characters and frame_shot
placement) and of `src/studio-export-framing.js` (`jointsAt`, the sampled frames, the spans and the summary of the
landings) is the kernel's, one viewport call (`measure.*`) per JS expression group, session-free:

- `crates/cc-measure/src/placement.rs` (feature "page"): `measure.aabb`, `interval`, `overlap`, `worldBox` (the world
  box to four places), `overlapEvidence`, `facingToward`, `placeLocation`, `placeShift`, `settled`, `gap` (the actual
  gap, exact within EPS, at least the asked gap less EPS), `lowestY`, `restOn`, `restsOn`, `supportTop`, `tilted`,
  `avoidance` (the outward step and the 0.3 m limit), `frameHeight` and `frameCamera` (the lens range, the camera a
  size, level and view place, its yaw, pitch and the vertical case). A refusal the arithmetic makes answers
  `{ refused: { code, message } }` with the JS's words; the glue throws it as the protocol error it was.
- `crates/cc-measure/src/page_facts.rs` `EXPORT_METHODS` (appended): `measure.exportJoints` (fk of each sampled frame
  through the registered rig, scaled and turned about +Y to the character's place), `exportSampleFrames`,
  `sampleSpans`, `exportSummary`.
- Routed by `crates/cc-viewport/src/web.rs`. The two JS files stay as glue with the same export names: record lookups,
  the domain's patch calls, the bounds port and the order of the checks; the FRAMING_* tables stay JS data, byte for
  byte, and their values go over as arguments.
