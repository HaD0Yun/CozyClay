import { PerspectiveCamera, Vector3 } from "three";
import { cutsOf } from "./draft.js";
import { timed } from "./endless.js";
import { note, noted } from "./loose-three.js";
import { pagePixels } from "./page-pixels.js";
import { putChunks, writtenChunks } from "./shader-chunks.js";
import { WORLD } from "../world-scale.js";
import { createSceneRenderer, PAGE, stageGl } from "./scene-renderer.js";

// A scene written as a page of its own is written: with a renderer, a window, a loop, a camera moved in frame(). The
// editor owns the page, so a scene gets stand-ins for these, and what they were told is read here.
const own = (target, over) => new Proxy(over, {
	has: (_, key) => key in over || key in target,
	get(_, key) {
		if (Object.hasOwn(over, key)) return over[key];
		const value = target[key];
		return typeof value === "function" && !value.prototype ? value.bind(target) : value;
	},
});
const ignore = () => {};

function standIns(notes) {
	const requestAnimationFrame = run => { (notes.next ??= []).push(run); return notes.next.length; }, listen = { addEventListener: ignore, removeEventListener: ignore };
	const size = { innerWidth: PAGE.width, innerHeight: PAGE.height, devicePixelRatio: 1 };
	const loop = { requestAnimationFrame, cancelAnimationFrame: ignore };
	const page = globalThis.document, body = notes.body = page?.createElement("div");
	const document = own(page ?? {}, { ...listen, body });
	const window = own(globalThis, { ...size, ...loop, ...listen, document });
	return { ...size, ...loop, ...listen, window: Object.assign(window, { window, self: window }), document };
}

let drop;
/** The scene that was just begun failed. The one that stays gets the page back as it was. Answers what the failed one drew with. */
export const dropPage = () => drop?.();

/** What a module is built with beside the helpers, and `read`, what it turned out to be. */
export function scenePage(draftScene) {
	// `targets`, `drawn` and `surfaces`: what the scene drew with beside its own scene, to be let go with it (source-resources.js).
	const notes = { cameras: [], flat: [], scenes: [], time: 0, targets: new Set(), drawn: new Set(), surfaces: new Set() }, tools = createSceneRenderer(notes);
	Object.assign(notes, { renderer: tools, making: true });
	// The scene before is kept in mind only until this one is on the stage or gone.
	notes.earlier = note(notes);
	const before = writtenChunks();
	putChunks(null);
	drop = notes.drop = () => {
		const { earlier } = notes;
		notes.earlier = null;
		if (notes.taken) return notes;
		putChunks(before);
		// The clocks and cameras made from here on belong to the scene that stays.
		if (noted() === notes) note(earlier);
		return notes;
	};
	const { renderer } = tools;
	let habits = false, given;
	const page = {
		// Only the wrapper of a scene body asks for these names (bin/scene/scene-body.mjs). A module from before is built as it always was.
		get camera() { habits = notes.habits = true; return given ??= new PerspectiveCamera(40, 16 / 9, 0.02, 400); },
		get page() { return standIns(notes); },
		renderer,
	};
	function read(answer) {
		notes.making = false;
		notes.chunks = writtenChunks();
		const drawn = notes.seen, loops = !!(notes.loop || notes.next);
		if (!habits) return answer;
		if (answer === undefined && (drawn || loops)) answer = {};
		if (!answer || typeof answer !== "object") return answer;
		const scene = answer.scene ?? (drawn?.scene.isScene ? drawn.scene : draftScene.children.length || !notes.scenes.length ? draftScene : notes.scenes[0]);
		const source = { ...answer, scene };
		const pose = (f, ...rest) => {
			run(notes, f / (answer.fps ?? 24));
			answer.frame?.(f, ...rest);
		};
		if (loops || answer.frame) source.frame = (...at) => { notes.redraw = () => pose(...at); pose(...at); };
		if (!answer.shot) {
			// A camera the scene moved itself: the one it returned, drew with, made, or was given.
			source.camera = answer.camera ?? (drawn?.camera) ?? (given.position.lengthSq() ? given : notes.cameras[0] ?? (notes.scenes.length ? notes.flat[0] : undefined) ?? given);
		}
		return source;
	}
	function build(make) {
		const began = performance.now(), release = pageNodes(notes);
		try {
			const made = timed(make);
			notes.took = performance.now() - began;
			const answer = read(made);
			if (!answer || typeof answer !== "object") return answer;
			const source = { ...answer };
			for (const name of ["frame", "cameraFrame", "shot"]) if (typeof answer[name] === "function") source[name] = (...at) => timed(() => answer[name](...at));
			return source;
		} finally {
			notes.making = false;
			release();
		}
	}
	return { page, build, renderer: tools, notes, get habits() { return habits; } };
}

