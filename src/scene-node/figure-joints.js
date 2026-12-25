import { Box3, Group, Quaternion, Vector3 } from "three";
import { FK_TRACKS, IK_TRACKS } from "../motion/ik.js";

// A person an agent builds is plain Three.js: groups inside groups. The ones that turn like a body are found here, by
// what they are called and, where nothing is named, by how they hang together.

const PARTS = [
	["fore", /\b(fore ?arm|lower ?arm|elbow)\b|팔꿈치|아래팔|전완|하완/],
	["clavicle", /\b(clavicle|collar ?bone)\b|쇄골/],
	["upper", /\b(upper ?arm|shoulder|arm)\b|어깨|위팔|윗팔|상완|팔$/],
	["hand", /\b(wrist|hand|palm)\b|손목|손$/],
	["shin", /\b(knee|shin|calf|lower ?leg|tibia)\b|무릎|종아리|정강이/],
	["thigh", /\b(hip|thigh|up(per)? ?leg|femur|leg)\b|허벅지|넓적다리|고관절|다리$/],
	["foot", /\b(ankle|foot)\b|발목|발$/],
	["hips", /\b(hips|pelvis)\b|골반|엉덩이/],
	["chest", /\b(chest|rib ?cage|upper ?body)\b|가슴|상체/],
	["spine", /\b(spine|torso|abdomen|waist)\b|몸통|허리/],
	["neck", /\bneck\b|목$/],
	["head", /\bhead\b|머리$/],
];
const SIDES = [["left", /\b(left|l)\b|왼(쪽)?/], ["right", /\b(right|r)\b|오른(쪽)?/]];
const LIMBS = [{ limb: "arm", stages: ["upper", "fore", "hand"], end: "Hand" }, { limb: "leg", stages: ["thigh", "shin", "foot"], end: "Foot" }];

/** "subjectLeftUpperArm", "L_ElbowJoint", "왼쪽 어깨" as { part, side }. */
export function bodyPart(name = "") {
	const words = name.replace(/([a-z\d])([A-Z])/g, "$1 $2").replace(/([A-Z])([A-Z][a-z])/g, "$1 $2").replace(/[^\p{L}]+/gu, " ").toLowerCase().trim();
	if (!words) return null;
	const side = SIDES.find(([, test]) => test.test(words)), rest = side ? words.replace(side[1], " ").trim() : words;
	const part = PARTS.find(([, test]) => test.test(rest));
	return part ? { part: part[0], side: side?.[0] ?? null } : null;
}

const at = node => node.getWorldPosition(new Vector3());
const isPivot = node => !node.isMesh && node.children.length > 0;
const under = (node, root) => { for (let up = node; up; up = up.parent) if (up === root) return true; return false; };
function pathTo(node, root) {
	const path = [];
	for (let up = node; up && up !== root.parent; up = up.parent) path.unshift(up);
	return path;
}
function commonParent(nodes, root) {
	const paths = nodes.map(node => pathTo(node, root));
	let common = root;
	for (let i = 0; paths.every(path => path[i] && path[i] === paths[0][i]); i++) common = paths[0][i];
	return common;
}

/** The end of a limb nobody gave a hand or a foot: a point at the far end of its last part. */
function tipOf(lower, upper) {
	const old = lower.children.find(child => child.userData.limbTip);
	if (old) return old;
	const from = at(lower), away = from.clone().sub(at(upper)).normalize(), box = new Box3().setFromObject(lower);
	if (box.isEmpty()) return null;
	const reach = Math.max(...[0, 1, 2, 3, 4, 5, 6, 7].map(i =>
		new Vector3(i & 1 ? box.max.x : box.min.x, i & 2 ? box.max.y : box.min.y, i & 4 ? box.max.z : box.min.z).sub(from).dot(away)));
	if (!(reach > 1e-3)) return null;
	const tip = new Group();
	tip.userData.limbTip = true;
	tip.position.copy(lower.worldToLocal(from.addScaledVector(away, reach * 0.92)));
	lower.add(tip);
	return tip;
}

