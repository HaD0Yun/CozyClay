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
import { Vector3 } from "three";
import { bodyScale } from "../lowvis/studio/figure.js";
import { chooseIkEntryPose } from "../ik-camera.js";
import { forwardFrom, aimAt } from "../controls.jsx";
import { proxyRefusal } from "../character-kind.js";
import { ko } from "../locale.js";

const noKeys = [];
const emptyRig = createIkState();
const autoKeySetting = "cozyclay.pose-auto-key";
const UP = new Vector3(0, 1, 0);

function openStageRect() {
	const rectOf = s => document.querySelector(s)?.getBoundingClientRect();
	const canvas = rectOf(".vp-main");
	if (!canvas || canvas.width < 2 || canvas.height < 2) return null;
	const shown = r => Boolean(r && r.width > 0 && r.height > 0), edge = (r, k, f) => shown(r) ? r[k] : f;
	const topbar = rectOf(".topbar"), leftCol = rectOf(".studio-left-column"), rightCol = rectOf(".studio-right-column"), dock = rectOf(".studio-dock-slot");
	const top = Math.max(canvas.top, edge(topbar, "bottom", canvas.top));
	const sheet = r => shown(r) && r.width > canvas.width * 0.5 && r.top > top;
	const left = Math.max(canvas.left, !sheet(leftCol) ? edge(leftCol, "right", canvas.left) : canvas.left);
	const right = Math.min(canvas.right, !sheet(rightCol) ? edge(rightCol, "left", canvas.right) : canvas.right);
	const bottom = Math.min(canvas.bottom, edge(dock, "top", canvas.bottom), sheet(leftCol) ? leftCol.top : Infinity, sheet(rightCol) ? rightCol.top : Infinity);
	return right - left >= 50 && bottom - top >= 50 ? { left, top, right, bottom, width: right - left, height: bottom - top, canvas } : null;
}

function poseFrameDistance(camera, halfHeight, halfWidth, open) {
	const tanHalf = Math.tan(camera.fov * Math.PI / 360);
	const canvasW = open?.canvas.width ?? window.innerWidth, canvasH = open?.canvas.height ?? window.innerHeight;
	const aspect = canvasW > 0 && canvasH > 0 ? canvasW / canvasH : (camera.aspect || 1);
	return Math.max((halfHeight / tanHalf) * (canvasH / (0.72 * (open?.height ?? canvasH))), (halfWidth / (tanHalf * aspect)) * (canvasW / (0.72 * (open?.width ?? canvasW))));
}

function figureWellInView(camera, at, baseY, size, open) {
	if (!open) return false;
	camera.updateMatrixWorld(true);
	const tanHalf = Math.tan(camera.fov * Math.PI / 360), { width: canvasW, height: canvasH } = open.canvas, aspect = canvasW / canvasH;
	const cx = (open.left + open.right) / 2, cy = (open.top + open.bottom) / 2;
	const project = world => {
		const local = world.clone().applyMatrix4(camera.matrixWorldInverse);
		if (local.z >= -0.3 * size) return null;
		return { x: cx + (local.x / (-local.z * tanHalf * aspect)) * (canvasW / 2), y: cy - (local.y / (-local.z * tanHalf)) * (canvasH / 2) };
	};
	const right = new Vector3(1, 0, 0).applyQuaternion(camera.quaternion).multiplyScalar(0.45 * size);
	const mid = new Vector3(at.x, baseY + 0.95 * size, at.z);
	const pts = [new Vector3(at.x, baseY, at.z), new Vector3(at.x, baseY + 1.85 * size, at.z), mid.clone().add(right), mid.clone().sub(right)].map(project);
	const padX = open.width * 0.08, padRight = Math.max(padX, 52), padY = open.height * 0.06;
	if (pts.some(p => !p || p.x < open.left + padX || p.x > open.right - padRight || p.y < open.top + padY || p.y > open.bottom - padY)) return false;
	const heightPx = pts[0].y - pts[1].y;
	return heightPx >= open.height * 0.22 && heightPx <= open.height * 0.85;
}