// What changes on the editor's own page, looked at only while a scene is built.
let watch;

/**
 * An add-on may put a panel of its own on the page. The page is the editor's, so what came onto it
 * while the scene was built goes where the scene's own `document.body` is: nowhere to be seen.
 */
function pageNodes(notes) {
	const { body } = globalThis.document ?? {};
	if (!body || typeof MutationObserver !== "function") return ignore;
	watch ??= new MutationObserver(ignore);
	watch.observe(body, { childList: true });
	watch.takeRecords();
	return () => {
		const added = watch.takeRecords().flatMap(record => [...record.addedNodes]).filter(node => node.parentNode === body);
		watch.disconnect();
		// A module from before this is left as it was.
		if (notes.habits) for (const node of added) if (notes.body) notes.body.append(node); else node.remove();
	};
}

function run(notes, time) {
	notes.time = time;
	const next = notes.next, ms = time * 1000 + 1e-3; // no frame number worked out from it comes out one short
	notes.next = undefined;
	for (const step of next ?? []) step(ms);
	notes.loop?.(ms);
}

// How wide a lens stands in for a camera without perspective, in degrees.
const FLAT = 5;

/**
 * The view of a scene's camera, as the editor keeps one: a place, a direction and a lens. The camera itself may ride on
 * something that moves, or be an orthographic one, which a long lens from far away comes close to.
 */
function viewOf(own, notes) {
	const camera = new PerspectiveCamera().copy(own.isPerspectiveCamera ? own : new PerspectiveCamera(FLAT, (own.right - own.left) / (own.top - own.bottom)), false), size = new Vector3(), ahead = new Vector3();
	function follow() {
		own.updateMatrix();
		camera.matrix.copy(own.matrix);
		// The editor holds each root by a pivot of its own (bindRoot in source.js), which is not the scene's.
		for (let node = own.parent; node && node !== notes.scene && !notes.holders?.has(node); node = node.parent) {
			node.updateMatrix();
			camera.matrix.premultiply(node.matrix);
		}
		camera.matrix.decompose(camera.position, camera.quaternion, size);
		camera.near = own.near;
		camera.far = own.far;
		if (own.isPerspectiveCamera) { camera.fov = own.fov; camera.aspect = own.aspect; return; }
		const high = (own.top - own.bottom) / own.zoom, back = high / 2 / Math.tan(FLAT * Math.PI / 360);
		ahead.set(0, 0, -1).applyQuaternion(camera.quaternion);
		// What stands at the scene's middle keeps its size.
		const middle = Math.min(own.far, Math.max(own.near, -camera.position.dot(ahead)));
		camera.position.addScaledVector(ahead, middle - back);
		camera.position.add(size.set((own.left + own.right) / 2, (own.top + own.bottom) / 2, 0).applyQuaternion(camera.quaternion));
		camera.near = Math.max(0.1, back - middle);
		camera.far = back + own.far;
	}
	return { camera, follow };
}

const PROBES = 9, WORTH = 400, LONGEST = 2500;

/**
 * The camera that frame() moves, as a track of the film: posed on every frame, since nothing else says how it goes. A
 * scene that takes long to pose is posed as often as the time allows, and one whose camera stands still not at all.
 */
