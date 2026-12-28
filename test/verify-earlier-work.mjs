// Work a 3.x Studio kept only in the browser must stay reachable after an upgrade on the same address.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { earlierWork } from "../src/scene-node/source-session.js";
import { decodeProject } from "../src/scene-node/project-files.js";

const { scenes } = JSON.parse(readFileSync(new URL("./fixtures/previs-v5.cclayproject", import.meta.url), "utf8"));
const store = entries => {
	const map = new Map(Object.entries(entries));
	return { map, getItem: name => map.get(name) ?? null, setItem: (name, value) => map.set(name, value) };
};
const session = JSON.stringify({ name: "Alley", castStyle: "mannequin", updatedAt: 1 });

const old = store({ "cozyclay.scenes.v5": JSON.stringify(scenes), "cozyclay.project-session.v1": session });
const before = JSON.stringify([...old.map]);
const work = earlierWork(old);
assert.equal(work.name, "Alley");
const { project, document, handle } = decodeProject({ file: work.read() });
assert.equal(project.name, "Alley");
assert.equal(handle, null, "it opens as a copy without a file of its own");
assert.deepEqual(document.scenes.map(s => [s.name, s.objects.map(o => o.id)]), scenes.scenes.map(s => [s.name, s.objects.map(o => o.id)]));
assert.equal(JSON.stringify([...old.map]), before, "the earlier work is left as it was");
assert.equal(earlierWork(store({})), null);
assert.equal(earlierWork(store({ "cozyclay.scenes.v5": "{" })), null);
assert.equal(earlierWork(store({ "cozyclay.scenes.v5": JSON.stringify(scenes), "cozyclay.scene-source.v1": "{}" })), null, "a store of this editor is not earlier work");
console.log("PASS work kept in the browser by 3.x is offered, opens as a copy and is never changed");
