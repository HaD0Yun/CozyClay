import { copyMotionKeys } from "./motion/motion-intent-codec.js";
import { useState, useMemo, useEffect, useSyncExternalStore, useContext } from "react";
import { AppContext } from '../app-context.js';
import { createDocumentStore } from "../document-store.js";
import { createSceneUndo } from "./scene-undo.js";
import { arrangement } from "../studio-agent-commands.js";
import { timelineContentExtent, timelineSpan } from '../timeline-extent.js';
import {
	DEFAULT_POSE,
	capturePose,
	captureHipsOffset,
} from "../poses.js";
import { createCharacterEntry, createCharacterLayer, isProxyFigure, NEW_CHARACTER_MODEL, PROXY_FIGURE_MODEL } from "../scenes.js";
import { nextCharacterId, MAX_WAYPOINTS } from "../app-stage.jsx"; import { characterName } from "../character-name.js";
import { ko } from "../locale.js";
import { createIkState } from "../motion/ik.js";
import { placementRedirect } from "../kernel/cast-kernel.js";
import { judgeNextWaypoint } from "../motion/waypoints.js";
import { StudioProtocolError } from "../studio-agent-protocol.js"; import { settleUiRefusal } from "./ui-refusal.js";
import { studioActionRefusal } from "../studio-actions.js";
import { createStableItemId, removeStableItem } from "../stable-items.js";
import { track } from "../analytics.js"; import { withFormLook } from "./cast-form-look.js";

import { characterRowId, characterIdFromHierarchyId as charIdFromHierarchyId } from "../hierarchy-model.js";