function aimPoseCamera(camera, lookRef, target) {
	const { yaw, pitch } = aimAt(camera.position, target);
	Object.assign(lookRef.current, { yaw, pitch });
	camera.rotation.order = "YXZ";
	camera.rotation.set(pitch, yaw, 0);
	camera.updateMatrixWorld(true);
}

function usePoseCamera(view) {
	const { activeChar, ikMode, poserCamRef, poserLook, editorCamRef, shotCamRef, lookThroughShot, setTlPlaying } = view;
	const memory = useRef(new Map());
	const enterPose = useEffectEvent(() => {
		setTlPlaying(false);
		const camera = poserCamRef.current;
		if (!camera) return;
		const rememberedPose = memory.current.get(activeChar.id);
		const pose = chooseIkEntryPose({ rememberedPose,
			editorPose: editorCamRef.current, shotPose: shotCamRef.current, lookThroughShot });
		if (pose) {
			camera.position.copy(pose.position);
			camera.quaternion.copy(pose.quaternion);
			camera.rotation.order = "YXZ";
			// Frame the whole figure in the open pose viewport whenever it sits off-edge, clipped, too small or behind the camera.
			const size = bodyScale(activeChar), baseY = activeChar.y ?? 0;
			const at = placementOf(activeChar, activeChar.ikEdits?.keys, playbackFrame());
			const center = new Vector3(at.x, baseY + 0.95 * size, at.z);
			const open = openStageRect();
			if (!figureWellInView(camera, at, baseY, size, open)) {
				const reach = poseFrameDistance(camera, 0.95 * size, 0.55 * size, open);
				const dir = new Vector3(0.26, 0.15, 1).normalize().applyAxisAngle(UP, ((at.rot ?? 0) * Math.PI) / 180);
				camera.position.copy(center).addScaledVector(dir, reach);
				aimPoseCamera(camera, poserLook, center);
			} else Object.assign(poserLook.current, { yaw: camera.rotation.y, pitch: camera.rotation.x });
		}
		const cache = memory.current;
		return () => { cache.set(activeChar.id, { position: camera.position.clone(), quaternion: camera.quaternion.clone(), ...poserLook.current }); };
	});
	useLayoutEffect(() => ikMode ? enterPose() : undefined, [ikMode, activeChar.id]);
}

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
		rowIdForCharIndex, activeCharIndex, castDomain } = view;
	const activeId = activeChar.id;
	const [cache] = useState(() => new WeakMap());
	const states = useMemo(() => {
		const result = new Map();
		for (const entry of characters) {
			const rig = rigs[entry.id];
			if (!rig || entry.hidden) continue;
			const state = poseState(rig, entry.ikEdits?.keys ?? noKeys, cache);
			if (state) result.set(entry.id, state);
		}
		return result;
	}, [characters, rigs, cache]);
	const state = states.get(activeId) ?? emptyRig;
	const { chains: ikChains, fkJoints: ikFkJoints } = state;
	const [ikFocus, setIkFocus] = useState(null);
	const [footSnap, setFootSnap] = useState(true), [bodyContact, setBodyContact] = useState(true);
	const [autoKey, setAutoKey] = useState(() => localStorage.getItem(autoKeySetting) !== "false");
	const [ikTick, setTick] = useState(0), [poseObjectOpacity, setPoseObjectOpacity] = useState(readPoseFadeOpacity);
	const { handFingers, fingerEditing, setFingerEdit, exposureProbeRef: fingerExposureRef } = useFingerEdit(ikFocus, ikFkJoints);
	const stroke = useRef(null), pending = useRef(null), bodyDrag = useRef(false);
	const layer = id => ({ ikKeys: castDomain.read().find(entry => entry.id === id)?.ikEdits?.keys ?? noKeys });
	const frames = activeChar.ikEdits?.keys ?? noKeys;
	const ikFrames = useMemo(() => frames.map(row => row.frame), [frames]);
	const write = (id, keys) => castDomain.update(id, entry => ({
		ikEdits: { ...entry.ikEdits, keys: keys.slice().sort((a, b) => a.frame - b.frame) },
	}));
	function setKey({ characterId, frame, tracks }) {
		const keys = layer(characterId).ikKeys;
		const prev = keys.find(row => row.frame === frame);
		pending.current = null;
		write(characterId, [...keys.filter(row => row !== prev), { frame, tracks: { ...prev?.tracks, ...tracks } }]);
	}
	function removeKey({ characterId, frame }) {
		write(characterId, layer(characterId).ikKeys.filter(row => row.frame !== frame));
	}
	function moveKey({ characterId, from, to }) {
		const keys = layer(characterId).ikKeys;
		if (from === to || to < 0 || to >= tlFrameCount || !keys.some(row => row.frame === from) || keys.some(row => row.frame === to)) return false;
		write(characterId, keys.map(row => row.frame === from ? { ...row, frame: to } : row));
		return true;
	}
	const pose = createPoseKeys({ appContext: editor.app, rigFor: id => states.get(id)?.rig, visibleMotion: () => null,
		editKeys: (id, mutate) => {
			const draft = { keys: decodeMotionKeys(layer(id).ikKeys) };
			mutate(draft);
			write(id, encodeMotionKeys(draft.keys));
		}, run: editor.perform });
	function poseAt(frame, seed = true) {
		for (const [id, current] of states) {
			pose.poseRig(id, current.rig, current, current, null, frame);
			current.rig.updateMatrixWorld(true);
			if (seed && ikMode && id === activeId) ikSeedTargets(current.chains, current);
		}
	}
	const project = () => poseAt(playbackFrame());
	usePoseCamera(view);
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
			open: () => ({ rigs, activeId, cast: characters, notify: editor.notify }) });
		setTick(value => value + 1);
	}
	function applyPendingIkEdit() {
		const record = pending.current;
		if (!record?.ids.size || !ikChains) return false;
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
		const row = hierarchyIdForIkFocus(focus, rowIdForCharIndex(activeCharIndex));
		if (row) setSelectedHierarchyId(row);
	}
	function keyCurrent() {
		if (ikChains) pose.keyAll(activeId, tlFrame, placementOf(activeChar, frames, tlFrame));
		else editor.notify(proxyRefusal(activeChar, "pose") ?? ko("The character rig is not loaded.", "인물 리그를 불러오는 중입니다.", "角色的骨骼尚未加载。"));
	}
	function framePoseCamera(target, reach) {
		const camera = view.poserCamRef.current;
		if (!camera) return;
		const open = openStageRect(), size = bodyScale(activeChar), baseY = activeChar.y ?? 0;
		const at = placementOf(activeChar, activeChar.ikEdits?.keys, playbackFrame());
		const aim = activeChar.id ? new Vector3(at.x, baseY + 0.95 * size, at.z) : new Vector3(target.x, target.y, target.z);
		const distance = activeChar.id ? poseFrameDistance(camera, 0.95 * size, 0.55 * size, open) : poseFrameDistance(camera, reach * 0.55, reach * 0.55, open);
		const back = forwardFrom(view.poserLook.current.yaw, view.poserLook.current.pitch).multiplyScalar(-distance);
		camera.position.set(aim.x + back.x, Math.max(aim.y + back.y, 0.3), aim.z + back.z);
		aimPoseCamera(camera, view.poserLook, aim);
		setTick(value => value + 1);
		window.dispatchEvent(new Event("cozyclay:editor-framed"));
	}
	const [ikEditTool, setIkEditTool] = useState("ik");
	return {
		poseAt, framePoseCamera, ikState: state, ikStatesRef: { current: states }, ikStateRef: { current: state }, ikChains, ikFkJoints, ikFrames, ikTick,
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
		actions: { "ik.setKey": setKey, "ik.removeKey": removeKey, "ik.moveKey": moveKey,
			"character.clearIkKeys": ({ characterId }) => write(characterId, []) },
	};
}