export function frameCamera(source, frames, toFrame, label, seek, notes) {
	const view = viewOf(source.camera, notes), { camera } = view, cuts = cutsOf(source, frames, toFrame, label), known = [], count = toFrame(frames);
	const { position } = camera, atOrigin = () => !position.x && !position.y && !position.z;
	const state = () => [...camera.position, ...camera.quaternion, camera.fov].join();
	const nowhere = () => { throw new TypeError("Nothing says where the camera is. Set camera.position and camera.lookAt, in frame(f) when it moves, or return shot(f,i,u){return[x,y,z,tx,ty,tz,fov]}."); };
	function wayOf(i) {
		if (!source.frame) view.follow();
		if (!source.frame) return atOrigin() ? nowhere() : { moves: false, step: 1 };
		const start = cuts[i].from, end = (cuts[i + 1]?.from ?? count) - 1, seen = new Set(), probes = new Set(Array.from({ length: PROBES }, (_, k) => start + Math.round((end - start) * k / (PROBES - 1))));
		const began = performance.now();
		for (const frame of probes) { seek(frame); seen.add(state()); }
		if (seen.size === 1 && atOrigin()) nowhere();
		const cost = (performance.now() - began) / probes.size * (end - start + 1);
		return { moves: seen.size > 1 || cost < WORTH, step: Math.max(1, Math.ceil(cost / LONGEST)) };
	}
	const way = i => known[i] ??= wayOf(i);
	return { camera, cuts, sample: view.follow, readsPose: i => way(i).moves,
		inside(start, end) {
			const { moves, step } = way(Math.max(0, cuts.findLastIndex(cut => start >= cut.from)));
			return moves ? Array.from({ length: Math.max(0, Math.ceil((end - start) / step) - 1) }, (_, k) => start + (k + 1) * step) : [];
		} };
}

/** The near and far a scene's own camera has. The editor and an export draw with them too. */
export function worldFor(camera, habits) {
	const { near, far } = camera ?? {}, world = Number.isFinite(far) && far > WORLD.cameraFar ? { ...WORLD, cameraFar: far } : WORLD;
	return habits && near > 0 && near !== 0.02 ? { ...world, cameraNear: near } : world;
}

const stageFields = ["background", "backgroundIntensity", "backgroundRotation", "backgroundBlurriness",
	"fog", "environment", "environmentIntensity", "environmentRotation"];
const forPage = ["stageCapture", "passes", "pixels", "layers"];
const OWN_LAYERS = ~0b111101; // 0 is seen anyway, 2 to 5 are the editor's (dualview.jsx)

/** What the module's scene and renderer ask of the stage, on every frame that is drawn. */
export function syncStage(stage, { scene, page }) {
	for (const key of stageFields) stage[key] = scene[key];
	if (!page?.habits) return;
	const { renderer, notes } = page, { fog } = scene, { composer } = notes;
	stage.background ??= renderer.backdrop();
	// A capture draws fog out to the horizon of the editor's own floor unless the look brings its range (stage-capture.jsx).
	stage.userData.stageCapture = fog?.isFog ? { fog: { near: fog.near, far: fog.far } } : undefined;
	stage.userData.passes = composer ? (...into) => renderer.compose(composer, ...into) : notes.passes ? (...into) => renderer.repeat(...into) : undefined;
	stage.userData.pixels = notes.pixels;
	stage.userData.layers = notes.camera?.layers.mask & OWN_LAYERS;
	if (notes.gl) renderer.look(notes.gl, notes.base);
}

/** Before a frame is posed: what the scene draws into textures while it is posed needs the mounted stage. */
export function wake({ page }) {
	const { notes } = page ?? {};
	if (!notes?.gl || !notes.hold) return;
	notes.hold = false;
	if (notes.held) notes.again();
}

/** The scene takes the editor's renderer. Answers how it is given back. */
export function takeStage(gl, stage, source) {
	const previous = Object.fromEntries(stageFields.map(key => [key, stage[key]])), { notes, renderer } = source.page, { before, back } = renderer.put(gl);
	Object.assign(stageGl, { gl, scene: stage });
	putChunks(notes.chunks);
	notes.taken = true;
	notes.earlier = null;
	if (source.page.habits) notes.pixels ??= pagePixels([source.scene, ...source.instances.roots()]);
	Object.assign(notes, { gl, base: before, sync: () => syncStage(stage, source) });
	return () => {
		notes.gl = notes.sync = undefined;
		notes.hold = true;
		Object.assign(stage, previous);
		for (const key of forPage) delete stage.userData[key];
		back();
	};
}

/** Whether the scene drew into a texture before there was a canvas, or on one that is gone: then it has to be built again. */
export const drawnElsewhere = ({ page: { notes } }) => !!notes.blind || !!(notes.used && notes.used !== stageGl.gl);
