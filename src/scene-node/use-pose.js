import { useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createIkState, ikBakeKeyframe, ikSeedTargets, resolveIkRig } from "../motion/ik.js";
import { ikDragRecord } from "../motion/ik-drag.js";
import { solveHandle } from "../domains/ik-gesture.js";
import { createPoseKeys } from "../domains/motion/pose-keys.js";
import { decodeMotionKeys, encodeMotionKeys } from "../domains/motion/motion-intent-codec.js";
import { placementOf } from "../motion/placement-keys.js";
import { useFingerEdit } from "../finger-handles.jsx";
import { readPoseFadeOpacity, writePoseFadeOpacity } from "../pose-fade.js";
import { hierarchyIdForIkFocus } from "../stage-labels-ko.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { proxyRefusal } from "../character-kind.js";
import { sameJson } from "../same-json.js";
import { partRows, poseFrames } from "../motion/fix-key-edits.js";
import { bodyRecord, createFigureKeys } from "./figure-keys.js";
import { mergedStretch } from "./merged-motion.js";
import { ko } from "../locale.js";
import { usePoseView } from "./pose-view.js";
import { useBodyMotion, withStretch } from "./body-motion.js";
import { seekStage } from "./source-error.js";

const noKeys = [];
const emptyRig = createIkState();
const autoKeySetting = "cozyclay.pose-auto-key";

function poseState(rig, rows, cache) {
	if (!cache.has(rig)) cache.set(rig, resolveIkRig(rig));
	const resolved = cache.get(rig);
	if (!resolved) return null;
	const keys = decodeMotionKeys(rows);
	return { ...createIkState(), ...resolved, rig, keys, tracked: new Set(rows.flatMap(row => Object.keys(row.tracks))) };
}

