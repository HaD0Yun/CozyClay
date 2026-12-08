// The screen group's lanes: which JS module each lane ports and the Rust file it goes to (crates/cc-view/src/<lane>/
// <module>.rs). One table for stubs.mjs, the PORT file and the lane briefs. A JS module ported in two parts names the
// part (`part`), and the other part's file names it too.
export const LANES = {
	camera: {
		title: "Cameras: editor navigation, shot camera at a frame, panes and the camera frame overlay, plan and turntable cameras",
		modules: [
			"controls.jsx", "fly-speed.js", "editor-view-frame.js", "viewport-visible-rect.js", "dualview.jsx", "stage-canvas-rigs.jsx",
			"camera-move.js", "camera-follow.js", "camera-follow-bounds.js", "camera-block.js", "camera-rail-schedule.js", "camera-rail-head.js",
			"camera-hold-body.js", "camera-direction.js", "camera-travel.js", "camera-optics.js", "dolly-spring.js", "rail-aim-feel.js",
			"shot.js", "shot-frame.js", "shot-lens.js", "cuts.js", "camera-readout.js", "use-rail-recording.jsx", "sculpt-stage.jsx",
		],
		app: "App.jsx camera functions: frameEditorView callers frameAll, frameSelection, frameWorldTarget, sampleStudioStateAt (the export camera at a frame), the editor/shot/poser/plan camera choice",
	},
	scene: {
		title: "The document at a frame as a draw list: objects, cast figures, lights, floor, routes and ghosts",
		modules: [
			"props.jsx", "scene-objects.js", "stage-characters.jsx", "lowvis/studio/skin.jsx", "proxy-figure.jsx", "proxy-figure-parts.js", "proxy-figure-shape.js",
			"character-playback.js", "character-rig.js", "rig-model.js", "sample-at.js", "root-path.js", "stage-attach-frames.js", "object-travel.js",
			"object-path.js", "held-object-pose.js", "scene-lights.jsx", "scene-light-place.js", "room.jsx", "grid-floor.jsx", "part-colours.js",
			"object-colors.js", "object-glow.js", "coplanar-depth.js", "world-scale.js", "stable-items.js", "sculpt-part-outline.jsx",
		],
		part: { "scene-objects.js": "kinds, sizes, defaults and the draw of a record; the gizmo patches (translatePatch, rotatePatch, scalePatch, screenRotatePatch, wrapAngle) are screen-handles' handles/object_patch.rs" },
	},
	handles: {
		title: "Picking, selection, gizmos and drags, editor handles, the plan board, keys and the edits they make",
		modules: [
			"object-gizmo.jsx", "object-gizmo-parts.js", "gizmo-claim.js", "stage-gizmo.js", "floor-raycast.js", "line2-raycast-guard.js",
			"sculpt-pick.js", "sculpt-part-gizmo.jsx", "held-object-edit.jsx", "crane-turn-rings.jsx", "stage-editor-gizmos.jsx",
			"planview.jsx", "plan-navigation.js", "plan-cast-ring.jsx", "rail-dot-drag.js", "viewport-measurement.jsx", "viewport-tools.js",
			"route-owner.js",
		],
		extra: { "edits.rs": "the edit paths of domains/objects.js and domains/cast.js the gestures reach: changeSceneObject (its clamps and transaction), deleteSelectedSceneObject, dropSelectedSceneObject, duplicateSelectedSceneObject, moveCharacter (CHARACTER_POSITION_BOUNDS, CHARACTER_SCALE_BOUNDS), the page history depths of undoScene/redoScene; the domain files stay JS for the panels", "object_patch.rs": "scene-objects.js gizmo patches: translatePatch, rotatePatch, scalePatch, screenRotatePatch, wrapAngle", "keys.rs": "App.jsx onKeyDown (lines 1555-1650): W/E/R, Home, F, Ctrl/Cmd+D, Escape, End, Delete, Ctrl/Cmd+Z and Shift; selection by hierarchy id", "raycast.rs": "three.js Raycaster over the scene lane's draw (meshes, lines with the threshold, layers), what the page's pickers call" },
		app: "App.jsx selection and edit callbacks the gizmo calls: selectHierarchy, changeSceneObject, moveCharacter (the clamps), deleteSelectedSceneObject, dropSelectedSceneObject, undoScene/redoScene through the kernel's history",
	},
	page: {
		title: "The Studio session in Rust, the page switch, every project kind on the kernel in the page, the picture bound in",
		modules: ["kernel/scene-kernel.js", "kernel/page-adapter.js", "kernel/kernel-doc.js", "kernel/box-kernel.js", "kernel/kernel-link.js", "document-mirrors.js",
			"view-ghosts.js", "view-ghosts.jsx", "draft-ghost.js", "draft-ghost.jsx", "physics-overlay.js", "physics-overlay.jsx", "ghost-set.js"],
		extra: { "session.rs": "the Studio as the DOM delivers events: window capture listeners first (gizmo, plan), then the canvas (camera), then the App's keys; one ViewState out", "replay.rs": "a case replayed whole or step by step (seeded from the JS state before each step)", "surface.rs": "the JSON requests the page sends cc-view through WASM (input, state, draw)" },
	},
};
export const LANE_OF = Object.fromEntries(Object.entries(LANES).flatMap(([lane, l]) => l.modules.map(m => [m, lane])));
