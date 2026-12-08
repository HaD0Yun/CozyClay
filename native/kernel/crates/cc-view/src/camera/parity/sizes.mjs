// objectSize of every object the recorded states select, by the JS original (scene-objects.js, screen-scene's to
// port): a stand-in the lane's oracle reading uses (CC_VIEW_SIZES) to check the orbit pivot and F framing before
// screen-scene lands. Prints { "<case>|<object id>|<state index>": { width, height, depth } }.
// Usage: node sizes.mjs <repo root> <js output dir>
import { pathToFileURL } from "node:url";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";

const [root, dir] = process.argv.slice(2);
const { objectSize } = await import(pathToFileURL(path.join(root, "src/scene-objects.js")).href);
const out = {};
for (const name of readdirSync(dir).filter((n) => n.endsWith(".json") && !n.startsWith("log-"))) {
	const run = JSON.parse(readFileSync(path.join(dir, name), "utf8"));
	const states = [run.start, ...run.steps.map((s) => s.state)];
	let doc = null;
	states.forEach((state, i) => {
		if (state.doc !== "same") doc = state.doc;
		for (const sel of state.selection ?? []) {
			if (!sel.startsWith("object:")) continue;
			const id = sel.slice(7);
			const object = doc?.scene?.objects?.find((o) => o.id === id);
			if (object) out[`${run.id}|${id}|${i}`] = objectSize(object);
		}
	});
}
process.stdout.write(JSON.stringify(out));