// The project owns JSON keys only. A new history snapshot rebuilds the evaluation
// state against the mounted skeleton without duplicating or serializing bones.
export function usePose(editor, view) {
	const { activeChar, characters, rigs, ikMode, tlFrame, tlFrameCount, setSelectedHierarchyId,
		rowIdForCharIndex, activeCharIndex, castDomain, activeFigure, source, sceneObjects } = view;
	const posed = useMemo(() => activeFigure ? bodyRecord(sceneObjects, activeFigure) : null, [activeFigure, sceneObjects]);
	const subject = useMemo(() => activeFigure ? { id: activeFigure.id, figure: activeFigure, ikEdits: { keys: posed.rows } } : activeChar, [activeFigure, posed, activeChar]);
	const activeId = subject.id;
	const [cache] = useState(() => new WeakMap()), [figureStates] = useState(() => new WeakMap());
	const states = useMemo(() => {
		const result = new Map();
		for (const entry of characters) {
			const rig = rigs[entry.id];
			if (!rig || entry.hidden) continue;
			const state = poseState(rig, entry.ikEdits?.keys ?? noKeys, cache);
			if (state) result.set(entry.id, { ...state, take: entry.take });
		}
		for (const figure of source?.figures.list ?? []) {
			const { rows, merged } = bodyRecord(sceneObjects, figure), before = figureStates.get(figure);
			const own = before?.rows === rows && before.merged === merged ? before.state : source.figures.state(figure.id, rows, merged);
			figureStates.set(figure, { rows, merged, state: own });
			result.set(figure.id, own);
		}
		return result;
	}, [characters, rigs, cache, figureStates, source, sceneObjects]);
	const state = states.get(activeId) ?? emptyRig;
	const { chains: ikChains, fkJoints: ikFkJoints } = state;
	const [ikFocus, setIkFocus] = useState(null);
	const [footSnap, setFootSnap] = useState(true), [bodyContact, setBodyContact] = useState(true);
	const [autoKey, setAutoKey] = useState(() => localStorage.getItem(autoKeySetting) !== "false");
	const [ikTick, setTick] = useState(0), [poseObjectOpacity, setPoseObjectOpacity] = useState(readPoseFadeOpacity);
	const { handFingers, fingerEditing, setFingerEdit, exposureProbeRef: fingerExposureRef } = useFingerEdit(ikFocus, ikFkJoints);
	const stroke = useRef(null), pending = useRef(null), bodyDrag = useRef(false);
	const figureKeysOf = createFigureKeys({ editor, source, frameCount: tlFrameCount }), figureOf = figureKeysOf.find;
	const layer = id => figureOf(id) ? { ikKeys: figureKeysOf.record(id).rows }
		: ({ ikKeys: castDomain.read().find(entry => entry.id === id)?.ikEdits?.keys ?? noKeys });
	const frames = subject.ikEdits?.keys ?? noKeys;
	const ikFrames = useMemo(() => poseFrames(frames), [frames]);
	function write(id, rows) {
		const keys = rows.slice().sort((a, b) => a.frame - b.frame);
		return castDomain.update(id, entry => ({ ikEdits: { ...entry.ikEdits, keys } }));
	}
	function setKey({ characterId, frame, tracks }) {
		pending.current = null;
		if (figureOf(characterId)) return figureKeysOf.key(characterId, frame, tracks);
		const keys = layer(characterId).ikKeys;
		const prev = keys.find(row => row.frame === frame);
		write(characterId, [...keys.filter(row => row !== prev), { frame, tracks: { ...prev?.tracks, ...tracks } }]);
	}
	function removeKey({ characterId, frame }) {
		if (figureOf(characterId)) return figureKeysOf.remove(characterId, null, frame);
		write(characterId, layer(characterId).ikKeys.filter(row => row.frame !== frame));
	}
	function moveKey({ characterId, from, to }) {
		if (figureOf(characterId)) return figureKeysOf.move(characterId, null, from, to);
		const keys = layer(characterId).ikKeys;
		if (from === to || to < 0 || to >= tlFrameCount || !keys.some(row => row.frame === from) || keys.some(row => row.frame === to)) return false;
		write(characterId, keys.map(row => row.frame === from ? { ...row, frame: to } : row));
		return true;
	}
	const cast = createPoseKeys({ appContext: editor.app, rigFor: id => states.get(id)?.rig, visibleMotion: id => states.get(id)?.take ?? null,
		editKeys: (id, mutate) => {
			const draft = { keys: decodeMotionKeys(layer(id).ikKeys) };
			mutate(draft);
			write(id, encodeMotionKeys(draft.keys));
		}, run: editor.perform });
	const pose = { ...cast,
		poseRigAt(id, frame) {
			if (!figureOf(id)) return cast.poseRigAt(id, frame);
			seekStage(source, frame);
			return figureOf(id).figure;
		},
		keyAll(id, frame, placement) {
			if (!figureOf(id)) return cast.keyAll(id, frame, placement);
			const tracks = source.figures.tracks(id, frame);
			return tracks && editor.perform("ik.setKey", { characterId: id, frame, tracks });
		} };
	function poseAt(frame, seed = true) {
		if (source) {
			seekStage(source, frame);
			source.showFigures();
		}
		for (const [id, current] of states) {
			if (figureOf(id)) {
				if (seed && ikMode && id === activeId) ikSeedTargets(current.chains, current);
				continue;
			}
			pose.poseRig(id, current.rig, current, current, current.take, frame);
			current.rig.updateMatrixWorld(true);
			if (seed && ikMode && id === activeId) ikSeedTargets(current.chains, current);
		}
	}
	const project = () => poseAt(playbackFrame());
	const frameBody = usePoseView(view, subject);
	useLayoutEffect(() => ikMode && activeFigure ? source.figures.solo(activeFigure.id, source.instances.contents()) : undefined, [ikMode, activeFigure, source]);
	useEffect(() => { writePoseFadeOpacity(poseObjectOpacity); }, [poseObjectOpacity]);
	useEffect(() => { localStorage.setItem(autoKeySetting, String(autoKey)); }, [autoKey]);
	const [focusedId, setFocusedId] = useState(null);
	const targetId = ikMode ? activeId : null;
	if (focusedId !== targetId) {
		setFocusedId(targetId);
		setIkFocus(null);
	}
	const refresh = useEffectEvent(project);
	useLayoutEffect(() => {
		pending.current = null;
		stroke.current = null;
		bodyDrag.current = false;
		refresh();
	}, [states, tlFrame, ikMode, activeId]);

	function ikSolve(kind, trackId, targetWorld, input) {
		if (!ikMode || !ikChains || (input?.rig && input.rig !== state.rig)) return;
		const record = stroke.current = ikDragRecord(stroke.current ?? pending.current, tlFrame);
		solveHandle({ state, record, kind, trackId, targetWorld, input, footSnap, bodyContact, bodyDrag,
			open: () => ({ rigs: activeFigure ? {} : rigs, activeId, cast: characters, notify: editor.notify }) });
		setTick(value => value + 1);
	}
	function applyPendingIkEdit() {
		const record = pending.current;
		if (!record?.ids.size || !ikChains) return false;
		if (activeFigure) {
			const tracks = source.figures.tracks(activeId, record.frame, record.ids);
			if (!tracks) return false;
			setKey({ characterId: activeId, frame: record.frame, tracks });
			return true;
		}
		const scratch = createIkState();
		ikBakeKeyframe(ikChains, scratch, record.frame, ikFkJoints, record.ids);
		const [row] = encodeMotionKeys(scratch.keys);
		if (!row) return false;
		setKey({ characterId: activeId, ...row });
		return true;
	}
	function ikDragEnd() {
		bodyDrag.current = false;
		if (!stroke.current) return;
		pending.current = stroke.current;
		stroke.current = null;
		if (autoKey) applyPendingIkEdit();
		setTick(value => value + 1);
	}
	function cancelPendingIkEdit() {
		if (!pending.current && !stroke.current) return false;
		pending.current = stroke.current = null;
		project();
		setTick(value => value + 1);
		return true;
	}
	function focusIkHandle(focus) {
		setIkFocus(focus);
		if (activeFigure) return;
		const row = hierarchyIdForIkFocus(focus, rowIdForCharIndex(activeCharIndex));
		if (row) setSelectedHierarchyId(row);
	}
	function keyCurrent() {
		if (ikChains) pose.keyAll(activeId, tlFrame, activeFigure ? null : placementOf(activeChar, frames, tlFrame));
		else editor.notify(proxyRefusal(activeChar, "pose") ?? ko("The character rig is not loaded.", "인물 리그를 불러오는 중입니다.", "角色的骨骼尚未加载。"));
	}
	const [ikEditTool, setIkEditTool] = useState("ik");
	const poseParts = useMemo(() => partRows(frames), [frames]), mergedMotion = mergedStretch(posed?.merged);
	const bodyMotion = withStretch(useBodyMotion(source, view.tlPlaying).get(activeId) ?? noKeys, mergedMotion);
	return {
		bodyMotion, mergedMotion,
		poseParts: activeFigure && { rows: poseParts, remove: (part, frame) => figureKeysOf.remove(activeId, part, frame), rest: (part, frame) => figureKeysOf.rest(activeId, part, frame),
			move: (part, from, to, copy) => figureKeysOf.move(activeId, part, from, to, copy), merge: part => figureKeysOf.merge(activeId, part) },
		poseSize: activeFigure ? activeFigure.size : 1, poseSubject: subject, poseRig: activeFigure ? activeFigure.figure : view.activeRig,
		poseAt, frameBody, ikState: state, ikStatesRef: { current: states }, ikStateRef: { current: state }, ikChains, ikFkJoints, ikFrames, ikTick,
		poseDomain: { ...pose, project, layer, documentStore: editor.store,
			read: () => castDomain.read().map(entry => ({ id: entry.id, ikKeys: entry.ikEdits?.keys ?? noKeys })), run: editor.perform, edit: editor.perform }, ikFocus, setIkFocus, focusIkHandle,
		footSnap, setFootSnap, bodyContact, setBodyContact, autoKey, setAutoKey, poseObjectOpacity, setPoseObjectOpacity,
		ikEditTool, setIkEditTool, handFingers, fingerEditing, setFingerEdit, fingerExposureRef, ikSolve, ikDragEnd,
		ikAddKeyframe: keyCurrent, ikDeleteKeyframe: frame => removeKey({ characterId: activeId, frame }),
		ikMoveKeyframe(from, to) {
			editor.beginPointer(); // the whole drag is one undo step
			return moveKey({ characterId: activeId, from, to });
		},
		applyPendingIkEdit, cancelPendingIkEdit,
		actions: {
			"ik.setKey": ({ characterId, frame, tracks }) => {
				const prev = layer(characterId).ikKeys.find(row => row.frame === frame);
				if (prev && sameJson(prev.tracks, { ...prev.tracks, ...tracks })) return { refusedEn: `Frame ${frame} already has those pose tracks.` };
				setKey({ characterId, frame, tracks });
			},
			"ik.removeKey": ({ characterId, frame }) => {
				if (!layer(characterId).ikKeys.some(row => row.frame === frame)) return { refusedEn: `No pose key at frame ${frame}.` };
				removeKey({ characterId, frame });
			},
			"ik.moveKey": ({ characterId, from, to }) => {
				const keys = layer(characterId).ikKeys;
				if (from === to) return { refusedEn: "Source and target frames are the same." };
				if (!keys.some(row => row.frame === from)) return { refusedEn: `No pose key at frame ${from}.` };
				if (!figureOf(characterId) && keys.some(row => row.frame === to)) return { refusedEn: `A pose key already exists at frame ${to}.` };
				return moveKey({ characterId, from, to });
			},
			"character.clearIkKeys": ({ characterId }) => {
				if (figureOf(characterId)) return figureKeysOf.clear(characterId);
				if (!layer(characterId).ikKeys.length) return { refusedEn: "Character has no pose keys to clear." };
				write(characterId, []);
			},
		},
	};
}
