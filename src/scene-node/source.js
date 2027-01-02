import * as THREE from "three";
import { draftShots, draftTools } from "./draft.js";
import { codeMotion } from "./code-motion.js";
import { createFigures } from "./figures.js";
import { createBodyMotion } from "./body-motion.js";
import { createCodeTravel } from "./code-travel.js";
import { createInstances } from "./instances.js";
import { distinctNames, rootIdentities } from "./root-identity.js";
import { sourceResources } from "./source-resources.js";
import { contactShadow, shadows } from "./shadows.js";
import { sceneLight } from "./scene-light.js";
import { looseThree } from "./loose-three.js";
import { shotReadsPose } from "./shot-reads-pose.js";
import { sourceLabels } from "./source-labels.js";
import { editorAspect } from "./editor-aspect.js";
import { dropPage, frameCamera, scenePage, worldFor } from "./scene-page.js";
import { captureFraming } from "../camera-move.js";
import { updateCameraBlock } from "../camera-block.js";
import { railFromKeys } from "../keyed-rail.js";
import { RAIL_FOLLOW_MIN_FRAMES } from "../camera-rail-schedule.js";
import { createShot } from "../cuts.js";
import { sameData } from "../same-json.js";
import { createSceneDocument, createSceneStage } from "../scenes.js";
import { createShotAuthoringDocument } from "../shot-authoring.js";
import { createSceneObject, EMPTY_KIND, sceneObjectHierarchyId } from "../scene-objects.js";
import { TIMELINE_FPS } from "../timeline-defaults.js";
import { SHOT_ASPECT_PRESETS } from "../stage-startup-defaults.js";
import { starterCamera, starterView } from "../../bin/scene/starter.mjs";
import { createCameraSampleCache } from "./source-camera-samples.js";

// The source owns animation below each root. A Studio transform lives above
// it, so path/key edits never feed last frame's world matrix into animation.
function bindRoot(root, id) {
	const pivot = root.position.clone(), rest = { position: pivot, quaternion: root.quaternion.clone() };
	const content = new THREE.Group();
	content.position.copy(pivot).negate();
	content.add(root);
	const record = { ...createSceneObject(EMPTY_KIND), id, name: root.userData.label || root.name,
		x: pivot.x, y: pivot.y, z: pivot.z };
	return { record, content, rest };
}

// The picture format a module's camera asks for. 1 is what Three.js gives a camera nobody set one for.
function aspectOf(camera) {
	if (!camera?.isPerspectiveCamera || camera.aspect === 1) return undefined;
	return Object.keys(SHOT_ASPECT_PRESETS).find(name => Math.abs(SHOT_ASPECT_PRESETS[name].aspect / camera.aspect - 1) < 0.02);
}

function cameraKey(camera, frame, angles) {
	angles.setFromQuaternion(camera.quaternion, "YXZ");
	return { frame, ease: "linear", framing: captureFraming({
		pos: camera.position, yaw: angles.y, pitch: angles.x, rollDeg: THREE.MathUtils.radToDeg(angles.z), fovDeg: camera.fov,
	}) };
}

export function createSource(factory, locale = "en", pool = new Map(), previous) {
	const resources = sourceResources(pool);
	try { return buildSource(factory, locale, resources, previous); }
	catch (error) { resources.dispose(undefined, undefined, dropPage()); throw error; }
}

