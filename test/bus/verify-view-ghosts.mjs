// Onion-skin ghosts (src/view-ghosts.js, view.setGhosts): which frames get a ghost, how each
// looks, the key frames of a take and the agent's door through run_action. The kernel draws the
// ghosts (cc-view page/view_ghosts_draw.rs).
import assert from "node:assert/strict";
import { test } from "node:test";
import { GHOST_COLORS, GHOST_COUNT, GHOST_MODES, GHOST_STEP, describeGhosts, ghostFrames, ghostLook, ghostSettings, normalizeGhostSettings, setGhostSettings, sheetGhostSettings, takeKeyFrames } from "../../src/view-ghosts.js";
import { studioActionDeclaration } from "../../src/studio-actions.js";
import { SWING_SPEC, SWING_KEYS } from "../motion3/fixtures/bat-swing.mjs";
import { appFixture } from "./app-fixture.mjs";

test("ghostFrames: count each side every step frames, nearest first, inside the take", () => {
	const at = (frame, extra = {}) => ghostFrames({ frame, last: 95, mode: "step", count: 3, step: 4, ...extra });
	assert.deepEqual(at(20).map(({ f, side, rank }) => `${side}${rank}:${f}`), ["before1:16", "after1:24", "before2:12", "after2:28", "before3:8", "after3:32"]);
	assert.deepEqual(at(2).map((e) => e.f), [6, 10, 14], "no ghost before frame 0");
	assert.deepEqual(at(93).map((e) => e.f), [89, 85, 81], "no ghost past the take's last frame");
	assert.deepEqual(ghostFrames({ frame: 20, last: 95, mode: "off", count: 3, step: 4 }), []);
	const keys = [0, 24, 34, 40, 44, 47, 53, 57, 62, 74];
	const around = ghostFrames({ frame: 47, last: 95, mode: "keys", count: 3, step: 4, keyFrames: keys });
	assert.deepEqual(around.filter((e) => e.side === "before").map((e) => e.f), [44, 40, 34], "the key on the playhead is not a ghost");
	assert.deepEqual(around.filter((e) => e.side === "after").map((e) => e.f), [53, 57, 62]);
	assert.deepEqual(ghostFrames({ frame: 5, last: 95, mode: "keys", count: 2, step: 4, keyFrames: [200, 0, 0, 9] }).map((e) => e.f), [0, 9], "keys deduplicated, clamped to the take");
});

test("settings: normalized, clamped, transient; looks fade with distance", () => {
	assert.deepEqual([...GHOST_MODES], ["off", "step", "keys"]);
	assert.deepEqual(normalizeGhostSettings({ mode: "sideways", count: 40, step: 0 }), { mode: "off", count: GHOST_COUNT.max, step: GHOST_STEP.min });
	assert.equal(ghostSettings().mode, "off", "off by default");
	assert.deepEqual(sheetGhostSettings(), { mode: "step", count: 3, step: 4 }, "a sheet draws 3 each side every 4 frames while the viewport is off");
	setGhostSettings({ mode: "keys", count: 2 });
	assert.deepEqual(ghostSettings(), { mode: "keys", count: 2, step: 4 });
	assert.deepEqual(sheetGhostSettings(), ghostSettings(), "and the viewport's setting while it is on");
	assert.match(describeGhosts(ghostSettings()), /2 before and 2 after .* key frames/);
	setGhostSettings({ mode: "off", count: 3 });
	const looks = [1, 2, 3].map((rank) => ghostLook("before", rank, 3));
	assert.ok(looks[0].opacity > looks[1].opacity && looks[1].opacity > looks[2].opacity && looks[2].opacity > 0, JSON.stringify(looks));
	assert.equal(ghostLook("after", 1, 3).color, GHOST_COLORS.after);
	assert.notEqual(GHOST_COLORS.before, GHOST_COLORS.after);
	// The declaration (data shared with the sidecar) states the same enum and ranges.
	const input = studioActionDeclaration("view.setGhosts").input;
	assert.deepEqual(input.properties.mode.enum, [...GHOST_MODES]);
	assert.deepEqual([input.properties.count.minimum, input.properties.count.maximum, input.properties.step.minimum, input.properties.step.maximum], [GHOST_COUNT.min, GHOST_COUNT.max, GHOST_STEP.min, GHOST_STEP.max]);
	assert.deepEqual(input.required, ["mode"]);
});

test("takeKeyFrames: the spec's keys and held-object keys, ascending; none for a spec that uses skills", () => {
	const bat = { schema: "cozyclay.take.v3", rig: "y-bot-tpose", spec: { ...SWING_SPEC, objects: { cylinder: { ...SWING_SPEC.objects.cylinder, keys: SWING_KEYS } } } };
	const keys = takeKeyFrames(bat);
	assert.deepEqual(keys, [...keys].sort((a, b) => a - b));
	for (const f of [0, 24, 47, 57, 74]) assert.ok(keys.includes(f), `key frame ${f} in ${keys}`);
	assert.equal(takeKeyFrames(bat), keys, "cached per take");
	const idle = { schema: "cozyclay.take.v3", rig: "y-bot-tpose", spec: { schema: "cozyclay.motion-spec.v1", fps: 24, frames: 48, use: [{ skill: "standIdle", args: { at: [0, 0], heading: 0 }, f0: 0 }] } };
	assert.deepEqual(takeKeyFrames(idle), [], "a spec that uses the old engine's skills has none (as the kernel view, cc-view view_ghosts.rs)");
	assert.deepEqual(takeKeyFrames({ schema: "cozyclay.take.v2" }), []);
});

test("view.setGhosts: a transient run_action that sets the viewer setting", () => {
	const f = appFixture();
	try {
		const run = (args) => f.binding.handlers.run_action(f.request("run_action", { action: "view.setGhosts", args }));
		const on = run({ mode: "step", count: 3, step: 4 });
		assert.equal(on.ok, true, JSON.stringify(on));
		assert.equal(on.status, "transient");
		assert.equal(on.undo, null);
		assert.deepEqual(ghostSettings(), { mode: "step", count: 3, step: 4 });
		assert.match(on.summary, /3 before and 3 after .* every 4 frames/);
		const refused = run({ mode: "step", count: 9 });
		assert.equal(refused.ok, false);
		assert.equal(refused.code, "INVALID_ARGUMENT");
		assert.deepEqual(ghostSettings(), { mode: "step", count: 3, step: 4 }, "a refused call changes nothing");
		assert.equal(run({ mode: "off" }).ok, true);
		assert.equal(ghostSettings().mode, "off");
	} finally { f.dispose(); }
});
