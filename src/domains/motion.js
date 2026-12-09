import { useState, useEffect, useSyncExternalStore, useRef, useMemo } from "react";
import { createDocumentStore } from '../document-store.js';
import { useChangedState, useDocumentDomain } from '../store/use-document-store.js';
import { REST_BONES } from "../app-stage.jsx";
import { copyPhysicsKeys } from "../motion/physics-review.js";
import {
	createIkState,
	ikTouch,
	ikKeyframes,
	ikRemoveKeyframe,
	ikSeedTargets,
	ikBakeKeyframe,
	ikEvaluate,
	resolveIkRig,
} from "../motion/ik.js";
import * as THREE from "three";
import { StudioProtocolError } from "../studio-agent-protocol.js";
import { registerCastRigs } from "../character-rig.js";
import { advancePlayback, installPlaybackApplier } from "./playback.js";
import { ko } from "../locale.js";
import { isProxyFigure } from "../scenes.js";
import { refuseRigOnly } from "../character-kind.js";
import { restoreBindPositions, applyPose, applyHipsOffset } from "../poses.js";
import { restFingers } from "../motion/fingers.js";
import { applyRangePin, normalizeRangePin, rangePinTracks, removeRangePinKeys } from "../motion/range-pin.js";
import { rangePinObjectMatrixAt } from "../range-pin-object-transform.js";
import { PLACEMENT_TRACK, placementRows } from "../motion/placement-keys.js"; import { createPoseKeys } from "./motion/pose-keys.js";
import { ensureRangePinState, sameRangePinPreview } from "./motion/motion-range-pin-rules.js";

