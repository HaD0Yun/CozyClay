#!/usr/bin/env node
// The pose group's lanes: which JS module each lane ports (one cc-pose file per module, src/m/<rust name>.rs). The
// one source of PORT-pose.md's lane table and of stubs.mjs's port list.
// Usage: node lanes.mjs <repo root> <port-list.json> [--table]
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const LANES = [
	{ node: "pose-ik", title: "IK solver core: chains, solves, keys and their evaluation, fix weights",
		modules: ["motion/ik.js", "motion/find-bone.js", "motion/fix-weight.js", "motion/fix-keys.js"] },
	{ node: "pose-rig", title: "Rig side: the rig's skin, bind pose and pose library, fingers, the skeleton table and its math, key JSON",
		modules: ["rig-model.js", "poses.js", "motion/fingers.js", "motion/ik-key-json.js", "motion/placement-keys.js",
			"motion3/rigs/index.js", "motion3/compiler/skeleton.js", "motion3/compiler/math.js"] },
	{ node: "pose-collide", title: "Body collision: capsules, blockers, contact projection",
		modules: ["motion/fix-collisions.js", "motion/far-box.js", "motion/collision-blockers.js", "motion/contact-project.js"] },
	{ node: "pose-drag", title: "Drags and range pins: drag clamp and bake, pin bake, physics review keys",
		modules: ["motion/ik-drag.js", "motion3/qa/checks.js", "motion/range-pin.js", "range-pin-object-transform.js", "motion/physics-review.js"] },
	{ node: "pose-take", title: "Takes and keyed poses: timing edits, merged fixes, saved take source, intent codec, fix islands, key bar hand-over",
		modules: ["motion3/take-edit.js", "motion3/take-baked.js", "commands/motion-timing.js", "domains/motion/take-source.js", "domains/motion/motion-intent-codec.js",
			"domains/motion/motion-range-pin-rules.js", "domains/motion/fix-islands.js", "motion/pose-fill.js", "motion3/bricks/authored-keys.js", "motion3/bricks/forward.js", "motion3/bricks/reverse.js", "motion3/bricks/soma.js", "motion/pose-breakdown.js", "motion/pose-key-door.js"] },
	{ node: "pose-domain", title: "The motion domain: a character's motion layer, its edits as transactions, the IK editing controller, the motion commands",
		modules: ["domains/motion.js", "domains/motion/pose-keys.js", "commands/motion.js"] },
	{ node: "pose-handles", title: "Pose and IK handles: FK swing handles, IK handles and their compound manipulator, range pin marker",
		modules: ["posestudio.jsx"] },
	{ node: "pose-ghosts", title: "Handle helpers (gizmo rings, picks, exposure), ghosts, finger handles, pose entry and fade, Auto Pose hand-over",
		modules: ["pose-gizmo.js", "motion/ik-pick.js", "motion/ik-exposure.js", "motion/fingertip-pick.js", "pose-key-ghosts.jsx", "fix-original-ghost.jsx", "finger-handles.jsx", "pose-overlays.jsx", "pose-entry.js", "pose-fade.js", "ik-camera.js", "poser/ui/rig-bridge.js"] },
];
export const BIND = { node: "pose-bind", title: "Bind cc-pose into the kernel (pose and IK edits as transactions, the saved document as the JS saves it) and into the viewport's handles; delete the JS it replaces",
	scope: "`crates/cc-pose/src/{lib.rs,bind.rs,bind/**}`, `crates/cc-pose/tests/sessions.rs`, `crates/cc-kernel/src/pose.rs` (+ its `mod` line and the `pose` method's dispatch line in `crates/cc-kernel/src/lib.rs`), `crates/cc-viewport/src/pose.rs` (+ its `mod` line), the `cc-pose` dependency lines of `crates/cc-kernel/Cargo.toml` and `crates/cc-viewport/Cargo.toml`, `src/kernel/pose-kernel.js` (new), the lines of `src/App.jsx`, `src/domains/*.js`, `src/shell/PoseKeyBar.jsx` and `src/range-pin-panel.jsx` that import, mount or call the deleted modules, the deletions below, `native/kernel/tools/oracle/pose/replay-port.mjs`, a new section at the end of `PORT-pose.md` and `CONTRACT.md`" };

if (import.meta.url === `file://${process.argv[1]}`) {
	const [root, out] = process.argv.slice(2).filter(a => !a.startsWith("--"));
	const lines = (rel) => { const t = readFileSync(join(root, "src", rel), "utf8"); return t.split("\n").length - (t.endsWith("\n") ? 1 : 0); };
	const list = LANES.flatMap(l => l.modules.map(module => ({ module, lane: l.node, lines: lines(module) })));
	writeFileSync(out, JSON.stringify(list, null, 1));
	const rust = (rel) => rel.replace(/\.(m?js|jsx)$/, "").replace(/[^A-Za-z0-9]+/g, "_").toLowerCase();
	if (process.argv.includes("--table")) {
		console.log("| node | title | scope (write only these) | JS modules (lines) | depends on |\n|---|---|---|---|---|");
		for (const l of LANES) console.log(`| ${l.node} | ${l.title} | \`crates/cc-pose/src/m/{${l.modules.map(rust).join(",")}}.rs\` | ${l.modules.map(m => `${m} ${lines(m).toLocaleString("en-US")}`).join(", ")} = ${l.modules.reduce((n, m) => n + lines(m), 0).toLocaleString("en-US")} | none |`);
		console.log(`| ${BIND.node} | ${BIND.title} | ${BIND.scope} | the bindings (below) | ${LANES.map(l => l.node).join(", ")} |`);
	} else for (const l of LANES) console.log(`${l.node}: ${l.modules.map(m => `${m} ${lines(m)}`).join(", ")} = ${l.modules.reduce((n, m) => n + lines(m), 0)}`);
}