function buildSource(factory, locale, resources, previous) {
	if (typeof factory !== "function") throw new TypeError("The scene module must have a default export that is a function.");
	const labels = sourceLabels(locale);
	const draft = draftTools(resources.material);
	const studio = (intensity, rotation) => resources.studio(draft.scene, intensity, rotation), sky = (...colors) => resources.sky(draft.scene, ...colors);
	const lit = sceneLight(draft.scene, resources.surround);
	const habits = scenePage(draft.scene), { page } = habits, notes = habits.notes;
	const source = habits.build(() => factory(Object.defineProperties({ ...draft, THREE, T: looseThree, label: labels.label, geometry: resources.geometry,
		material: resources.material, studio, sky, shadows, contactShadow, light: lit.light }, Object.getOwnPropertyDescriptors(page))));
	if (!source || typeof source !== "object") throw new TypeError("End the scene function with return{frames,frame(f){},shot(f,i,u){return[x,y,z,tx,ty,tz,fov]}}.");
	lit.finish();
	const { scene = source.shot ? draft.scene : undefined, title = "Scene", fps = TIMELINE_FPS, frames = fps * 10 } = source;
	if (!scene?.isScene || !Number.isFinite(fps) || fps <= 0 || !Number.isFinite(frames) || frames <= 0) {
		throw new TypeError("A scene needs a THREE.Scene and a positive frame count and frame rate");
	}
	const scale = TIMELINE_FPS / fps;
	const scaled = Math.round(frames * scale);
	if (scaled < 1 || scaled > 28800) throw new RangeError("A scene needs 1 to 28800 frames on the editor timeline");
	const frameCount = Math.max(24, scaled);
	const poster = THREE.MathUtils.clamp(Math.round((source.poster || 0) * scale), 0, frameCount - 1);
	const toFrame = (frame) => Math.round(frame * scale);
	const ownCamera = source.shot == null && habits.habits && source.camera?.isCamera && !source.cameraFrame;
	const track = ownCamera ? frameCamera(source, frames, toFrame, labels.label, seek, notes) : source.shot == null ? null : draftShots(source, frames, toFrame, labels.label);
	const camera = track?.camera ?? source.camera;
	const cuts = track?.cuts ?? (Array.isArray(source.cuts) ? source.cuts : [{ name: title, start: 0 }]);
	Object.assign(notes, { scene, camera: source.camera ?? camera, view: camera, again() { lastFrame = undefined; } });
	const cameraSamples = createCameraSampleCache(frameCount, camera);
	const { rememberCameraState, cameraStateMatches, cachedCameraKey, rememberCameraKey } = cameraSamples;
	let lastFrame, disposed = false, staticSource = false;
	const timeOf = frame => Math.max(0, Math.min(frames - 1, frame / scale));
	const readsPose = ownCamera ? track.readsPose : track && shotReadsPose(track, toFrame(frames), seek, timeOf);
	function seek(frame, cameraOnly = false) {
		if (lastFrame === frame) return;
		const f = timeOf(frame);
		const cut = Math.max(0, cuts.findLastIndex(entry => track ? frame >= entry.from : f >= entry.start));
		// An independent camera curve can be sampled without animating every
		// mesh and particle. A camera-only sample never warms the frame cache.
		// A camera-only sample never needs body, shadow, or instance work when the
		// source has no camera-driving callback. The camera cannot change there.
		const sampleOnly = cameraOnly && (!source.frame || (track ? !readsPose(cut) : source.cameraFrame));
		// A source with no frame, camera curve, shot track or figures cannot change
		// between timeline frames. Keep the first seek's setup, then only advance
		// the cache. New instances initialize themselves when mounted.
		if (staticSource && !sampleOnly && lastFrame !== undefined) {
			lastFrame = frame;
			return;
		}
		// A failed frame may have partially mutated the scene. Its caller must
		// be able to seek back to the previously displayed time.
		lastFrame = undefined;
		if (!sampleOnly) {
			figures.before();
			source.frame?.(f, f, cut);
			figures.after(frame);
		}
		if (track) track.sample(frame, f, cut);
		else source.cameraFrame?.(f, cut);
		rememberCameraState();
		if (sampleOnly) return;
		instances.sync();
		lastFrame = frame;
	}
	const sceneId = "source-" + encodeURIComponent(source.id || "main");
	const roots = scene.children.filter(root => {
		if (root.userData.pick === false) root.traverse(child => { child.raycast = () => {}; });
		if (!root.name && root.userData.cozyId != null) root.name = root.userData.cozyId;
		return root.name && !root.userData.locked && !root.isLight && !root.isCamera;
	});
	distinctNames(roots);
	const identities = rootIdentities(sceneId, roots, previous);
	const bindings = new Map(identities.roots.map(({ id }, i) => [id, bindRoot(roots[i], id)]));
	const figures = createFigures(bindings);
	staticSource = typeof source.frame !== "function" && !track && typeof source.cameraFrame !== "function" && figures.list.length === 0;
	const instances = createInstances(bindings, { staticSource });
	notes.holders = new Set(instances.roots());
	const middleOf = codeMotion({ bindings, seek, frameCount, shownFrame: () => lastFrame ?? poster,
		anchorOf: id => figures.list.filter(figure => figure.owner === id).map(({ fkJoints }) => fkJoints.get("chest") ?? fkJoints.get("spine") ?? fkJoints.get("hips"))[0]?.bone });
	const shownFrame = () => lastFrame ?? poster;
	// Where the editor's big view starts: the view the module names, the starter's while its camera is where the starter
	// put it, else the shot camera's own place and direction.
	const named = source.editor ?? (camera?.position.equals(new THREE.Vector3(...starterCamera)) ? starterView : null);
	function editor(view, pane) {
		if (!named) return camera?.isPerspectiveCamera
			? { position: camera.position.clone(), target: new THREE.Vector3(0, 0, -1).applyQuaternion(camera.quaternion).add(camera.position) } : null;
		const position = new THREE.Vector3(...named.position), target = new THREE.Vector3(...named.target);
		const aspect = editorAspect(view, pane);
		// Keep the authored horizontal span visible when the panels leave a portrait viewport.
		if (named.width > 0 && aspect > 0) {
			const distance = named.width / (2 * aspect * Math.tan(THREE.MathUtils.degToRad(view.fov / 2)));
			if (position.distanceTo(target) < distance) position.sub(target).setLength(distance).add(target);
		}
		return { position, target };
	}
	function sampleCut(cut, index, legacy = false) {
		const start = toFrame(cut.start), end = toFrame(cuts[index + 1]?.start ?? frames) - 1;
		return sampleShot(cut.name, start, end, (cut.keys ?? []).map(toFrame), legacy);
	}
	// The module's camera over these frames, as a shot of the editor.
	function sampleShot(name, start, end, keyed = [], legacy = false) {
		const inside = track?.inside ? track.inside(start, end) : track
			? Array.from({ length: Math.max(0, end - start - 1) }, (_, i) => start + i + 1)
			: keyed.filter(f => f > start && f < end);
		// A bare Three.js camera can move out and back between identical endpoints.
		// A bare camera cannot move between two endpoints. Probing its interior
		// frames only adds engine work. Keep the probes for authored frame or
		// camera curves, where a move can leave and return to the same endpoint.
		const canMoveBetweenKeys = track || typeof source.frame === "function" || typeof source.cameraFrame === "function";
		const probe = !legacy && canMoveBetweenKeys && !inside.length && end - start + 1 >= RAIL_FOLLOW_MIN_FRAMES;
		if (probe) {
			for (let i = 1; i < 8; i++) inside.push(start + Math.round((end - start) * i / 8));
		}
		const angles = new THREE.Euler();
		const staticCamera = !track && !source.frame && !source.cameraFrame;
		if (staticCamera) {
			const cached = cachedCameraKey(start);
			const key = cached && cameraStateMatches() ? cached : (() => {
				seek(start, true);
				const value = cameraKey(camera, start, angles);
				rememberCameraKey(value);
				return value;
			})();
			const frames = [start, ...new Set(inside), end];
			const keys = frames.map(frame => ({ frame, ease: "linear", framing: key.framing }));
			const shot = createShot(name, start, end, keys);
			const rail = railFromKeys(shot);
			if (rail) shot.camera = updateCameraBlock(shot.camera, rail);
			return shot;
		}
		let endWasSampled = false;
		const keys = [start, ...new Set(inside), end].map(frame => {
			const cached = cachedCameraKey(frame);
			if (cached && cameraStateMatches()) return cached;
			if (cached) cameraSamples.clear();
			seek(frame, true);
			const key = cameraKey(camera, frame, angles);
			rememberCameraKey(key);
			if (frame === end) endWasSampled = true;
			return key;
		});
		// Preserve the old postcondition that sampling leaves the source camera at
		// the shot's final frame, even when every requested key was cached.
		if (!endWasSampled) seek(end, true);
		const still = (probe || track) && keys.length > 2 && keys.every(key => sameData(key.framing, keys[0].framing));
		const shot = createShot(name, start, end, still ? [keys[0], keys.at(-1)] : keys);
		const rail = railFromKeys(shot);
		if (rail) shot.camera = updateCameraBlock(shot.camera, rail);
		return shot;
	}
	function createDocument() {
		const document = createSceneDocument();
		notes.hold = true; // till the stage is mounted, nothing is drawn into a texture (scene-page.js)
		const shots = camera?.isPerspectiveCamera ? cuts.map((cut, index) => sampleCut(cut, index)) : [];
		document.activeSceneId = sceneId;
		Object.assign(document.scenes[0], {
			id: sceneId, name: title, stage: createSceneStage({ floor: false, shotAspect: aspectOf(camera) }),
			objects: [...bindings.values()].map(({ record }) => ({ ...record })),
			shotDocument: createShotAuthoringDocument({ frameCount, shots }),
		});
		seek(poster);
		return document;
	}
	return {
		title, scene, camera, sceneId, identities, editor, page: habits, instances, poster, seek, createDocument, sampleShot, middleOf, figures,
		bodyMotion: createBodyMotion({ figures, seek, frameCount, shownFrame }),
		codeTravel: createCodeTravel({ bindings, figures, seek, frameCount, shownFrame }),
		mergeKeys(id, rows, part) {
			const back = shownFrame();
			try { return figures.merge(id, rows, part, frameCount - 1, seek); } finally { seek(back); figures.show(back); }
		},
		showFigures: () => figures.show(shownFrame()),
		grid: source.grid === true,
		dispose() {
			if (disposed) return;
			disposed = true;
			notes.drop();
			resources.dispose(scene, bindings, notes);
			source.dispose?.();
		},
		// Only upgrade untouched source moves in older projects. Never replace a
		// drawn rail, a trimmed shot, edited keys or an explicitly removed rail.
		restoreRails(document) {
			if (!camera?.isPerspectiveCamera) return;
			const scene = document.scenes.find(entry => entry.id === sceneId);
			for (const shot of scene?.shotDocument?.shots ?? []) {
				const block = shot.camera;
				if (block.mode !== "keys" || block.cameraRail || block.railFollow || shot.subjectIds?.length) continue;
				const index = cuts.findIndex(cut => toFrame(cut.start) === shot.startFrame);
				if (index < 0 || shot.endFrame !== toFrame(cuts[index + 1]?.start ?? frames) - 1) continue;
				const original = sampleCut(cuts[index], index, true);
				if (!original.camera.keyedRail || shot.cameraKeys.length !== original.cameraKeys.length) continue;
				if (shot.cameraKeys.every(({ frame, ease, framing }, i) => {
					const key = original.cameraKeys[i], other = key.framing;
					return frame === key.frame && ease === key.ease && framing.yaw === other.yaw && framing.pitch === other.pitch
						&& framing.fovDeg === other.fovDeg && Math.abs((framing.rollDeg ?? 0) - (other.rollDeg ?? 0)) < 1e-9
						&& ["x", "y", "z"].every(axis => framing.pos[axis] === other.pos[axis]);
				})) shot.camera = updateCameraBlock(block, railFromKeys(shot));
			}
			seek(poster);
		},
		localizeDefaults(document, session) {
			const names = new Map(cuts.map(cut => [toFrame(cut.start), cut.name]));
			labels.restore(document, session, { sceneId, title, instances, cuts: names });
		},
		// Extend the editor, preview and export cameras together for distant scenery.
		get world() { return worldFor(camera, habits.habits); }, // frame() may set what the camera reaches
		selectionFor({ id, objects, shotDocument }) {
			if (source.select === "none") return "shot";
			if (id === sceneId && shotDocument?.shots?.length) return "camera";
			const first = objects.find(object => instances.bindingFor(object) && !object.hidden);
			return first && sceneObjectHierarchyId(first.id);
		},
		applies(id, objects) {
			return id === sceneId || (!id?.startsWith("source-") && objects.some(object => instances.bindingFor(object)));
		},
	};
}