import { takeSource, normalizeTakeSource, compileTakeSource, renderTakeEdit } from "./motion/take-source.js"; import { applyBaked } from "../motion3/take-baked.js"; import { convertBandKeys } from "../motion/fix-keys.js";
import { characterName } from "../character-name.js";
import { sameMotionIntent, emptyMotionLayer, encodeMotionKeys, decodeMotionKeys, cloneRangePin, encodeRangePins, decodeRangePins, encodeRangePinResiduals, decodeRangePinResiduals } from "./motion/motion-intent-codec.js";
// Plain intent owns take identities and JSON keys. Decoded buffers and rig
// preimages are copy-on-record runtime resources, never mutable store values.
export function createMotionDomain(appContext, characters) {
	const takes = new Map(), decoded = new WeakMap(), rigImages = new WeakMap();
	const references = entries => registerCastRigs(entries).map(entry => { // imported rigs register before their saved takes compile
		const saved = normalizeTakeSource(entry.motionTake), take = saved ? restoredTake(entry.id, saved) : null;
		// The saved Pose-mode / IK edits come back with the scene (scenes.js ikEdits).
		const edits = entry.ikEdits;
		return { id: entry.id, take, fullTake: take, ikKeys: edits?.keys ?? [], ikPins: edits?.pins ?? [], ikPinResiduals: edits?.pinResiduals ?? [] };
	});
	// A take v3 keeps its source (spec, placement, scene) in the authored layer, so a reload
	// or an undo past a pruned resource compiles the same bones again (take-source.js).
	function snapshotTake(take, resourceId = crypto.randomUUID(), source = null, stored = true) {
		if (!take) return null;
		if (take.resourceId) return { ...take };
		if (stored) takes.set(resourceId, structuredClone(take));
		source ??= takeSource(take, appContext.shared.storeRef?.current?.objects ?? appContext.shared.sceneObjects);
		return { resourceId, frames: take.frames, fps: take.fps, prompt: take.prompt ?? '', studioTakeId: take.studioTakeId ?? resourceId, ...(source ? { source } : {}), ...(take.edit ? { edit: take.edit } : {}), ...(take.baked ? { baked: take.baked } : {}) };
	}
	const restoredTake = (id, { takeId, edit, baked, ...source }) => snapshotTake({ schema: source.schema, frames: Math.round(source.spec.frames), fps: 24,
		prompt: source.spec.label ?? '', studioTakeId: takeId, edit, baked }, `restore:${id}:${takeId ?? 'take-v3'}`, source, false);
	const normalize = rows => rows.map(row => ({ ...emptyMotionLayer(row.id), ...row,
		take: snapshotTake(row.take), fullTake: snapshotTake(row.fullTake ?? row.take),
		ikKeys: convertBandKeys(row.ikKeys ?? [], (row.take?.frames ?? Infinity) - 1), ikPins: row.ikPins ?? [], ikPinResiduals: row.ikPinResiduals ?? [], committedIkEdits: row.committedIkEdits ?? [] }));
	let native = createDocumentStore({ owned: { motion: normalize(references(characters)) } });
	const listeners = new Set(), notify = () => { for (const listener of listeners) listener(); };
	let release = native.subscribe(notify), viewRevision = 0;
	const documentStore = { ...Object.fromEntries(Object.keys(native).map(key => [key, (...args) => native[key](...args)])),
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); } };
	const read = () => documentStore.read('motion'), layer = id => read().find(row => row.id === id) ?? emptyMotionLayer(id);
	function materialize(take) {
		if (take?.source && !takes.has(take.resourceId)) {
			try { const compiled = compileTakeSource(take.source); if (compiled) takes.set(take.resourceId, compiled); }
			catch (error) { console.warn('[cozyclay] could not compile the saved take', error); }
		}
		if (!take || !takes.has(take.resourceId)) return null;
		if (!decoded.has(take)) {
			const { resourceId, ...metadata } = take;
			decoded.set(take, renderTakeEdit(applyBaked({ ...takes.get(resourceId), ...metadata }))); // merged hand fixes first (source frames), then the timing edit
		}
		return decoded.get(take);
	}
	const motionFor = id => materialize(layer(id).take), fullMotionFor = id => materialize(layer(id).fullTake), visibleMotion = motionFor;
	const frame = () => appContext.live.state?.timeline.currentFrame ?? 0, rigFor = id => appContext.shared.rigs[id];
	// Rig-only tools refuse a capsule figure by name before looking for its rig.
	const rigOnly = (id, feature) => refuseRigOnly(appContext.storeDomain('cast')?.read().find(row => row.id === id), feature);
	function rigSnapshots() {
		return new Map(Object.entries(appContext.shared.rigs).map(([id, rig]) => [id, appContext.shared.snapshotExportRig(rig)]));
	}
	let publishedIds = new Set();
	function project() {
		const cast = appContext.storeDomain('cast'), states = appContext.shared.ikStatesRef.current, savedRigs = rigImages.get(read());
		const ids = new Set([...publishedIds, ...read().map(row => row.id)]);
		for (const id of ids) {
			const row = layer(id), take = visibleMotion(id), full = fullMotionFor(id);
			cast.publishMotion(id, take); cast.publishPlacement?.(id, placementRows(row.ikKeys));
			if (full) appContext.shared.motionFullRef.current.set(id, full); else appContext.shared.motionFullRef.current.delete(id);
			const state = states.get(id) ?? createIkState();
			state.keys = decodeMotionKeys(row.ikKeys); state.tracked = new Set([...state.keys.values()].flatMap(entry => [...entry.keys()]).filter(track => track !== PLACEMENT_TRACK));
			state.pins = decodeRangePins(row.ikPins);
			state.pinResiduals = decodeRangePinResiduals(row.ikPinResiduals);
			states.set(id, state);
			const rig = rigFor(id);
			if (rig) {
				const resolved = resolveIkRig(rig); if (resolved) Object.assign(state, resolved, { rig });
				if (savedRigs?.has(id)) appContext.shared.restoreExportRig(savedRigs.get(id));
				else if (resolved) poseKeys.poseRig(id, rig, resolved, state, take, frame());
			}
		}
		publishedIds = new Set(read().map(row => row.id));
		// A first character added to an empty stage left no layer loaded (null): its own layer is the one on screen.
		const id = appContext.shared.loadedLayerCharRef.current ?? (appContext.shared.loadedLayerCharRef.current = appContext.shared.activeChar?.id ?? null);
		// A character without a motion row keeps its live IK state in the map, so its first drag bakes; a swapped-in state keeps the chains App resolved for the rig on screen (a re-projection, A/B, otherwise left every drag without a chain).
		const live = appContext.shared.ikStateRef.current, next = states.get(id) ?? states.set(id, createIkState()).get(id); if (next !== live && !next.chains && live?.chains && live.rig === appContext.shared.activeRig) Object.assign(next, { chains: live.chains, fkJoints: live.fkJoints, rig: live.rig }); appContext.shared.ikStateRef.current = next;
		appContext.shared.bufferRef.current = { ...appContext.shared.bufferRef.current, motion: visibleMotion(id), ik: appContext.shared.ikStateRef.current };
		domain.onProject?.(); viewRevision++;
	}
	const poseKeys = createPoseKeys({ appContext, rigFor, visibleMotion: id => visibleMotion(id), editKeys: (id, mutate) => editKeys(id, mutate) });
	const unsubscribe = documentStore.subscribe(project);
	function write(update) {
		return documentStore.write('motion', before => {
			const next = normalize(typeof update === 'function' ? update(before) : update);
			return sameMotionIntent(before, next) ? before : next;
		});
	}
	function writeLayer(id, patch) {
		return write(rows => rows.some(row => row.id === id) ? rows.map(row => row.id === id ? { ...row, ...patch } : row) : [...rows, { ...emptyMotionLayer(id), ...patch }]);
	}
	function pruneTakes() {
		const history = documentStore.history(), ids = new Set([read(), ...[...history.past, history.present, ...history.future].map(entry => entry.snapshot.motion)]
			.flatMap(rows => rows.flatMap(row => [row.take?.resourceId, row.fullTake?.resourceId])).filter(Boolean));
		for (const id of takes.keys()) if (!ids.has(id)) takes.delete(id);
	}
	function beginAction(preimages = null) {
		// The bus passes a target id; an explicit preview commit can override
		// only its rig's preimage without retaining the preview in Undo.
		rigImages.set(read(), new Map([...(gesture?.rigs ?? rigSnapshots()), ...(preimages instanceof Map ? preimages : [])]));
		const session = documentStore.beginAction('motion');
		return { ...session,
			run(fn) { return session.run(() => fn()); },
			commit() { const result = session.commit(); rigImages.set(read(), rigSnapshots()); pruneTakes(); return result; },
		};
	}
	function setKeys(id, keys) { return writeLayer(id, { ikKeys: encodeMotionKeys(keys) }); }
	function setRangePinState(id, state) {
		return writeLayer(id, { ikKeys: encodeMotionKeys(state.keys), ikPins: encodeRangePins(state.pins), ikPinResiduals: encodeRangePinResiduals(state.pinResiduals) });
	}
	function rangePinState(id) {
		const row = layer(id), keys = decodeMotionKeys(row.ikKeys);
		return { ...createIkState(), keys, tracked: new Set([...keys.values()].flatMap(entry => [...entry.keys()])), pins: decodeRangePins(row.ikPins), pinResiduals: decodeRangePinResiduals(row.ikPinResiduals) };
	}
	function removePin(id, pinId) {
		const state = rangePinState(id);
		removeRangePinKeys(state, pinId); state.pins.delete(pinId); state.pinResiduals.delete(pinId);
		setRangePinState(id, state);
	}
	function bakeRangePin(id, spec, replaceExisting = false, projectionOnly = false) {
		rigOnly(id, 'ik');
		const motion = motionFor(id), rig = rigFor(id), resolved = rig && resolveIkRig(rig);
		if (!motion || !resolved) throw new StudioProtocolError('TARGET_NOT_READY', 'Load a take and rig for this character first.');
		const pin = normalizeRangePin(spec, { clipFrames: motion.frames }), state = rangePinState(id);
		const tracks = rangePinTracks(pin);
		const overlap = [...state.pins.values()].find(other => other.id !== pin.id && rangePinTracks(other).some(track => tracks.includes(track)) && Math.max(pin.startFrame, other.startFrame) <= Math.min(pin.endFrame, other.endFrame));
		if (overlap) throw new StudioProtocolError('INVALID_ARGUMENT', 'A required track already has an overlapping pin.');
		for (let at = pin.startFrame; at <= pin.endFrame; at++) {
			const entry = state.keys.get(at); if (!entry) continue;
			for (const track of tracks) if (entry.has(track) && entry.get(track).pin !== pin.id) {
				if (!replaceExisting) throw new StudioProtocolError('INVALID_ARGUMENT', 'Confirm Replace existing keys before applying this pin.');
				entry.delete(track);
			}
			if (!entry.size) state.keys.delete(at);
		}
		const objectWorldMatrix = (objectId, at) => {
			const object = appContext.shared.sceneObjects.find(entry => entry.id === objectId);
			if (!object) return null;
			const local = rangePinObjectMatrixAt(object, at, { frameCount: motion.frames, fps: motion.fps }, new THREE.Matrix4());
			const parent = object.attach && appContext.shared.attachFrameRef?.current?.(object.attach.characterId, object.attach.bone ?? null, new THREE.Matrix4());
			return parent ? parent.multiply(local) : local;
		};
		const applyRaw = at => appContext.shared.poseMemberAtFrame(rig, motion, null, at);
		const savedKeys = state.keys;
		let result;
		try {
			result = applyRangePin({ ...resolved, ikState: state, pin, objectWorldMatrix, applyRaw,
				applyLayer(at) { applyRaw(at); ikEvaluate(resolved.chains, state, at, resolved.fkJoints, 6); } });
		} finally { state.keys = savedKeys; }
		removeRangePinKeys(state, pin.id);
		for (const [at, entry] of result.entries) {
			let frameEntry = state.keys.get(at); if (!frameEntry) state.keys.set(at, (frameEntry = new Map()));
			for (const [track, key] of entry) { frameEntry.set(track, key); state.tracked.add(track); }
		}
		state.pins.set(pin.id, cloneRangePin(pin));
		state.pinResiduals.set(pin.id, result.residuals.map(entry => ({ ...entry })));
		// A reload refreshes only the projected bake; authored edits use the bus.
		if (projectionOnly) Object.assign(appContext.shared.ikStatesRef.current.get(id), state);
		else setRangePinState(id, state);
		return { residuals: result.residuals };
	}
	function editKeys(id, mutate) {
		const state = { ...createIkState(), keys: decodeMotionKeys(layer(id).ikKeys) };
		state.tracked = new Set([...state.keys.values()].flatMap(entry => [...entry.keys()]));
		const result = mutate(state); setKeys(id, state.keys); return result;
	}
	function setKey(id, at, tracks) {
		editKeys(id, state => {
			const incoming = decodeMotionKeys([{ frame: at, tracks }]).get(at), entry = state.keys.get(at) ?? new Map();
			for (const [track, key] of incoming) entry.set(track, key); state.keys.set(at, entry);
		});
	}
	function moveKey(id, from, to) {
		if (from === to) return;
		editKeys(id, state => {
			if (!state.keys.has(from) || state.keys.has(to)) throw new StudioProtocolError('INVALID_ARGUMENT', `Cannot move IK key ${from} to occupied frame ${to}.`);
			const entry = state.keys.get(from);
			state.keys.delete(from); state.keys.set(to, entry);
		});
	}
	function synchronizeTimeline() { appContext.storeDomain('cast').syncTimeline(); }
	// Install a take (motion.compile): one descriptor serves as both the visible and the full take.
	function replace(id, take, { ikKeys = [], ikPins = [], ikPinResiduals = [] } = {}) {
		const descriptor = snapshotTake(take);
		writeLayer(id, { take: descriptor, fullTake: descriptor, ikKeys, ikPins, ikPinResiduals, committedIkEdits: [] });
		synchronizeTimeline();
	}
	function clear(id) {
		writeLayer(id, { take: null, fullTake: null, ikKeys: [], ikPins: [], ikPinResiduals: [], committedIkEdits: [] });
		synchronizeTimeline();
	}
	// The timeline's IK key button: the tracked parts as the rig shows them at `at`, keyed through the bus.
	function bakeCurrentKey(id, at) {
		const rig = rigFor(id), resolved = rig && resolveIkRig(rig);
		if (!resolved) return null;
		// The loaded character's tracks are on the live slot, as in ikStateFor.
		const scratch = { ...createIkState(), tracked: new Set((id === appContext.shared.loadedLayerCharRef.current ? appContext.shared.ikStateRef.current : appContext.shared.ikStatesRef.current.get(id))?.tracked) };
		ikBakeKeyframe(resolved.chains, scratch, at, resolved.fkJoints);
		const keyed = encodeMotionKeys(scratch.keys)[0];
		return keyed ? run('ik.setKey', { characterId: id, frame: at, tracks: keyed.tracks }) : null;
	}
	function keyPose(id, at, pose) {
		rigOnly(id, 'pose');
		const rig = rigFor(id), resolved = rig && resolveIkRig(rig);
		if (!resolved) throw new StudioProtocolError('TARGET_NOT_READY', 'The character rig is not loaded.');
		restoreBindPositions(rig); restFingers(resolved.fkJoints); applyPose(rig, { ...REST_BONES, ...pose.bones }); applyHipsOffset(rig, pose.rootY ?? 0);
		editKeys(id, state => {
			state.tracked = new Set([...resolved.chains.keys(), ...resolved.fkJoints.keys()]);
			ikBakeKeyframe(resolved.chains, state, at, resolved.fkJoints);
		});
	}
	function run(id, args) {
		const result = appContext.bus.run(id, args);
		const checked = receipt => { if (!receipt.ok) throw new StudioProtocolError(receipt.code, receipt.message); return receipt; };
		return result?.then ? result.then(checked) : checked(result);
	}
	let gesture = null;
	function finishGesture(cancel = false) {
		if (!gesture) return;
		const active = gesture; gesture = null; active.unsubscribe?.(); active.release?.();
		if (cancel && !active.txId) for (const image of active.rigs.values()) appContext.shared.restoreExportRig(image);
		if (active.txId) return run(cancel ? 'run.cancel' : 'run.commit', { txId: active.txId });
	}
	function beginGesture() {
		if (gesture) return;
		const commit = () => finishGesture(), cancel = () => finishGesture(true), key = event => { if (event.key === 'Escape') cancel(); };
		const events = { pointerup: commit, pointercancel: cancel, blur: commit, keydown: key };
		for (const [name, handler] of Object.entries(events)) globalThis.window?.addEventListener?.(name, handler);
		gesture = { rigs: rigSnapshots(), release() { for (const [name, handler] of Object.entries(events)) globalThis.window?.removeEventListener?.(name, handler); } };
	}
	function edit(id, args) {
		if (!gesture) return run(id, args);
		if (gesture.id && gesture.id !== id) { finishGesture(); beginGesture(); }
		if (!gesture.txId) {
			gesture.id = id; gesture.txId = run('run.begin', { id, args }).txId;
			gesture.unsubscribe = appContext.bus.subscribe(event => { if (event.type === 'transaction.cancelled' && event.txId === gesture?.txId) { const current = gesture; gesture = null; current.unsubscribe(); current.release(); } });
		}
		return run('run.update', { txId: gesture.txId, args });
	}
	const domain = { documentStore, read, write, layer, writeLayer, motionFor, fullMotionFor, visibleMotion, snapshotTake, project,
		setKeys, setRangePinState, bakeRangePin, removePin, editKeys, setKey, ...poseKeys, replace, clear, run, edit, beginGesture, finishGesture, beginAction,
		bakeCurrentKey, keyPose, moveKey, liveIkStates: () => appContext.shared.ikStatesRef.current,
		bindRender(context) { appContext = context; },
		viewRevision: () => viewRevision, canUndo: id => documentStore.canUndo(id),
		stepHistory: redo => { finishGesture(); return Boolean((redo ? documentStore.redo : documentStore.undo)()); },
		document: () => ({ motion: read().map(row => {
			const take = motionFor(row.id);
			return take ? { ...row, take: { ...row.take, frames: take.frames, fps: take.fps } } : row;
		}) }), sceneSlice: slices => slices.motion ?? references(slices.cast),
		publish: rows => write(rows), commitDraft: write,
		switchLayer(id) { appContext.shared.loadedLayerCharRef.current = id; project(); notify(); },
		snapshotLegacy: () => read(),
		snapshotTarget(id) {
			const state = appContext.shared.readStudioState(), keys = decodeMotionKeys(layer(id).ikKeys), rig = rigFor(id);
			return { character: state.characters.find(row => row.id === id), fullMotion: fullMotionFor(id),
				ikState: { ...createIkState(), keys, tracked: new Set([...keys.values()].flatMap(entry => [...entry.keys()])) },
				frameCount: state.frameCount, committedIkEdits: layer(id).committedIkEdits, renderer: rig ? appContext.shared.snapshotExportRig(rig) : null };
		},
		removeLayer(id) { write(rows => rows.filter(row => row.id !== id)); },
		load(rows) { finishGesture(true); release(); native.dispose(); native = createDocumentStore({ owned: { motion: normalize(rows) } }); release = native.subscribe(notify); pruneTakes(); notify(); },
		dispose() { finishGesture(true); unregister(); unsubscribe(); release(); native.dispose(); listeners.clear(); takes.clear(); },
	};
	const unregister = appContext.registerStoreDomain('motion', domain);
	return domain;
}