const sameCastValue = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Pose-mode placement keys in the cast owner: the motion owner's "placement" track, published per character like a
 * take (render and gizmo read entry.placementKeys), and a move of a keyed character without a take turned into a
 * placement key at the playhead (the kernel's placementRedirect). onChange: the cast owner republishes its projection.
 */
function createCastPlacements(onChange) {
	const placements = new Map();
	return {
		/** The entry with its placementKeys, when it has some. */
		withKeys: entry => { const placed = placements.get(entry.id); return placed?.length ? { ...entry, placementKeys: placed } : entry; },
		publish(characterId, rows) {
			if (JSON.stringify(placements.get(characterId) ?? []) === JSON.stringify(rows ?? [])) return;
			if (rows?.length) placements.set(characterId, rows); else placements.delete(characterId);
			onChange();
		},
		/** The patch left after a keyed character's x / z / rot became a placement key at frame (in the open action: one Undo). */
		redirect(appContext, characterId, frame, patch, hasTake) {
			const motion = appContext.storeDomain('motion');
			if (!motion) return patch;
			const moved = placementRedirect(placements.get(characterId), frame, patch, hasTake);
			if (!moved) return patch;
			appContext.recordAction('motion', () => motion.setPlacementKey(characterId, frame, moved.key), null, true);
			return moved.patch;
		},
	};
}

// The cast document holds the characters only. A saved pose library from an
// older build is dropped on load without an error.
function createCastDomain(appContext, initial) {
	const normalize = value => ({ characters: (Array.isArray(value) ? value : value.characters).map(createCharacterEntry) });
	let native = createDocumentStore({ owned: { cast: normalize(initial) } });
	const listeners = new Set(), motions = new Map(), placements = createCastPlacements(() => { publish(); notify(); });
	const notify = () => { for (const listener of listeners) listener(); };
	let release = native.subscribe(notify);
	const documentStore = { ...Object.fromEntries(Object.keys(native).map(key => [key, (...args) => native[key](...args)])),
		subscribe(listener) { listeners.add(listener); return () => listeners.delete(listener); } };
	const state = () => documentStore.read('cast'), read = () => state().characters;
	let projection = read();
	function publish() {
		projection = read().map(entry => motions.has(entry.id) ? { ...placements.withKeys(entry), sessionMotion: motions.get(entry.id) } : placements.withKeys(entry));
		appContext.publishCharacters(projection);
		if (appContext.live.state) appContext.patchLive({ characters: projection });
		domain.syncLayer?.();
	}
	const unsubscribe = documentStore.subscribe(publish);
	function writeState(update) {
		const before = state();
		const after = documentStore.write('cast', before => {
			const next = normalize(withFormLook(appContext.storeDomain?.('scenes')?.metadata?.().form, before.characters, typeof update === 'function' ? update(before) : update));
			return sameCastValue(before, next) ? before : next;
		});
		if (after !== before) {
			const motion = appContext.storeDomain('motion');
			const removed = before.characters.filter(entry => !after.characters.some(next => next.id === entry.id));
			if (motion && removed.length) appContext.recordAction('motion', () => { for (const entry of removed) motion.removeLayer(entry.id); }, null, true);
			domain.syncTimeline?.();
		}
		return after;
	}
	function write(update) {
		return writeState(before => ({ ...before, characters: typeof update === 'function' ? update(before.characters) : update }));
	}
	function update(characterId, patch) {
		const entry = read().find(entry => entry.id === characterId);
		if (!entry) throw new StudioProtocolError('STALE_TARGET', `Character ${characterId} is not in this scene.`);
		const raw = appContext.ports.read();
		// A character keyed in Pose mode (placement keys, no take) moves at the playhead: the move keys its placement there.
		patch = placements.redirect(appContext, characterId, raw.view.frame, patch, motions.has(characterId)); if (Object.keys(patch).length) write(rows => rows.map(row => row.id === characterId ? { ...row, ...patch } : row));
	}
	function publishMotion(characterId, motion) {
		if (motion) motions.set(characterId, motion); else motions.delete(characterId);
		publish(); notify();
	}
	function run(id, args = {}, options = undefined) {
		const receipt = appContext.bus.run(id, args, options);
		if (!receipt.ok) throw new StudioProtocolError(receipt.code, receipt.message);
		return receipt;
	}
	let gesture = null;
	function finishGesture(cancel = false) {
		if (!gesture) return;
		const active = gesture; gesture = null; active.unsubscribe?.(); active.release();
		return active.txId ? run(cancel ? 'run.cancel' : 'run.commit', { txId: active.txId }) : undefined;
	}
	function beginGesture() {
		if (gesture) return;
		const commit = () => finishGesture(), cancel = () => finishGesture(true);
		const keydown = event => { if (event.key === 'Escape') cancel(); };
		const events = { pointerup: commit, pointercancel: cancel, focusout: commit, blur: commit, keydown };
		for (const [name, handler] of Object.entries(events)) globalThis.window?.addEventListener?.(name, handler);
		gesture = { release() { for (const [name, handler] of Object.entries(events)) globalThis.window?.removeEventListener?.(name, handler); } };
	}
	function edit(id, args) {
		if (!gesture) return run(id, args);
		if (gesture.id && gesture.id !== id) { finishGesture(); beginGesture(); }
		if (!gesture.txId) {
			gesture.id = id; gesture.txId = run('run.begin', { id, args }).txId;
			gesture.unsubscribe = appContext.bus.subscribe(event => {
				if (event.type !== 'transaction.cancelled' || event.txId !== gesture?.txId) return;
				const active = gesture; gesture = null; active.unsubscribe(); active.release();
			});
		}
		return run('run.update', { txId: gesture.txId, args });
	}
	const domain = { documentStore, state, read, write, update, writeState, run, edit, beginGesture, finishGesture,
		activeId: read()[0]?.id ?? null, projection: () => projection, publishMotion, publishPlacement: placements.publish, normalizeCharacters: rows => rows.map(createCharacterEntry),
		bindRender(context) { appContext = context; },
		beginAction: () => documentStore.beginAction('cast'), canUndo: id => documentStore.canUndo(id),
		stepHistory: redo => { finishGesture(); return Boolean((redo ? documentStore.redo : documentStore.undo)()); },
		document: () => ({ characters: read() }), publish: value => write(value.characters), commitDraft: write,
		arrange(args) {
			const current = appContext.ports.read();
			const plan = arrangement({ name: 'arrange_characters', args }, { ...current, characters: read(), frame: current.view.frame }, { bounds: appContext.ports.bounds });
			write(plan.draft); return plan;
		},
		load(value) {
			finishGesture(true);
			release(); native.dispose(); motions.clear();
			const next = normalize(value);
			native = createDocumentStore({ owned: { cast: next } }); release = native.subscribe(notify);
			domain.activeId = read()[0]?.id ?? null; domain.loadView?.(); notify();
		},
		dispose() { finishGesture(true); unregister(); unsubscribe(); release(); native.dispose(); listeners.clear(); },
	};
	const unregister = appContext.registerStoreDomain('cast', domain);
	return domain;
}

export function useCastTransaction() {
	const app = useContext(AppContext), owner = app.storeDomain('cast');
	return { run: owner.edit, begin: owner.beginGesture, commit: () => owner.finishGesture(), cancel: () => owner.finishGesture(true), characterId: owner.activeId };
}

export function useCast(appContext) {
	const [domain] = useState(() => appContext.storeDomain('cast') ?? createCastDomain(appContext, appContext.shared.startupStage.characters));
	domain.bindRender(appContext);
	const characters = useSyncExternalStore(domain.documentStore.subscribe, domain.projection, domain.projection);
	const editCharacters = value => domain.write(value);
	useEffect(() => {
		const start = () => domain.beginGesture();
		window.addEventListener('pointerdown', start, true);
		return () => { window.removeEventListener('pointerdown', start, true); domain.finishGesture(true); };
	}, [domain]);

	const [posing, setPosing] = useState(null);

	const [posingClosing, setPosingClosing] = useState(false);

	const [studioPick, setStudioPick] = useState(null);

	const [rigs, setRigs] = useState({});

	const [rigMountEpoch, setRigMountEpoch] = useState(0);

	const [poseRevision, setPoseTick] = useState(0);

	// Empty-stage tools need a stable neutral editing layer, never a cast identity.
	const [emptyLayer] = useState(() => ({ ...createCharacterEntry(), id: null }));

	function updateCharacterAt(index, next) {
		const entry = domain.read()[index];
		if (entry) return domain.edit('character.update', { characterId: entry.id, patch: typeof next === 'function' ? next(entry) : next });
	}

	function moveCharacter(charId, next) {
		const entry = domain.read().find(row => row.id === charId);
		return domain.edit('character.update', { characterId: charId, patch: typeof next === 'function' ? next(entry) : next });
	}

	function removeCharacter(charId) {
		domain.run('character.remove', { characterId: charId });
		// The full-take cache remains native until the motion owner migrates.
		if (!appContext.storeDomain('motion')) appContext.shared.motionFullRef.current.delete(charId);
		setRigs((current) => {
			if (!(charId in current)) return current;
			const next = { ...current };
			delete next[charId];
			return next;
		});
	}

	const reportRig = (charId) => {
		if (!appContext.shared.rigReportersRef.current.has(charId)) {
			appContext.shared.rigReportersRef.current.set(charId, (rig) => {
				setRigs((current) => (current[charId] === rig ? current : { ...current, [charId]: rig }));
				window.__cozyclayMcpRigReady = [...new Set([...(window.__cozyclayMcpRigReady ?? []), charId])];
				window.dispatchEvent(new CustomEvent("cozyclay:mcp-rig-ready", { detail: charId }));
				const waiter = appContext.shared.rigWaitersRef.current.get(charId);
				if (waiter) {
					appContext.shared.rigWaitersRef.current.delete(charId);
					waiter(rig);
				}
			});
		}
		return appContext.shared.rigReportersRef.current.get(charId);
	};

	// `automatic`: the Studio adds it by itself (the new project's starter figure), not the user (#1472).
	const spawnCharacter = (model, x, z, { automatic = false } = {}) => {
		const id = nextCharacterId(domain.read());
		domain.run('character.add', { character: { id, model, x, z, pose: DEFAULT_POSE } }, automatic ? { automatic: true } : undefined);
		if (model === PROXY_FIGURE_MODEL && !automatic) track("cast:proxy_added", { surface: "assets" });
		appContext.shared.setSelectedHierarchyId(characterRowId(id));
		appContext.notify(ko("Character added to the scene", "인물을 씬에 추가했어요"));
	};

	const charKeyToHierarchyId = key => characterRowId(characters.some(entry => entry.id === key) ? key : key.startsWith("char:") ? key.slice(5) : key);

	// Every character owns an animation layer (root path, prompt blocks,
	// generated clip, IK keys). The studio's motion machinery edits ONE layer
	// at a time — the ACTIVE character's — and selection decides who that is.
	// State, not a ref: a ref written inside an effect never re-renders, so
	// with an idle app the active character silently stayed behind the row
	// the user just clicked.
	const [activeCharacterId, renderActiveCharacterId] = useState(domain.activeId);
	function setActiveCharacterId(value) {
		domain.activeId = typeof value === 'function' ? value(domain.activeId) : value;
		renderActiveCharacterId(domain.activeId);
	}

	const rowIdForCharIndex = index => characterRowId(characters[index]?.id);

	const activeChar = characters.find((entry) => entry.id === activeCharacterId) ?? characters[0] ?? emptyLayer;

	// Root paths and prompt blocks are the active character's animation layer.
	// With the Inspector driven by selection, showing those tools means putting
	// that character in the hierarchy selection.
	const selectActiveCharacterInHierarchy = () => {
		const id = activeCharacterId ?? characters[0]?.id;
		if (id) appContext.shared.setSelectedHierarchyId(characterRowId(id));
	};

	const activeCharIndex = Math.max(0, characters.findIndex((entry) => entry.id === activeChar.id));

	const activeRig = rigs[activeChar.id] ?? null;

	const waitForRig = (charId, timeoutMs = 10000) => {
		const current = rigs[charId];
		if (current) return Promise.resolve(current);
		return new Promise((resolve, reject) => {
			const timer = setTimeout(() => {
				appContext.shared.rigWaitersRef.current.delete(charId);
				reject(new Error(ko("The active character's rig is not loaded", "활성 인물의 리그가 로드되지 않았어요")));
			}, timeoutMs);
			appContext.shared.rigWaitersRef.current.set(charId, (rig) => {
				clearTimeout(timer);
				resolve(rig);
			});
		});
	};

	// Read-only previews of the other cast members' layers for the timeline,
	// memoized: a fresh array every render would re-render every lane on
	// every playhead tick.
	const ghostLayers = useMemo(() => characters.flatMap((entry, index) => entry.id === activeChar.id || entry.hidden ? [] : [{
		owner: `S${index + 1}`,
		waypointFrames: (entry.layer?.waypoints ?? []).map((waypoint) => waypoint.frame),
	}]), [characters, activeChar.id]);

	/* Cast authoring uses the registered store. The native compatibility
	 * snapshot remains for motion/IK until its owner migrates; it must not
	 * restore the owned cast over newer character edits. */
	const snapshotCast = (includeShots = false) => appContext.storeDomain('cast')?.snapshotMotion() ?? ({
		characters: appContext.live.characters.map((entry) => ({
			...entry,
			layer: entry.id === activeChar.id
				? { waypoints: appContext.shared.bufferRef.current.waypoints }
				: entry.layer,
		})),
		bufferMotion: appContext.shared.bufferRef.current.motion,
		bufferCharId: appContext.shared.loadedLayerCharRef.current,
		// The ACTIVE character's authored IK layer. Only the keys (deep-copied so
		// undo can never hand back live quaternions) and the committed-edit list
		// travel: targets/plants/tracked are transient solver state the next
		// seed/drag rebuilds anyway.
		ikKeys: appContext.shared.snapshotIkKeys(appContext.shared.ikStateRef.current),
		committedIkEdits: appContext.shared.committedIkEdits,
		// Shot-op entries carry the shot list too; character-op entries leave it
		// out so undoing a character move never rolls back unrecorded shot edits.
		...(includeShots ? { shots: appContext.shared.shots } : {}),
	});

	/** The Inspector's character Transform rows. The viewport gizmo already
	 * records on drag start; these numeric rows are the same edit through
	 * another door, so they record once per scrub / typed commit. */
	function changeInspectorCharacter(gesture, patch) {
		return updateCharacterAt(activeCharIndex, patch);
	}

	const [hasCharSheet, setHasCharSheet] = useState(appContext.shared.startupStage.hasCharSheet);

	

	// Root waypoints {frame, x, z, heading: null}, kept sorted by frame —
	// the fixed bridge contract rejects out-of-order or duplicate frames.
	const [waypointMode, setWaypointMode] = useState(false);

	const waypoints = activeChar.layer.waypoints;
	const setWaypoints = value => setLayerField('waypoints', value);

	const [activeWaypointId, setActiveWaypointId] = useState(null);

	const [pendingWaypointFrame, setPendingWaypointFrame] = useState(null);

	function setLayerField(key, value) {
		const entry = domain.read().find(entry => entry.id === domain.activeId) ?? domain.read()[0];
		if (!entry) return;
		const next = typeof value === 'function' ? value(entry.layer[key]) : value;
		if (sameCastValue(entry.layer[key], next)) return;
		return domain.run('cast.setLayer', { characterId: entry.id, layer: { [key]: next } });
	}

	

	// The pose tiles: the default standing pose a character spawns in and
	// "Reset pose" returns to. There is no saved-pose library.
	const selectablePoses = useMemo(() => [DEFAULT_POSE], []);

	// The pose studio follows the character it was opened for: `posing` is a
	// charId, so every cast member gets the same studio, not just the first two.
	const posingIndex = characters.findIndex((entry) => entry.id === posing);

	const posingChar = posingIndex >= 0 ? characters[posingIndex] : null;

	const posedRig = () => rigs[posing] ?? null;

	// A walking pace turns clicked distance into clip time, so pins land at
	// frames the character can actually reach without ice-skating.
	const WALK_SPEED_MPS = 1.4;

	const ROOT_ROOM_LIMIT = 11;

	const clampRootPosition = (value) => Math.max(-ROOT_ROOM_LIMIT, Math.min(ROOT_ROOM_LIMIT, value));

	// Frame 0 of a root path is the ACTIVE character's spot — each layer's
	// path starts from its own cast member.
	const rootStart = () => ({ frame: 0, x: activeChar.x, z: activeChar.z });

	function validateWaypointAt(ordered, index, candidate, start = rootStart(), capsule = false) { // capsule: a box person may step slower than a walk (waypoints.js slowLegs)
		const previous = index > 0 ? ordered[index - 1] : start;
		const beforePrevious = index > 1 ? ordered[index - 2] : null;
		const inbound = judgeNextWaypoint(previous, candidate, appContext.shared.tlFps, beforePrevious, { slowLegs: capsule });
		if (!inbound.ok) return inbound;
		const next = ordered[index + 1];
		if (!next) return inbound;
		const outbound = judgeNextWaypoint(candidate, next, appContext.shared.tlFps, previous, { slowLegs: capsule });
		if (!outbound.ok) return outbound;
		return { ok: true, warnings: [...inbound.warnings, ...outbound.warnings] };
	}

	function queueRootWaypointFrame(frame) {
		const target = Math.max(1, Math.min(Math.round(frame), appContext.shared.tlFrameCount - 1));
		const existing = waypoints.find((waypoint) => waypoint.frame === target);
		if (existing) {
			setActiveWaypointId(existing.id);
			setPendingWaypointFrame(null);
			appContext.shared.setTlFrame(target);
			setWaypointMode(true);
			selectActiveCharacterInHierarchy();
			appContext.notify(ko(`Root waypoint at frame ${target} selected — drag its pin in the Top-View to move it`, `${target}프레임의 루트 웨이포인트를 선택했어요 — 탑 뷰에서 핀을 끌어 옮기세요`, `已选中第 ${target} 帧的根路径点 — 在顶视图中拖动其图钉即可移动`));
			return;
		}
		setPendingWaypointFrame(target);
		setActiveWaypointId(null);
		appContext.shared.setTlFrame(target);
		setWaypointMode(true);
		selectActiveCharacterInHierarchy();
		appContext.notify(ko(`Frame ${target} reserved — click the Shot-view floor to drop the root waypoint there`, `${target}프레임을 예약했어요 — 샷 뷰 바닥을 클릭하면 그 자리에 루트 웨이포인트를 놓아요`, `已预留第 ${target} 帧 — 点击镜头视图的地面即可在此放置根路径点`));
	}

	/* One root-path core for every cast member, shared by the Shot-view floor
	 * click, the plan-board drag, the timeline marker and run_action. It takes
	 * the character explicitly: the loaded layer's path lives in the editing
	 * buffer, every other character's on its cast entry. Refusals throw a
	 * StudioProtocolError naming the fix; the UI door shows it as a toast. */
	function castMemberOf(characterId) {
		const character = appContext.live.characters.find((entry) => entry.id === characterId);
		if (!character) throw new StudioProtocolError("STALE_TARGET", `Character ${characterId} is not in this scene.`);
		return character;
	}

	function readCharacterWaypoints(characterId) {
		if (appContext.storeDomain('cast')) return appContext.storeDomain('cast').read().find(entry => entry.id === characterId)?.layer.waypoints ?? [];
		if (characterId === appContext.shared.loadedLayerCharRef.current) return appContext.shared.bufferRef.current.waypoints;
		return appContext.live.characters.find((entry) => entry.id === characterId)?.layer?.waypoints ?? [];
	}

	function writeCharacterWaypoints(characterId, next) {
		if (appContext.storeDomain('cast')) return appContext.storeDomain('cast').write(rows => rows.map(entry => entry.id === characterId ? { ...entry, layer: { ...entry.layer, waypoints: next } } : entry));
		if (characterId === appContext.shared.loadedLayerCharRef.current) {
			appContext.shared.bufferRef.current = { ...appContext.shared.bufferRef.current, waypoints: next };
			setWaypoints(next);
			return;
		}
		appContext.shared.publishStudioCharacters(appContext.live.characters.map((entry) => entry.id === characterId
			? { ...entry, layer: { ...(entry.layer ?? createCharacterLayer()), waypoints: next } }
			: entry), true);
	}

	/** Pin the character's root at `point` ({x, z}) on `frame`, or — frame null —
	 * at walking-distance pacing from the previous pin. Returns the placed
	 * waypoint, its index on the path and the judge's warnings. */
	function addCharacterWaypoint(characterId, point, frame = null, posture = null, height = null, facing = null) {
		const character = castMemberOf(characterId);
		const ordered = [...readCharacterWaypoints(characterId)].sort((a, b) => a.frame - b.frame);
		if (ordered.length + 1 > MAX_WAYPOINTS) {
			throw studioActionRefusal("TARGET_NOT_READY", `The root path is capped at ${MAX_WAYPOINTS} waypoints; remove one first.`,
				ko(`The root path is capped at ${MAX_WAYPOINTS} waypoints`, `루트 경로는 웨이포인트 ${MAX_WAYPOINTS}개까지 사용할 수 있어요`, `根路径最多只能有 ${MAX_WAYPOINTS} 个路径点`));
		}
		const x = clampRootPosition(point.x);
		const z = clampRootPosition(point.z);
		const start = { frame: 0, x: character.x, z: character.z };
		const last = ordered[ordered.length - 1] ?? start;
		const lastFrame = appContext.shared.frameCountRef.current - 1;
		if (frame !== null && (frame < 1 || frame > lastFrame)) throw new StudioProtocolError("INVALID_RANGE", `Frame ${frame} is outside the root path's frames 1-${lastFrame}.`);
		const at = frame ?? last.frame + Math.max(8, Math.round((Math.hypot(x - last.x, z - last.z) / WALK_SPEED_MPS) * appContext.shared.tlFps));
		if (at > lastFrame) {
			throw studioActionRefusal("INVALID_RANGE", "The path already fills the clip — extend the duration or clear a waypoint.",
				ko("The path already fills the clip — extend the duration or clear a waypoint", "경로가 이미 클립 길이를 채웠어요. 시간을 늘리거나 웨이포인트를 지워 주세요"));
		}
		if (ordered.some((waypoint) => waypoint.frame === at)) {
			throw studioActionRefusal("INVALID_ARGUMENT", `Frame ${at} already has a root waypoint — pick an empty frame or move that one.`,
				ko(`Frame ${at} already has a root waypoint — pick an empty frame on the timeline`, `${at}프레임에 이미 루트 웨이포인트가 있어요 — 타임라인에서 빈 프레임을 고르세요`, `第 ${at} 帧已有根路径点 — 请在时间轴上选择空白帧`));
		}
		// The generator cannot refuse an impossible pin, so placement is the
		// last moment to: block out-of-band legs with the fix named.
		const insertAt = ordered.findIndex((waypoint) => waypoint.frame > at);
		const index = insertAt === -1 ? ordered.length : insertAt;
		// a box person's posture from this pin on (scenes.js POSTURES), resting on what carries it (box-person-probe.js
		// pinRest); its facts ride the receipt's boxFacts
		const held = ["stand", "sit", "lie"].includes(posture) ? posture : undefined, box = character.model === "proxy-figure" ? globalThis.__cozyclayBoxPerson : null, waypoint = { id: createStableItemId("waypoint"), frame: at, x, z, heading: Number.isFinite(facing) ? facing : null, ...(held ? { posture: held } : {}), ...(box ? { y: box.pinRest({ character, before: ordered.slice(0, index), start, x, z, posture: held, height, facing }) } : {}) };
		const next = [...ordered.slice(0, index), waypoint, ...ordered.slice(index)];
		const verdict = validateWaypointAt(next, index, waypoint, start, isProxyFigure(character));
		if (!verdict.ok) throw studioActionRefusal("INVALID_ARGUMENT", `Not placed — ${verdict.error}`, ko(`Not placed — ${verdict.error}`, `놓지 않았어요 — ${verdict.error}`, `未放置 — ${verdict.error}`));
		writeCharacterWaypoints(characterId, next);
		return { waypoint, index, warnings: verdict.warnings };
	}

	function moveCharacterWaypoint(characterId, frame, point) {
		const character = castMemberOf(characterId);
		const ordered = [...readCharacterWaypoints(characterId)].sort((a, b) => a.frame - b.frame);
		const index = ordered.findIndex((waypoint) => waypoint.frame === frame);
		if (index === -1) throw new StudioProtocolError("STALE_TARGET", `${characterName(character)} has no root waypoint at frame ${frame}.`);
		const moved = { ...ordered[index], x: clampRootPosition(point.x), z: clampRootPosition(point.z) };
		if (moved.x === ordered[index].x && moved.z === ordered[index].z) return { waypoint: ordered[index], index, warnings: [] };
		const next = ordered.map((waypoint, i) => (i === index ? moved : waypoint));
		const verdict = validateWaypointAt(next, index, moved, { frame: 0, x: character.x, z: character.z }, isProxyFigure(character));
		if (!verdict.ok) {
			throw studioActionRefusal("INVALID_ARGUMENT", `This position doesn't fit the root path: ${verdict.error}`,
				ko(`This position doesn't fit the root path: ${verdict.error}`, `이 위치는 루트 경로에 맞지 않아요: ${verdict.error}`, `此位置不适合根路径：${verdict.error}`));
		}
		writeCharacterWaypoints(characterId, next);
		return { waypoint: moved, index, warnings: verdict.warnings };
	}

	function removeCharacterWaypoint(characterId, frame) {
		const character = castMemberOf(characterId);
		const current = readCharacterWaypoints(characterId);
		const waypoint = current.find((entry) => entry.frame === frame);
		if (!waypoint) throw new StudioProtocolError("STALE_TARGET", `${characterName(character)} has no root waypoint at frame ${frame}.`);
		writeCharacterWaypoints(characterId, removeStableItem(current, waypoint.id, "waypoints"));
		return waypoint;
	}

	function clearCharacterWaypoints(characterId) {
		castMemberOf(characterId);
		const current = readCharacterWaypoints(characterId);
		if (!current.length) return 0;
		writeCharacterWaypoints(characterId, []);
		return current.length;
	}

	/** Click-to-place authoring: each empty-floor press in the Shot view drops
	    the next waypoint where it was clicked; the frame gap comes from walking
	    distance; the bird's-eye plan board only selects and drags existing waypoints. */
	function addFloorWaypoint(point) {
		const ordered = [...waypoints].sort((a, b) => a.frame - b.frame);
		const last = ordered[ordered.length - 1] ?? rootStart();
		const pendingFrame = pendingWaypointFrame == null ? null : Math.max(1, Math.min(Math.round(pendingWaypointFrame), appContext.shared.tlFrameCount - 1));
		// A scrubbed playhead is an explicit statement of time: a click lands on
		// that exact frame. An untouched playhead (it snaps to the last pin
		// after every placement) falls back to walking-distance pacing.
		const playhead = Math.round(appContext.shared.tlFrame);
		const pinned = pendingFrame != null || playhead > last.frame;
		const frame = pendingFrame ?? (pinned ? Math.min(playhead, appContext.shared.tlFrameCount - 1) : null);
		const before = readCharacterWaypoints(activeChar.id);
		const placedAction = appContext.shared.runStudioAction("character.addWaypoint", { characterId: activeChar.id, position: { x: point.x, z: point.z }, ...(frame == null ? {} : { frame }) });
		if (!placedAction) {
			if (pendingFrame != null && ordered.some((waypoint) => waypoint.frame === pendingFrame)) setPendingWaypointFrame(null);
			return;
		}
		const path = readCharacterWaypoints(activeChar.id);
		const index = path.findIndex((waypoint) => !before.includes(waypoint));
		const waypoint = path[index];
		appContext.shared.setTlFrame(waypoint.frame);
		setActiveWaypointId(waypoint.id);
		setPendingWaypointFrame(null);
		const { warnings } = validateWaypointAt(path, index, waypoint);
		const seconds = (waypoint.frame / appContext.shared.tlFps).toFixed(1);
		const placed = pendingFrame != null ? ko(`Waypoint ${index + 1} at frame ${waypoint.frame} (reserved frame)`, `웨이포인트 ${index + 1} · ${waypoint.frame}프레임 (예약한 프레임)`, `路径点 ${index + 1} · 第 ${waypoint.frame} 帧（预留帧）`)
			: pinned ? ko(`Waypoint ${index + 1} at frame ${waypoint.frame} (playhead)`, `웨이포인트 ${index + 1} · ${waypoint.frame}프레임 (재생 헤드)`, `路径点 ${index + 1} · 第 ${waypoint.frame} 帧（播放头）`) : ko(`Waypoint ${index + 1} at frame ${waypoint.frame} (~${seconds}s at a walk)`, `웨이포인트 ${index + 1} · ${waypoint.frame}프레임 (걸어서 약 ${seconds}초)`, `路径点 ${index + 1} · 第 ${waypoint.frame} 帧（步行约 ${seconds} 秒）`);
		appContext.notify(warnings.length ? `${placed} · ⚠ ${warnings[0]}` : placed);
	}

	function moveWaypoint(id, x, z) {
		const waypoint = waypoints.find((entry) => entry.id === id);
		if (!waypoint) throw new Error(`Unknown waypoints ID: ${id}`);
		domain.edit('character.moveWaypoint', { characterId: activeChar.id, frame: waypoint.frame, position: { x, z } });
		setActiveWaypointId(id);
		setPendingWaypointFrame((current) => (current === waypoint.frame ? null : current));
		const path = readCharacterWaypoints(activeChar.id);
		const index = path.findIndex((entry) => entry.id === id);
		const { warnings } = index === -1 ? { warnings: [] } : validateWaypointAt(path, index, path[index]);
		if (warnings.length) appContext.notify(ko(`Root waypoint moved · ⚠ ${warnings[0]}`, `루트 웨이포인트를 옮겼어요 · ⚠ ${warnings[0]}`, `根路径点已移动 · ⚠ ${warnings[0]}`));
	}

	function removeWaypoint(id) {
		const waypoint = waypoints.find((entry) => entry.id === id);
		if (!waypoint) throw new Error(`Unknown waypoints ID: ${id}`);
		if (!appContext.shared.runStudioAction("character.removeWaypoint", { characterId: activeChar.id, frame: waypoint.frame })) return;
		setActiveWaypointId((current) => (current === id ? null : current));
		setPendingWaypointFrame((current) => (current === waypoint.frame ? null : current));
	}

	function toggleWaypointMode() {
		const next = !waypointMode;
		// Both modes want the viewport pointer; the last one switched on wins,
		// the other stands down rather than fighting for pointerdown.
		setWaypointMode(next);
		if (!next) {
			setPendingWaypointFrame(null);
			appContext.notify(ko("Root path constraints off", "루트 경로 제약 꺼짐"));
			return;
		}

		appContext.notify(ko("Root path on — click the set floor in the Shot view to drop waypoints; Character 1 is the frame 0 start", "루트 경로 켜짐 — 샷 뷰의 세트 바닥을 클릭해 웨이포인트를 놓으세요. 인물 1이 0프레임 시작점입니다", "根路径已开启 — 在镜头视图中点击布景地面放置路径点；角色 1 是第 0 帧的起点"));
	}

	function openStudio(charId) {
		setPosing(charId);
		setPosingClosing(false);
		const entry = characters.find((item) => item.id === charId);
		setStudioPick((entry?.pose ?? DEFAULT_POSE)?.id ?? null);
	}

	function closeStudio() {
		// let the panel play its exit animation before it leaves the tree
		setPosingClosing(true);
		window.setTimeout(() => {
			setPosing(null);
			setPosingClosing(false);
		}, 190);
	}

	/** A handle drag is an authored pose. When it ends, the rig as it now
	 * stands becomes the posed character's own pose — so the scene autosaves
	 * it and undo can step it back — instead of living only on the rig until
	 * a reload re-applies the stored pose over it. */
	function commitPosedPose() {
		const rig = posedRig();
		if (!rig || !posingChar) return;
		domain.run('character.setPose', { characterId: posingChar.id, clearMotion: false, pose: {
			id: `edited:${posingChar.id}`,
			label: ko("Edited pose", "편집한 포즈"),
			prompt: "in the exact body pose shown in the blocking frame",
			bones: capturePose(rig),
			rootY: captureHipsOffset(rig),
		} });
	}

	// Runs from the cross-tab scene subscription: a refusal ends here, logged, never in window.onerror (#1040).
	function applyExternalCharacters(characters) {
		try { appContext.storeDomain('cast').run('cast.replace', { characters }); } catch (error) { if (error?.name !== "StudioProtocolError") throw error; console.warn('[cozyclay] the cast from another tab was not applied', error.code, error.message); }
	}
	function publishStudioCharacters(next) {
		if (typeof next === 'function') next = next(appContext.live.characters);
		const owner = appContext.storeDomain('cast');
		if (appContext.shared.studioActionGroupRef.current) appContext.ports.recordAction('cast', () => owner.write(next), null, true);
		else owner.run('cast.replace', { characters: owner.normalizeCharacters(next) });
		for (const entry of next) if (Object.hasOwn(entry, 'sessionMotion')) owner.publishMotion(entry.id, entry.sessionMotion);
	}
	/** The active character's layer lives in the editing buffer, and the read
	 * model folds that buffer back over the cast. A published or restored root
	 * path has to reach it in the same tick, or the next read would revert it. */
	function syncStudioLayerBuffer(rows) {
		if (appContext.storeDomain('cast')) return appContext.storeDomain('cast').syncLayer();
		const layer = rows.find(entry => entry.id === appContext.shared.loadedLayerCharRef.current)?.layer;
		const changed = key => Array.isArray(layer?.[key]) && JSON.stringify(layer[key]) !== JSON.stringify(appContext.shared.bufferRef.current[key]);
		if (!changed("waypoints")) return;
		appContext.shared.bufferRef.current = { ...appContext.shared.bufferRef.current, waypoints: layer.waypoints };
		setWaypoints(layer.waypoints);
	}
	const { undoScene, redoScene } = createSceneUndo(appContext);
	function snapshotStudioDomain(domain, targetId) {
		if (domain === 'motion' && appContext.storeDomain('motion')) return appContext.storeDomain('motion').snapshotTarget(targetId);
		const state = appContext.shared.readStudioState();
		if (domain === "shot") return { shots: state.shots, camera: state.camera, manual: state.manual };
		if (domain === "stage") return { stage: state.stage };
		if (domain === "cast") return { characters: state.characters };
		const target = state.targets.get(targetId);
		return { character: state.characters.find(c => c.id === targetId), fullMotion: appContext.shared.motionFullRef.current.get(targetId),
			ikState: { ...createIkState(), keys: copyMotionKeys(target?.ikState?.keys ?? new Map()), tracked: new Set(target?.ikState?.tracked ?? []) },
			frameCount: state.frameCount, committedIkEdits: targetId === appContext.shared.loadedLayerCharRef.current ? appContext.shared.committedIkEdits : [],
			renderer: target?.rig ? appContext.shared.snapshotExportRig(target.rig) : null };
	}
	function removeLegacyRootWaypoint() {
		// The first character is the sole frame-zero root start. Drop any legacy seeded
		// waypoint so Top-View never renders two start markers.
		setWaypoints((current) => current.filter((waypoint) => waypoint.frame !== 0));
		setActiveWaypointId(null);
		setPendingWaypointFrame((current) => (current === 0 ? null : current));
	}
	function snapshotNativeMotion() {
		if (appContext.storeDomain('motion')) return appContext.storeDomain('motion').snapshotLegacy();
		return { bufferMotion: appContext.shared.bufferRef.current.motion, bufferCharId: appContext.shared.loadedLayerCharRef.current,
			ikKeys: appContext.shared.snapshotIkKeys(appContext.shared.ikStateRef.current), committedIkEdits: appContext.shared.committedIkEdits };
	}
	function switchNativeMotionLayer(previous, entry) {
		return appContext.storeDomain('motion').switchLayer(entry.id);
	}
	function switchActiveCharacterLayer() {
		// An empty stage loads no layer (id null).
		const entry = domain.projection().find(entry => entry.id === domain.activeId) ?? domain.projection()[0] ?? { id: null };
		const previous = appContext.shared.loadedLayerCharRef.current;
		if (previous === entry.id) return;
		switchNativeMotionLayer(previous, entry);
		appContext.shared.loadedLayerCharRef.current = entry.id;
		domain.syncLayer();
		setWaypointMode(false); setActiveWaypointId(null); setPendingWaypointFrame(null);
	}
	function createLegacyCastHandlers(finitePatch, characterForRef) {
		function replaceCharacters(next) { return domain.run('cast.replace', { characters: next }); }
		function addLiveCharacter(args) {
			if (typeof args.subject !== "string") throw new Error("Invalid subject");
			const live = appContext.live.state;
			const patch = finitePatch(args, ["x", "z", "rot"]);
			const id = nextCharacterId(live.characters);
			const entry = createCharacterEntry({ id, model: args.model ?? NEW_CHARACTER_MODEL, subject: args.subject, pose: DEFAULT_POSE, ...patch }, live.characters.length);
			replaceCharacters([...live.characters, entry]);
			if (isProxyFigure(entry)) track("cast:proxy_added", { surface: "mcp" });
			return { id };
		}
		function updateLiveCharacter(args) {
			const live = appContext.live.state;
			const character = characterForRef(live.characters, args.ref);
			if (!character) throw new Error("Character not found");
			const patch = finitePatch(args, ["x", "y", "z", "rot"]);
			if (args.subject !== undefined) {
				if (typeof args.subject !== "string") throw new Error("Invalid subject");
				patch.subject = args.subject;
			}
			if (args.hidden !== undefined) {
				if (typeof args.hidden !== "boolean") throw new Error("Invalid hidden");
				patch.hidden = args.hidden;
			}
			if (!Object.keys(patch).some((key) => patch[key] !== character[key])) return { id: character.id };
			replaceCharacters(live.characters.map((entry) => entry.id === character.id ? { ...entry, ...patch } : entry));
			return { id: character.id };
		}
		function removeLiveCharacter(args) {
			const live = appContext.live.state;
			const character = characterForRef(live.characters, args.ref);
			if (!character) throw new Error("Character not found");
			domain.run('character.remove', { characterId: character.id });
			return { id: character.id };
		}
		return { add_character: addLiveCharacter, update_character: updateLiveCharacter, remove_character: removeLiveCharacter };
	}
	// The Outliner's eye (a UI door): a refusal is logged here, never in window.onerror (#1185).
	function toggleCharacterHidden(charId) { return settleUiRefusal('the visibility toggle was not applied', () => domain.run('character.update', { characterId: charId, patch: { hidden: castMemberOf(charId).hidden !== true } })); }
	domain.snapshotMotion = snapshotNativeMotion;
	domain.syncLayer = () => {
		// An empty stage has no layer to edit: the buffer holds no route.
		const entry = domain.read().find(entry => entry.id === appContext.shared.loadedLayerCharRef.current) ?? domain.read()[0];
		appContext.shared.bufferRef.current = { ...appContext.shared.bufferRef.current, ...(entry?.layer ?? { waypoints: [] }) };
		if (!entry) return setActiveWaypointId(null);
		
		setActiveWaypointId(id => entry.layer.waypoints.some(waypoint => waypoint.id === id) ? id : null);
	};
	domain.loadView = () => { appContext.shared.loadedLayerCharRef.current = domain.activeId; setActiveCharacterId(domain.activeId); };
	domain.poses = () => appContext.ports.poses();
	// follow(shots) -> shots: the shot ranges to write with the length, in the same entry
	domain.setTimeline = (frameCount, follow = null) => {
		const shots = appContext.storeDomain('shot');
		if (shots && (follow || frameCount !== shots.state().frameCount)) appContext.recordAction('shot', () => shots.writeState(before => ({ ...before, frameCount, ...(follow && { shots: follow(before.shots) }) })), null, true);
	};
	domain.syncTimeline = (follow = null) => {
		const shots = appContext.storeDomain('shot');
		if (!shots) return;
		const current = domain.projection(), active = current.find(entry => entry.id === domain.activeId) ?? current[0];
		const extent = timelineContentExtent(current, active?.id ?? null, appContext.shared.bufferRef.current.motion, null);
		// grow only: a take shorter than the timeline (or a 43-frame fill) never cuts the frames the user set
		domain.setTimeline(Math.max(24, shots.state().frameCount, timelineSpan(extent, follow ? follow(shots.read()) : shots.read(), shots.state().frameCount)), follow);
	};
	domain.extendTimeline = domain.syncTimeline;
	domain.applyPose = (characterId, pose, clearMotion) => {
		if (clearMotion) appContext.ports.recordAction('motion', () => {
			const motion = appContext.storeDomain('motion');
			if (motion) motion.clear(characterId); else appContext.shared.motionDomain.clearMotionNative();
		}, characterId, true);
		domain.update(characterId, { pose });
	};
	appContext.updateActionPorts({ addCharacterWaypoint, moveCharacterWaypoint, removeCharacterWaypoint, clearCharacterWaypoints, setWaypointMode });
	return {
		...domain,
		applyExternalCharacters, publishStudioCharacters, syncStudioLayerBuffer, undoScene, redoScene, snapshotStudioDomain, removeLegacyRootWaypoint, switchActiveCharacterLayer, createLegacyCastHandlers, toggleCharacterHidden,
		characters, editCharacters, posing, setPosing, posingClosing,
		studioPick, setStudioPick, commitPosedPose, rigs, rigMountEpoch, setRigMountEpoch, setPoseTick,
		updateCharacterAt, moveCharacter, removeCharacter, reportRig,
		spawnCharacter, charKeyToHierarchyId, charIdFromHierarchyId, activeCharacterId, setActiveCharacterId,
		rowIdForCharIndex, activeChar, selectActiveCharacterInHierarchy, activeCharIndex, activeRig, waitForRig,
		ghostLayers, snapshotCast, changeInspectorCharacter, hasCharSheet,
		setHasCharSheet, waypointMode,
		setWaypointMode, waypoints, setWaypoints, activeWaypointId, setActiveWaypointId, pendingWaypointFrame,
		setPendingWaypointFrame, selectablePoses,
		posingIndex, posingChar, posedRig, rootStart, queueRootWaypointFrame, castMemberOf,
		addCharacterWaypoint, moveCharacterWaypoint, removeCharacterWaypoint, clearCharacterWaypoints,
		addFloorWaypoint, moveWaypoint, removeWaypoint, toggleWaypointMode, openStudio, closeStudio,
	};
}