/** The three turning points of one limb, from the middle one: what holds it, itself, and its end. */
function limbAround(middle, { stages, limb }, partOf, root) {
	const held = pathTo(middle, root).slice(0, -1).filter(node => partOf.get(node)?.part === stages[0]);
	let upper = held.at(-1);
	// A shoulder that only carries the arm, or an arm group put at the middle of the arm: the one that sits at the true end turns it.
	const outer = held.at(-2);
	if (outer) {
		const gap = at(outer).distanceTo(at(upper));
		if (gap < 1e-3 || gap > 0.6 * at(upper).distanceTo(at(middle))) upper = outer;
	}
	if (!upper) return null;
	let end = null;
	middle.traverse(node => { if (!end && node !== middle && partOf.get(node)?.part === stages[2]) end = node; });
	if (!end || at(end).distanceTo(at(middle)) < 1e-3) end = tipOf(middle, upper);
	return end && { limb, bones: [upper, middle, end], side: [middle, upper].map(node => partOf.get(node)?.side).find(Boolean) ?? null };
}

function namedLimbs(root, partOf) {
	const limbs = [];
	for (const spec of LIMBS) root.traverse(node => {
		if (partOf.get(node)?.part !== spec.stages[1] || !isPivot(node)) return;
		if (pathTo(node, root).slice(0, -1).some(up => partOf.get(up)?.part === spec.stages[1])) return;
		const limb = limbAround(node, spec, partOf, root);
		if (limb) limbs.push(limb);
	});
	return limbs;
}

/** Without names: two matched pairs of two-part limbs that hang from one body, the lower pair being the legs. */
function shapedLimbs(root) {
	const jointed = node => node.children.filter(child => isPivot(child) && !child.userData.limbTip);
	const chains = [];
	root.traverse(node => {
		if (!isPivot(node) || node === root || jointed(node.parent).length < 2) return;
		const bones = [node];
		for (let next = jointed(node); next.length === 1; next = jointed(next[0])) bones.push(next[0]);
		if (jointed(bones.at(-1)).length || bones.length < 2 || at(bones[1]).distanceTo(at(node)) < 1e-3) return;
		const end = bones[2] ?? tipOf(bones[1], node);
		if (end) chains.push({ bones: [bones[0], bones[1], end], top: root.worldToLocal(at(node)), length: at(node).distanceTo(at(bones[1])) });
	});
	const near = (a, b, size) => Math.abs(a - b) < 0.05 * size;
	const pairs = [];
	for (const a of chains) for (const b of chains) {
		if (a.top.x <= b.top.x || !near(a.length, b.length, a.length) || !near(a.top.y, b.top.y, a.length) || !near(a.top.z, b.top.z, a.length)) continue;
		if (a.bones[0].parent === b.bones[0].parent) pairs.push([a, b]);
	}
	if (pairs.length !== 2) return [];
	pairs.sort((p, q) => p[0].top.y - q[0].top.y);
	return pairs.flatMap((pair, i) => pair.map((chain, s) => ({ limb: i ? "arm" : "leg", bones: chain.bones, side: s ? "right" : "left" })));
}

/** One set of limbs for each body: two arms on the same side belong to two people. */
function bodies(root, limbs) {
	const twice = limbs.some((a, i) => a.side && limbs.some((b, j) => j > i && a.limb === b.limb && a.side === b.side));
	if (!twice) return limbs.length > 1 ? [limbs] : [];
	const common = commonParent(limbs.map(limb => limb.bones[0]), root);
	return common.children.flatMap(child => bodies(child, limbs.filter(limb => under(limb.bones[0], child))));
}

const JOINTS = new Map(FK_TRACKS.map(track => [track.id, track]));
const height = (node, floor) => Math.min(0.25, Math.max(0.01, floor - new Box3().setFromObject(node).min.y));