export function useMotion(appContext) {
	const [domain] = useState(() => appContext.storeDomain('motion') ?? createMotionDomain(appContext, appContext.shared.characters));
	domain.bindRender(appContext);
	useDocumentDomain(domain.documentStore, 'motion');
	useSyncExternalStore(domain.documentStore.subscribe, domain.viewRevision, domain.viewRevision);
	useEffect(() => {
		domain.switchLayer(appContext.shared.activeChar.id);
		const start = () => domain.beginGesture(); window.addEventListener('pointerdown', start, true);
		return () => { window.removeEventListener('pointerdown', start, true); domain.finishGesture(true); };
	}, [domain, appContext.shared.activeChar.id]);
	// IK posing for the active character runs on the kernel's Pose mode (src/kernel/pose-kernel.js): the handle drags,
	// Apply range, the finger panel's bends, Auto Pose's write, the range pin panel, the timeline's key moves and
	// deletes and a pose keyed over a take. The chains resolved here pose the page's rig at the playhead; ikTick
	// re-renders the timeline markers.
	const [ikMode, setIkMode] = useState(false);
	// a drag's solves wait here for its end (a finger slider's release), as one kernel drag
	const kernelPose = () => appContext.poseKernel ?? null;
	const kernelSolvesRef = useRef([]);

	const [ikChains, setIkChains] = useState(null);

	const [ikFkJoints, setIkFkJoints] = useState(null);

	const [ikFocus, setIkFocus] = useState(null);

	// Foot snap (ground plant): while ON, body (hips) drags keep the feet at
	// the positions captured when the drag started — the knees bend instead
	// of the feet sinking through the floor. Toggleable in the timeline.
	const [footSnap, setFootSnap] = useState(true);

	const [bodyContact, setBodyContact] = useState(true);
	const [autoKey, setAutoKey] = useState(() => {
		try { return localStorage.getItem("cozyclay.pose-auto-key") === "true"; } catch { return false; }
	});
	useEffect(() => {
		try { localStorage.setItem("cozyclay.pose-auto-key", String(autoKey)); } catch { /* viewer preference */ }
	}, [autoKey]);

	// How far (in frames) a correction eases back to the underlying motion
	// outside its keyed range. 6 frames @ 24 fps = 0.25 s — long enough to
	// hide the seam, short enough that a mid-clip fix stays visibly local.
	const IK_CORRECTION_BLEND_FRAMES = 6;

	const [ikTick, setIkTick] = useState(0);

	const committedIkEdits = domain.layer(appContext.shared.activeChar.id).committedIkEdits;
	const setCommittedIkEdits = update => domain.writeLayer(appContext.shared.activeChar.id, { committedIkEdits: typeof update === 'function' ? update(domain.layer(appContext.shared.activeChar.id).committedIkEdits) : update });
	domain.onProject = () => setIkTick(value => value + 1);

	// The Pose-mode tool: "ik" (drag handles) or "pin" (range pins).
	const [ikEditTool, setIkEditTool] = useState("ik");
	const [rangePinSelection, setRangePinSelection] = useState(null);
	const [rangePinPartPick, setRangePinPartPick] = useState(null);
	const [rangePinPreview, setRangePinPreview] = useChangedState(null);
	const pinLayer = domain.layer(appContext.shared.activeChar.id);
	const rangePins = useMemo(() => encodeRangePins(pinLayer.ikPins), [pinLayer.ikPins]);
	const rangePinResiduals = useMemo(() => decodeRangePinResiduals(pinLayer.ikPinResiduals), [pinLayer.ikPinResiduals]);

	// A Fix mode off drag waits in the kernel's preview until Apply range (pose-kernel.js pending / applyPending)
	const cancelPendingIkEdit = () => kernelPose()?.cancelPending() ?? false;
	const applyPendingIkEdit = () => kernelPose()?.applyPending() ?? false;

	// The range pin panel runs on the kernel's Pose mode (src/kernel/pose-kernel.js): the target captured on the
	// kernel's rig, the pin applied or deleted as one kernel transaction, the preview read from the kernel.
	// Outside Pose mode (refused for a capsule figure) the panels are not shown and their calls do nothing.
	// Without the page's scene kernel (none, or not open yet just after a project opens) the edit is refused and told.
	function posing() {
		const kernel = kernelPose();
		if (kernel?.open() && kernel.ready()) return kernel;
		if (!kernel || kernel.open()) appContext.notify(ko("The scene kernel is not running in this page.", "이 페이지에서 장면 커널이 실행되고 있지 않아요.", "此页面中场景内核未运行。"));
		return null;
	}
	function previewRangePinDraft(draft) {
		if (!kernelPose()?.open() || !kernelPose().ready()) return;
		const next = kernelPose().previewRangePin(draft);
		// The Pin panel calls this after every frame commit: a new but equal
		// preview kept a React update pending behind each scrub commit and chained
		// React into "Maximum update depth exceeded" (#1195), so an unchanged one is not set.
		setRangePinPreview((current) => (sameRangePinPreview(current, next) ? current : next));
	}
	function applyRangePinDraft(draft) {
		const out = posing()?.rangePin(draft)?.receipt?.output;
		if (!out?.rangePinSelection) return;
		setRangePinSelection(out.rangePinSelection);
		setRangePinPreview(out.rangePinPreview);
		appContext.shared.setTlPlaying(false);
	}
	function deleteRangePin(pinId) {
		if (!posing()?.removePin(pinId)?.changed?.length) return;
		setRangePinSelection(null); setRangePinPreview(null); setIkTick((value) => value + 1);
	}

	/** Deep copy of an IK state's key map: frame → Map(trackId → {q,p}), with
	 * every quaternion/position cloned so a snapshot never shares references
	 * with the live rig state (a later bake would otherwise rewrite history). */
	function snapshotIkKeys(ikState) {
		return copyPhysicsKeys(ikState?.keys ?? new Map());
	}

	/* One IK-key core for every cast member, shared by the Key button, a pose
	 * drag's bake, the Full-Body lane's delete and run_action. The loaded
	 * layer's keys live on the live IK state, every other character's on its
	 * stored one (created on its first key). */
	function ikStateFor(characterId) {
		if (characterId === appContext.shared.loadedLayerCharRef.current) return appContext.shared.ikStateRef.current;
		let state = appContext.shared.ikStatesRef.current.get(characterId);
		if (!state) appContext.shared.ikStatesRef.current.set(characterId, (state = createIkState()));
		return state;
	}

	function editCharacterIkKeys(characterId, mutate) {
		if (appContext.storeDomain('motion')) return appContext.storeDomain('motion').editKeys(characterId, mutate);
		const state = ikStateFor(characterId);
		const before = snapshotIkKeys(state);
		mutate(state);
		appContext.shared.markSemanticEdit("pose", before, state.keys);
		setIkTick((value) => value + 1);
	}

	/** Write one key from its JSON form (studio-actions.js character.setIkKey):
	 * each named track replaces its key at `frame` and joins the tracked set. */
	function setCharacterIkKey(characterId, frame, tracks) {
		refuseRigOnly(appContext.shared.castMemberOf(characterId), 'ik');
		if (appContext.storeDomain('motion')) return appContext.storeDomain('motion').setKey(characterId, frame, tracks);
		editCharacterIkKeys(characterId, (state) => {
			let entry = state.keys.get(frame);
			if (!entry) state.keys.set(frame, (entry = new Map()));
			// the key's JSON form read as the motion store reads a saved key (motion-intent-codec.js)
			for (const [track, key] of decodeMotionKeys([{ frame, tracks }]).get(frame)) {
				entry.set(track, key);
				ikTouch(state, track);
			}
		});
	}

	function removeCharacterIkKey(characterId, frame) {
		const character = appContext.shared.castMemberOf(characterId);
		const state = ikStateFor(characterId);
		if (!state.keys.has(frame)) {
			const keyed = ikKeyframes(state);
			throw new StudioProtocolError("STALE_TARGET", `${characterName(character)} has no IK key at frame ${frame}${keyed.length ? `; keyed frames: ${keyed.join(", ")}` : ""}.`);
		}
		editCharacterIkKeys(characterId, (target) => ikRemoveKeyframe(target, frame));
	}

	function clearCharacterIkKeys(characterId) {
		appContext.shared.castMemberOf(characterId);
		const count = ikStateFor(characterId).keys.size;
		if (!count) return 0;
		editCharacterIkKeys(characterId, (target) => {
			target.keys.clear();
			target.tracked.clear();
			target.plants.clear();
			target.pins?.clear();
			target.pinResiduals?.clear();
		});
		return count;
	}

	// Loaded motion: decoded arrays plus the world anchor captured at load.
	const motion = domain.visibleMotion(appContext.shared.activeChar.id);
	const rangePinRebuildRef = useRef(null);
	const rangePinSourceStamp = JSON.stringify([pinLayer.take, appContext.shared.activeChar.id]);
	// Object-bound pins follow edited prop transforms and paths, as in the
	// source branch. Rebuilding derived keys must not create an undo entry.
	useEffect(() => {
		if (!motion || !ikChains || rangePinRebuildRef.current === rangePinSourceStamp) return;
		const timer = setTimeout(() => {
			rangePinRebuildRef.current = rangePinSourceStamp;
			const state = ensureRangePinState(appContext.shared.ikStateRef.current);
			for (const pin of [...state.pins.values()].filter(pin => pin.target.space === "object")) {
				if (!appContext.shared.sceneObjects.some(object => object.id === pin.target.objectId)) {
					removeRangePinKeys(state, pin.id);
					state.pinResiduals.set(pin.id, []);
				} else {
					try { domain.bakeRangePin(appContext.shared.activeChar.id, pin, false, true); }
					catch { /* A prop can be unavailable while its transform remounts. */ }
				}
			}
		}, 150);
		return () => clearTimeout(timer);
	}, [rangePinSourceStamp, ikChains]);




	function advanceFrame(steps = 1) {
		advancePlayback(appContext.shared, steps);
	}

	function stepFrame(delta) {
		appContext.shared.setTlFrame((f) => Math.max(0, Math.min(f + delta, appContext.shared.frameCountRef.current - 1)));
	}

	// a preview still open is the kernel's: closing its Pose mode applies it (pose-kernel.js mode)
	function leaveIkMode() {
		setIkMode(false);
		setIkFocus(null);
	}

	/** Drop the ACTIVE character's take and its IK corrections. One Ctrl+Z
	 * entry brings both back; nothing to clear records nothing, so the shortcut
	 * never becomes a dead press.
	 *
	 * The pose flows (studio Apply/Reset, pose tiles, photo pose) call this
	 * first and then write the pose: the snapshot taken here predates both, so
	 * one undo restores the take AND the pose it replaced. */
	function clearMotion() {
		return appContext.storeDomain('motion').clear(appContext.shared.activeChar.id);
	}

	// Everyone EXCEPT the active character, posed at an absolute frame from
	// their own session clips and their STORED IK corrections (#77).
	const poseOtherCastMembers = (frame) => {
		for (const entry of appContext.shared.characters) {
			if (entry.id === appContext.shared.activeChar.id || isProxyFigure(entry)) continue;
			appContext.shared.poseMemberAtFrame(appContext.shared.rigs[entry.id], entry.sessionMotion, appContext.shared.ikStatesRef.current.get(entry.id), frame, IK_CORRECTION_BLEND_FRAMES);
		}
	};
	installPlaybackApplier(appContext, motion, poseOtherCastMembers, ikEvaluate, IK_CORRECTION_BLEND_FRAMES);

	function toggleIkMode() {
		const next = !ikMode;
		// Authoring modes are mutually exclusive: IK mode swaps the main pane to
		// the poser camera, which would silently invalidate any pulled path
		// anyway. Leaving the line mode explicitly says so instead.
		if (next) {
			// Always enter on the safe, detailed IK tool. Range pins are an
			// explicit second tool and must never leave the regular handles
			// locked when the user re-enters IK mode.
			setIkEditTool("ik");
			// With a motion loaded, IK edits ON TOP of it: the motion is the
			// rough base layer, the IK keys the correction layer. Every frame
			// applies the clip first and the keyed corrections after, so the
			// composite is what gets pinned for re-generation. Pause playback
			// so a running playhead cannot fight the drag.
			appContext.shared.setTlPlaying(false);
			// Self-heal the ref after a hot-reload with an older state shape:
			// a missing `tracked` set would throw on the first drag.
			if (!appContext.shared.ikStateRef.current.tracked) appContext.shared.ikStateRef.current = createIkState();
			appContext.shared.ikStateRef.current.chains = ikChains;
			appContext.shared.ikStateRef.current.fkJoints = ikFkJoints;
			appContext.shared.ikStateRef.current.rig = appContext.shared.activeRig;
			// Handles open exactly on the effectors of the CURRENT pose —
			// non-destructive entry. (The evaluate effect applies the keyed
			// pose at this frame right after ikMode flips, so re-seating on
			// frame changes is handled there.)
			if (ikChains) ikSeedTargets(ikChains, appContext.shared.ikStateRef.current);
			setIkMode(true);
			appContext.notify(motion
				? ko("Pose mode — preview the correction, then apply it to the selected motion block", "포즈 모드 — 보정을 미리 본 뒤 선택한 모션 구간에 적용하세요")
				: ko("Pose mode — drag handles in the main view; the shot camera stays frozen in the inset", "포즈 모드 — 메인 뷰에서 핸들을 드래그하세요. 샷 카메라는 인셋에 고정됩니다"));
			return;
		}
		// Exit: the keyed pose stays — the evaluate effect re-applies the
		// current frame's keyed rotations the moment ikMode flips, so nothing
		// the user authored is lost by toggling. Untracked/unkeyed parts keep
		// their current (FK) pose. A correction still in preview is applied, as
		// Apply range would: leaving the mode (the Stage tab, a mode key) is not
		// a Cancel, and dropping it threw away what the user just posed.
		appContext.notify(ko("Pose mode off — keyed poses keep playing", "포즈 모드 꺼짐 — 키로 찍은 포즈는 계속 재생됩니다"));
		leaveIkMode();
	}

	// A handle solve (`kind`, `trackId`, the drag layer's target: a point, a finger's `{ curl }`, a swing's
	// `{ axis, angle, startQuat, startParentQuat }` or a body move's `{ worldDelta, startLocalPos }`) waits for the drag's
	// end, which hands the solves to the kernel's Pose mode as one drag (pose-kernel.js finishDrag; bind/session.rs
	// Solve). Outside Pose mode nothing is solved.
	function ikSolve(kind, trackId, targetWorld, input = null) {
		if (!kernelPose()?.open() || !targetWorld) return;
		const list = (v, n) => [v.x, v.y, v.z, v.w].slice(0, n);
		const solve = { kind, track: trackId, ...(input?.bypass ? { bypass: true } : {}) };
		// every move of a finger slider, in order: a curl moves the finger from the shape it has (fingers.js
		// solveFingerCurl), so the moves are not one bend to the last value
		if (typeof targetWorld.curl === "number") solve.curl = targetWorld.curl;
		else if (targetWorld.axis) Object.assign(solve, { axis: list(targetWorld.axis, 3), angle: targetWorld.angle, startQuat: list(targetWorld.startQuat, 4), startParentQuat: list(targetWorld.startParentQuat, 4) });
		else if (targetWorld.worldDelta) Object.assign(solve, { worldDelta: list(targetWorld.worldDelta, 3), startLocalPos: list(targetWorld.startLocalPos, 3) });
		else solve.target = list(targetWorld, 3);
		kernelSolvesRef.current.push(solve);
	}

	// Drag end: the drag's solves as one kernel drag (a take: a preview until Apply range with Fix mode off).
	function ikDragEnd() {
		if (!kernelSolvesRef.current.length) return;
		const solves = kernelSolvesRef.current;
		kernelSolvesRef.current = [];
		posing()?.finishDrag(solves);
	}

	/** Manual key: the current tracked rotations at the playhead baked into a key through the shared registry. A bake
	 * only writes TRACKED parts: with nothing dragged yet there is no key, nothing is dispatched and Ctrl+Z never goes
	 * dead. */
	function ikAddKeyframe() {
		if (!ikChains) return;
		if (!domain.bakeCurrentKey(appContext.shared.activeChar.id, appContext.shared.tlFrame)) return;
		appContext.notify(ko(`Full-body IK key at frame ${appContext.shared.tlFrame}`, `${appContext.shared.tlFrame}프레임에 전신 IK 키를 추가했어요`, `已在第 ${appContext.shared.tlFrame} 帧添加全身 IK 关键帧`));
	}

	// The Full-Body lane's key delete: the kernel runs character.removeIkKey (pose-kernel.js action).
	function ikDeleteKeyframe(frame) {
		if (!appContext.shared.ikStateRef.current.keys.has(frame)) return;
		if (!kernelPose()?.ready()) return void appContext.notify(ko("The scene kernel is not running in this page.", "이 페이지에서 장면 커널이 실행되고 있지 않아요.", "此页面中场景内核未运行。"));
		kernelPose().action("character.removeIkKey", { characterId: appContext.shared.activeChar.id, frame });
	}
	// A key dragged along the timeline: the kernel checks and moves it (pose-kernel.js moveKey, one gesture per drag).
	function ikMoveKeyframe(from, to) {
		if (kernelPose()?.ready()) return kernelPose().moveKey(from, to);
		appContext.notify(ko("The scene kernel is not running in this page.", "이 페이지에서 장면 커널이 실행되고 있지 않아요.", "此页面中场景内核未运行。"));
		return false;
	}

	/** Auto Pose's answer (`[{ name, quaternion, position }]`, the bones it solved) written and keyed by the kernel's
	 * Pose mode as one drag of every track Auto Pose keys (poser-controller.js write, then ikDragEnd). */
	function ikPoserWrite(bones) {
		return posing()?.poser(bones) ?? null;
	}

	/** With IK mode on over a loaded take, a pose pick is a CORRECTION, not a replacement: the kernel runs ik.applyPose
	 * (the saved pose written on the rig and every IK part baked into a full-body key at the current frame). The take
	 * survives, and the key blends back into the clip outside its window exactly like a dragged key would. Returns
	 * false when there is nothing to key against so the caller can fall through to the plain pose-apply path. */
	function ikApplyPoseAsKey(pose) {
		if (!appContext.shared.activeRig || !motion) return false;
		if (!kernelPose()?.ready()) { appContext.notify(ko("The scene kernel is not running in this page.", "이 페이지에서 장면 커널이 실행되고 있지 않아요.", "此页面中场景内核未运行。")); return true; }
		kernelPose().action("ik.applyPose", { characterId: appContext.shared.activeChar.id, frame: appContext.shared.tlFrame, pose });
		return true;
	}

	
	appContext.updateActionPorts({ clearMotionNative: clearMotion, setCharacterIkKey, removeCharacterIkKey, clearCharacterIkKeys });
	return {
		...domain,
		ikMode, ikChains, setIkChains, ikFkJoints, setIkFkJoints, ikFocus, setIkFocus, footSnap, setFootSnap,
		bodyContact, setBodyContact, autoKey, setAutoKey, IK_CORRECTION_BLEND_FRAMES,
		ikTick, setIkTick, committedIkEdits, setCommittedIkEdits, ikEditTool, setIkEditTool, snapshotIkKeys,
		pendingIkEdit: null, applyPendingIkEdit, cancelPendingIkEdit,
		rangePinApplySpec: (pin) => {
			domain.run('motion.rangePin.apply', { characterId: appContext.shared.activeChar.id, pin });
			return { residuals: decodeRangePinResiduals(domain.layer(appContext.shared.activeChar.id).ikPinResiduals).get(pin.id) };
		},
		rangePins, rangePinResiduals, rangePinSelection, setRangePinSelection, rangePinPartPick, setRangePinPartPick, rangePinPreview, previewRangePinDraft, applyRangePinDraft, deleteRangePin,
		setCharacterIkKey, removeCharacterIkKey, clearCharacterIkKeys, motion,
		advanceFrame, stepFrame,
		leaveIkMode, clearMotion: () => appContext.bus.run('motion.clear', { characterId: appContext.shared.activeChar.id }), clearMotionNative: clearMotion,
		poseOtherCastMembers, toggleIkMode, ikSolve, ikDragEnd, ikAddKeyframe, ikDeleteKeyframe, ikMoveKeyframe, ikApplyPoseAsKey, ikPoserWrite,
	};
}
