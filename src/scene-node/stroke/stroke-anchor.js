import { Matrix4 } from "three";

// What a stroke is drawn on carries it along. It is kept as it was drawn, with `on`: { at, rest }. `at` leads to a part of the
// thing: the ID of the object in the scene and from there which child of which child; `rest` is where that part was then.

const idOf = (node) => node.userData.sceneObjectId ?? node.userData.characterPick ?? (node.isScene && node.parent ? "scene" : null);

function addressOf(node) {
	const steps = [];
	for (let at = node; at; at = at.parent) {
		const id = idOf(at);
		if (id) return [id, ...steps];
		if (at.parent) steps.unshift(at.parent.children.indexOf(at));
	}
	return null;
}

function nodeAt(scene, [id, ...steps]) {
	let found = null;
	scene.traverse((node) => { if (!found && idOf(node) === id) found = node; });
	return steps.reduce((node, step) => node?.children[step], found) ?? null;
}

const chainOf = (node) => { const chain = []; for (let at = node; at; at = at.parent) chain.unshift(at); return chain; };
const FEW = 0.1; // of the points: a part that is only brushed does not count

/** The part all of the touched parts belong to, within the thing `root`. */
function commonPart(touched, root) {
	const tally = new Map();
	for (const node of touched) tally.set(node, (tally.get(node) ?? 0) + 1);
	const chains = [...tally].filter(([, count]) => count >= touched.length * FEW).map(([node]) => chainOf(node));
	let part = null;
	chains[0]?.forEach((node, i) => { if (chains.every((chain) => chain[i] === node)) part = node; });
	return part && chainOf(part).includes(root) ? part : root;
}

/**
 * `on` for a finished stroke, or null when it only passes by. It belongs to a thing when at least half of it is there, from
 * where it first meets the thing to where it leaves it for good, or when it closes round it.
 */
export function anchorOf(field, { runs, sights }, points, closed) {
	const spans = new Map();
	for (const run of runs) {
		if (!run.on) continue;
		const thing = field.thingAt(sights[run.start].hits[0]), span = spans.get(thing) ?? { thing, runs: [], count: 0 };
		span.runs.push(run);
		span.count += run.end - run.start + 1;
		spans.set(thing, span);
	}
	const most = [...spans.values()].sort((a, b) => b.count - a.count)[0];
	if (!most || (!closed && most.runs.at(-1).end - most.runs[0].start + 1 < sights.length / 2)) return null;
	const touched = most.runs.flatMap(({ start, end }) => points.slice(start, end + 1)).map((point) => field.partAt(point)).filter((part) => part.root === most.thing).map(({ node }) => node);
	const part = commonPart(touched, most.thing), at = addressOf(part);
	return at && restOf(at, part);
}

function restOf(at, part) {
	part.updateWorldMatrix(true, false);
	return Math.abs(part.matrixWorld.determinant()) > 1e-9 ? { at, rest: part.matrixWorld.toArray().map((value) => Math.round(value * 1e6) / 1e6) } : null;
}

/** Follows the part `on` leads to: how far it has moved since the stroke was drawn goes into `out`. False once it is gone. */
export function follower(on) {
	const back = new Matrix4().fromArray(on.rest).invert();
	let part = null;
	return {
		to(scene, out) {
			if (!part || chainOf(part)[0] !== scene) part = nodeAt(scene, on.at);
			if (!part) return false;
			part.updateWorldMatrix(true, false);
			out.multiplyMatrices(part.matrixWorld, back);
			return true;
		},
		hidden: () => !!part && chainOf(part).some((node) => !node.visible),
	};
}

/** The strokes as they stand in the scene now, with `moved` for one that was carried along and `on` for a part of it drawn anew. */
export function standing(scene, strokes) {
	return strokes.map((stroke) => {
		const moved = new Matrix4();
		if (!stroke.on || !follower(stroke.on).to(scene, moved)) return stroke;
		const points = stroke.points.map((point) => carried(moved, point));
		return { ...stroke, points, moved, on: restOf(stroke.on.at, nodeAt(scene, stroke.on.at)) ?? stroke.on };
	});
}

export function carried({ elements: e }, [x, y, z]) {
	return [e[0] * x + e[4] * y + e[8] * z + e[12], e[1] * x + e[5] * y + e[9] * z + e[13], e[2] * x + e[6] * y + e[10] * z + e[14]];
}
