---
name: cozyclay-previs
description: Stage an animated Three.js scene for CozyClay, make progress visible in the preview, and check framing and timing across shots.
---

# Stage and review a scene

Read the existing module with `scene_read` before editing. Keep its scene ID, named roots, timeline and user edits unless the request calls for changing them. For a new project, use the starter from `cclay scene init`. The companion cozyclay-mcp skill covers connection and revision checks.

1. Establish the requested setting, scale, important subjects and one readable camera view. Save a complete, runnable first pass to the trusted module so the user can see it. When offered, use the short form with the supplied scene, group, mesh, seeded build-time rand, cut starts and an independent shot function. Name tuning constants so changes have unique anchors. When available, return `orbit(center, [width,height,depth], yaw, pitch)` from `shot` to fit the full action. Check both ends of a cut.
2. Use the Three.js objects passed to the module. Keep stable names for editable parts and instance repeated geometry. When listed by `scene_write`, place and scale parts in `mesh` and fit local Y ends to parent-space anchors with `span(mesh, a, b)`. Use `sky(horizon, zenith, ground)` for a gradient backdrop, `material` for grain or soft dust, `contactShadow` for batched ground shadows (animate the returned transform and its `.opacity`) and `shadows` for directional shadows. Use `studio()` for softbox reflections and `surface(cols, rows, fn)` for curved profiles when offered. When supported, `tube(points, radius)` takes a radius function along the curve. Use `track(f, [[frame, value], ...])` for scalar or vector keys with precise contacts. Use `mottle` for a second pigment and a three-element `grainScale` for directional grain. Animate properties or update existing buffers in `frame`.
3. Add motion and cuts in coherent passes. Sample poses from the requested frame so scrubbing in either direction gives the same composition. Keep camera movement editable in CozyClay. Check the framing at both ends of each move.
4. Save each pass with the current revision. Focus on the most visible issue with a few short replacements anchored by name, using `edits:[[find,replace],...]` when supported. If a failed batch returns a retry code, send that code and just the corrected entries in order. Check `scene_status` with `inspect` for bounds, then `scene_capture` at the opening, key action, cut boundaries and ending. Review the images for visibility, contact, scale and continuity before refining.
5. Leave the scene in the connected editor. Report the module path, the preview URL, and the frames actually checked. Use the editor's video or depth export for a finished clip.
