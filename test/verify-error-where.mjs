// #1427: app:error `where` is one closed area label, from the first stack frame
// that is our own source, never a path or stack text.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { WHERE_VALUES, areaAt, areaForSource, withErrorWhere } from "../src/error-where.js";
import { sanitizeProps } from "../src/analytics.js";

// Source paths → areas.
const cases = {
	"src/motion3/compile.js": "motion", "src/poser/ui/PoserHandles.jsx": "motion", "src/posestudio.jsx": "motion",
	"src/studio-agent-commands.js": "agent", "src/agent-progress.js": "agent", "src/context-chip-tools.jsx": "agent",
	"src/stage-canvas-rigs.jsx": "viewport", "src/dualview.jsx": "viewport", "src/object-gizmo.jsx": "viewport", "src/lowvis/studio/figure.js": "viewport",
	"src/timeline-fps.js": "timeline", "src/shot-review.js": "timeline", "src/cuts.js": "timeline",
	"src/panels/SculptPanel.jsx": "inspector", "src/hierarchy-panel.jsx": "inspector",
	"src/export-attempt.js": "export", "src/stage-capture.jsx": "export", "src/mp4-muxer.js": "export",
	"src/project-open-file.js": "io", "src/scene-assets.js": "io", "src/update/update-notice.js": "io",
	"src/domains/objects.js": "core", "src/commands/objects.js": "core", "src/command-bus.js": "core", "src/studio-actions.js": "core",
	"src/shell/Toolbar.jsx": "ui", "src/workflow/TaskBoard.jsx": "ui", "src/App.jsx": "app", "src/main.jsx": "app",
	"src/analytics.js": "other", "src/dom-mutation-guard.js": "other", "src/unknown-new-file.js": "other",
	"node_modules/three/build/three.module.js": "vendor", "../cc-332/node_modules/react-dom/cjs/x.js": "vendor", "\0vite/preload-helper": "vendor",
};
for (const [path, area] of Object.entries(cases)) assert.equal(areaForSource(path), area, path);
for (const area of new Set(Object.values(cases))) assert.ok(WHERE_VALUES.includes(area), area);

const idx = (name) => WHERE_VALUES.indexOf(name);
const entry = { lines: [[0, idx("vendor"), 10, idx("motion"), 20, idx("vendor")], [0, idx("agent"), 30, idx("vendor")]] };
assert.equal(areaAt(entry, 1, 1), "vendor");
assert.equal(areaAt(entry, 1, 11), "motion", "1-based stack column 11 = generated column 10");
assert.equal(areaAt(entry, 1, 18), "motion");
assert.equal(areaAt(entry, 1, 25), "vendor");
assert.equal(areaAt(entry, 2, 5), "agent");
assert.equal(areaAt(entry, 9, 1), "vendor", "past the last mapped line, the last area runs on");
assert.equal(areaAt({ lines: [[], [5, idx("io")]] }, 2, 2), null, "left of the first mapping with nothing before it: no answer");
assert.equal(areaAt(null, 1, 1), null);

// withErrorWhere: dev (source URLs), build (table), passes over vendor and core frames, other origins ignored.
const origin = "http://127.0.0.1:5180";
const err = (...frames) => ({ stack: ["Error: private message", ...frames.map((frame) => `    at fn (${frame})`)].join("\n") });
const now = (error, fetcher = () => { throw new Error("no fetch expected"); }) => { let got; withErrorWhere(error, (where) => { got = where; }, origin, fetcher); return got; };
assert.deepEqual(now(err(`${origin}/node_modules/.vite/deps/three.js?v=1:10:2`, `${origin}/src/posestudio.jsx?t=1:3:4`)), { where: "motion" }, "dev: first own non-vendor frame");
assert.deepEqual(now(err(`${origin}/src/domains/objects.js:1:1`, `${origin}/src/hierarchy-panel.jsx:2:2`)), { where: "inspector" }, "a relayed refusal reports the panel that asked");
assert.deepEqual(now(err(`${origin}/src/domains/objects.js:1:1`, `${origin}/node_modules/react-dom/x.js:2:2`)), { where: "core" });
assert.deepEqual(now(err(`${origin}/node_modules/react-dom/x.js:2:2`)), { where: "vendor" });
assert.deepEqual(now(err("chrome-extension://abc/inject.js:1:1", "https://cdn.example.com/lib.js:3:4")), {}, "no own frame: no where");
assert.deepEqual(now({ stack: undefined }), {});
assert.deepEqual(now({ get stack() { throw new Error("getter"); } }), {});
{
	const fetched = [];
	const fetcher = async (url) => { fetched.push(url); return { ok: true, json: async () => ({ v: 1, files: { "app-abc.js": entry } }) }; };
	const sent = await new Promise((resolve) => withErrorWhere(err(`${origin}/assets/app-abc.js:1:5`, `${origin}/assets/app-abc.js:1:12`), resolve, origin, fetcher));
	assert.deepEqual(sent, { where: "motion" }, "build: vendor frame passed over, the next frame's area");
	assert.deepEqual(fetched, [`${origin}/assets/error-areas.json`], "the table sits next to the chunk");
	assert.deepEqual(now(err(`${origin}/assets/app-abc.js:2:1`), fetcher), { where: "agent" }, "a loaded table answers at once");
	assert.deepEqual(now(err(`${origin}/assets/app-old.js:2:1`), fetcher), { where: "unmapped" }, "a chunk the table does not know (another build) is unmapped");
	const failing = await new Promise((resolve) => withErrorWhere(err("http://127.0.0.1:5199/assets/app-x.js:1:1"), resolve, "http://127.0.0.1:5199", async () => ({ ok: false })));
	assert.deepEqual(failing, { where: "unmapped" }, "a missing table is unmapped, not a guess");
}

// The analytics gate: where is a closed key of app:error.
// The gate fills error_kind and error_source on every row (src/analytics.js sanitizeProps); they are left out here.
const gated = (props) => { const { error_kind: _k, error_source: _s, ...rest } = sanitizeProps("app:error", props); return rest; };
assert.deepEqual(gated({ error_type: "TypeError", where: "motion" }), { error_type: "TypeError", where: "motion" });
assert.deepEqual(gated({ where: "src/posestudio.jsx" }), {}, "an open value is dropped");
console.log("PASS app:error where: closed area from the first own frame, table lookup and privacy");

// Disclosure: every privacy surface names where and its closed values on the app:error row.
for (const file of ["../docs/privacy.md", "../privacy/index.html", "../tools/dev/pages/privacy.html"]) {
	const text = readFileSync(new URL(file, import.meta.url), "utf8");
	const row = text.split("\n").find((line) => /app:error/.test(line) && /error_type|type label/.test(line)) ?? "";
	assert.match(row, /where/, `${file} discloses app:error where`);
	for (const value of WHERE_VALUES) assert.ok(row.includes(value), `${file} lists where=${value}`);
}
console.log("PASS app:error where is disclosed with its closed values");
