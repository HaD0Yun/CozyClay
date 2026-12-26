import * as THREE from "three";
import { draftShots, draftTools } from "./draft.js";
import { codeMotion } from "./code-motion.js";
import { createFigures } from "./figures.js";
import { createBodyMotion } from "./body-motion.js";
import { createCodeTravel } from "./code-travel.js";
import { createInstances } from "./instances.js";
import { rootIdentities } from "./root-identity.js";
import { sourceResources } from "./source-resources.js";
import { contactShadows, shadows } from "./shadows.js";
import { sourceLabels } from "./source-labels.js";
import { editorAspect } from "./editor-aspect.js";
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
import { WORLD } from "../world-scale.js";
import { SHOT_ASPECT_PRESETS } from "../stage-startup-defaults.js";
import { starterCamera, starterView } from "../../bin/scene/starter.mjs";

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
	catch (error) { resources.dispose(); throw error; }
}

function buildSource(factory, locale, resources, previous) {
	if (typeof factory !== "function") throw new TypeError("The scene module must have a default export that is a function.");
	const renderer = {};
	const labels = sourceLabels(locale);
	const contacts = contactShadows();
	const draft = draftTools();
	const source = factory({ ...draft, THREE, renderer, label: labels.label, geometry: resources.geometry,
		material: resources.material, studio: (intensity, rotation) => resources.studio(draft.scene, intensity, rotation),
		sky: (...colors) => resources.sky(draft.scene, ...colors), shadows, contactShadow: contacts.contactShadow });
	const { scene = source.shot ? draft.scene : undefined, title = "Scene", fps = TIMELINE_FPS, frames = fps * 10 } = source;
	if (!scene?.isScene || !Number.isFinite(fps) || fps <= 0 || !Number.isFinite(frames) || frames <= 0) {
		throw new TypeError("A scene needs a THREE.Scene and a positive frame count and frame rate");
	}
	const syncShadows = contacts.finish();
	const scale = TIMELINE_FPS / fps;
	const scaled = Math.round(frames * scale);
	if (scaled < 1 || scaled > 28800) throw new RangeError("A scene needs 1 to 28800 frames on the editor timeline");
	const frameCount = Math.max(24, scaled);
	const poster = THREE.MathUtils.clamp(Math.round((source.poster || 0) * scale), 0, frameCount - 1);
	const toFrame = (frame) => Math.round(frame * scale);
	const track = source.shot == null ? null : draftShots(source, frames, toFrame, labels.label);
	const camera = track?.camera ?? source.camera;
	const cuts = track?.cuts ?? (Array.isArray(source.cuts) ? source.cuts : [{ name: title, start: 0 }]);
	// Camera-only sampling is deterministic for a source revision. Keep compact
	// framing values so shot creation and legacy-rail repair do not rerun the
	// same callback for every frame.
	let cameraSampleValues = null, cameraSampled = null, lastCameraState = null;
	function rememberCameraState() {
		if (!camera?.position || !camera.quaternion) return;
		lastCameraState ??= Array(8);
		lastCameraState[0] = camera.position.x;
		lastCameraState[1] = camera.position.y;
		lastCameraState[2] = camera.position.z;
		lastCameraState[3] = camera.quaternion.x;
		lastCameraState[4] = camera.quaternion.y;
		lastCameraState[5] = camera.quaternion.z;
		lastCameraState[6] = camera.quaternion.w;
		lastCameraState[7] = camera.fov;
	}
	function cameraStateMatches() {
		return lastCameraState && camera?.position && camera.quaternion
			&& [camera.position.x, camera.position.y, camera.position.z, camera.quaternion.x, camera.quaternion.y,
				camera.quaternion.z, camera.quaternion.w, camera.fov].every((value, index) => value === lastCameraState[index]);
	}
	function cachedCameraKey(frame) {
		if (!cameraSampled?.[frame]) return null;
		const offset = frame * 7, values = cameraSampleValues;
		const rollDeg = values[offset + 6];
		return { frame, ease: "linear", framing: {
			pos: { x: values[offset], y: values[offset + 1], z: values[offset + 2] },
			yaw: values[offset + 3], pitch: values[offset + 4], fovDeg: values[offset + 5],
			...(Number.isFinite(rollDeg) ? { rollDeg } : {}),
		} };
	}
	function rememberCameraKey(key) {
		const { frame, framing } = key;
		if (!cameraSampleValues) {
			cameraSampleValues = new Float64Array(frameCount * 7);
			cameraSampled = new Uint8Array(frameCount);
		}
		const offset = frame * 7;
		cameraSampleValues[offset] = framing.pos.x;
		cameraSampleValues[offset + 1] = framing.pos.y;
		cameraSampleValues[offset + 2] = framing.pos.z;
		cameraSampleValues[offset + 3] = framing.yaw;
		cameraSampleValues[offset + 4] = framing.pitch;
		cameraSampleValues[offset + 5] = framing.fovDeg;
		cameraSampleValues[offset + 6] = framing.rollDeg ?? Number.NaN;
		cameraSampled[frame] = 1;
	}
	let lastFrame, disposed = false, staticSource = false, shadowsSynced = false;
	function seek(frame, cameraOnly = false) {
		if (lastFrame === frame) return;
		const f = Math.max(0, Math.min(frames - 1, frame / scale));
		const cut = Math.max(0, cuts.findLastIndex(entry => track ? frame >= entry.from : f >= entry.start));
		// An independent camera curve can be sampled without animating every
		// mesh and particle. A camera-only sample never warms the frame cache.
		const sampleOnly = cameraOnly && (track || source.cameraFrame);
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
		// A static source only needs its contact batches built once. Sources that
		// animate a body or run a frame callback keep syncing on full seeks.
		if (!shadowsSynced || source.frame || figures.hasMotion?.()) {
			syncShadows?.();
			shadowsSynced = true;
		}
		instances.sync();
		lastFrame = frame;
	}
	const sceneId = "source-" + encodeURIComponent(source.id || "main");
	const roots = scene.children.filter(root => {
		if (root.userData.pick === false) root.traverse(child => { child.raycast = () => {}; });
		if (!root.name && root.userData.cozyId != null) root.name = root.userData.cozyId;
		return root.name && !root.userData.locked && !root.isLight && !root.isCamera;
	});
	const identities = rootIdentities(sceneId, roots, previous);
	const bindings = new Map(identities.roots.map(({ id }, i) => [id, bindRoot(roots[i], id)]));
	const instances = createInstances(bindings);
	const figures = createFigures(bindings);
	staticSource = typeof source.frame !== "function" && !track && typeof source.cameraFrame !== "function" && figures.list.length === 0;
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
		const inside = track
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
		let endWasSampled = false;
		const keys = [start, ...new Set(inside), end].map(frame => {
			const cached = cachedCameraKey(frame);
			if (cached && cameraStateMatches()) return cached;
			if (cached) cameraSampleValues = cameraSampled = null;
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
		title, scene, camera, sceneId, identities, editor, renderer, instances, poster, seek, createDocument, sampleShot, middleOf, figures,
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
			resources.dispose(scene, bindings);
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
		world: Number.isFinite(camera?.far) && camera.far > WORLD.cameraFar ? { ...WORLD, cameraFar: camera.far } : WORLD,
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