function assemble(limbs, partOf, root) {
	const pelvis = [];
	const parts = new Map();
	const body = commonParent(limbs.map(limb => limb.bones[0]), root);
	// everything of this body: what hangs under the parent its limbs share, or beside it under one of its own
	let figure = body;
	const meshed = node => { let found = false; node.traverse(part => { found ||= part.isMesh; }); return found; };
	while (figure !== root && figure.parent.children.filter(meshed).every(child => child === figure || partOf.has(child))) figure = figure.parent;
	figure.traverse(node => {
		const own = partOf.get(node);
		if (own?.part === "hips") pelvis.push(node);
		if (["chest", "spine", "neck", "head"].includes(own?.part) && (own.part === "head" || isPivot(node)) && !parts.has(own.part) && node !== figure
			&& !limbs.some(limb => under(node, limb.bones[0]))) parts.set(own.part, node);
		if (own?.part === "thigh" && own.side && node.children.length && !limbs.some(limb => limb.bones.some(bone => under(bone, node) || under(node, bone)))) parts.set(own.side + "Leg", node);
	});
	const hips = pelvis.find(node => limbs.every(limb => under(limb.bones[0], node))) 
		?? (body !== figure && !partOf.has(body) ? body : figure);
	for (const limb of limbs) limb.side ??= figure.worldToLocal(at(limb.bones[0])).x >= figure.worldToLocal(at(body)).x ? "left" : "right";
	// The toes say which way it faces.
	const facing = new Vector3();
	for (const { limb, bones } of limbs) if (limb === "leg") {
		const foot = new Box3().setFromObject(bones[2]);
		if (!foot.isEmpty()) facing.add(foot.getCenter(new Vector3()).sub(at(bones[2])).setY(0));
	}
	const turn = figure.getWorldQuaternion(new Quaternion()), back = turn.clone().invert();
	if (facing.length() < 0.02) facing.set(0, 0, 1).applyQuaternion(turn);
	facing.normalize();
	const pole = (forward, down) => facing.clone().multiplyScalar(forward).add(new Vector3(0, down, 0)).normalize().applyQuaternion(back);
	const contactHeights = {}, contactRadii = {}, chains = new Map(), fkJoints = new Map();
	for (const { limb, side, bones } of limbs) {
		const { end } = LIMBS.find(spec => spec.limb === limb), id = side + end, Side = side === "left" ? "Left" : "Right";
		if (chains.has(id)) continue;
		contactHeights[Side + end] = bones[2].userData.limbTip ? 0.01 : height(bones[2], at(bones[2]).y);
		contactHeights[Side + (limb === "arm" ? "ForeArm" : "Leg")] = 0.04;
		chains.set(id, { track: IK_TRACKS.find(track => track.id === id), bones, contactRadii, contactHeights, rig: figure,
			bindPositions: bones.map(bone => bone.position.clone()), lengths: [0, 1].map(i => at(bones[i]).distanceTo(at(bones[i + 1]))),
			poleLocal: limb === "arm" ? pole(-1, -0.5) : pole(1, -0.2) });
	}
	const joint = (id, bone, track = JOINTS.get(id)) => fkJoints.set(id, { track, bone, child: null, bindPos: bone.position });
	joint("hips", hips);
	// Contact holds the trunk by its lowest point: what hangs on the hips and is no limb.
	const trunk = new Box3();
	hips.traverse(node => { if (node.isMesh && !limbs.some(limb => under(node, limb.bones[0]))) trunk.expandByObject(node); });
	if (!trunk.isEmpty()) contactHeights.Hips = at(hips).y - trunk.min.y;
	for (const id of ["spine", "chest", "neck", "head"]) if (parts.has(id) && parts.get(id) !== hips) joint(id, parts.get(id));
	for (const side of ["left", "right"]) if (parts.has(side + "Leg"))
		joint(side + "UpLeg", parts.get(side + "Leg"), { id: side + "UpLeg", label: side === "left" ? "Left Leg" : "Right Leg", group: "leg", visibilityDepth: 0.14 });
	const box = new Box3().setFromObject(figure);
	const nodes = [...new Set([...[...chains.values()].flatMap(chain => chain.bones), ...[...fkJoints.values()].map(entry => entry.bone)])];
	nodes.forEach((node, index) => { node.userData.figureJoint = String(index); });
	return { figure, size: (box.max.y - box.min.y) / 1.8, facing: facing.clone().applyQuaternion(back), chains, fkJoints, nodes, fingers: new Map(), contactRadii, contactHeights };
}

/** The bodies inside one object of the scene, each with the limbs and joints the pose tools work on. */
export function findFigures(root) {
	root.updateWorldMatrix(true, true);
	const partOf = new Map();
	root.traverse(node => { const part = bodyPart(node.name); if (part) partOf.set(node, part); });
	const named = bodies(root, namedLimbs(root, partOf));
	const found = named.length ? named : bodies(root, shapedLimbs(root));
	return found.map(limbs => assemble(limbs, partOf, root));
}
