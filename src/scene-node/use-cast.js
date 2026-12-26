import { useMemo, useRef, useState } from "react";
import { createCharacterEntry, isProxyFigure, NEW_CHARACTER_MODEL } from "../scenes.js";
import { defaultCharacterTint, defaultCharacterColour, nextCharacterId } from "../stage-startup-defaults.js";
import { characterRowId, characterIdFromHierarchyId } from "../hierarchy-model.js";
import { bodyScale } from "../lowvis/studio/figure.js";
import { characterGizmoObject, characterGizmoView } from "../stage-gizmo.js";
import { attachFrameMatrix } from "../stage-attach-frames.js";
import { registerCastRigs } from "../character-rig.js";
import { placementRows, placementOf, placementTrackKey, PLACEMENT_TRACK } from "../motion/placement-keys.js";
import { DEFAULT_POSE } from "../poses.js";
import { placementAt } from "../root-path.js";
import { shotAtFrame } from "../cuts.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { proxyRefusal } from "../character-kind.js";
import { sameJson } from "../same-json.js";
import { savedTake, savedTracks } from "../domains/motion/saved-take.js";
import { land } from "./landing.js";

const selectablePoses = [DEFAULT_POSE];

function castOwner(editor) {
	const read = () => editor.scene().stage.characters;
	const update = (id, fn) => {
		const rows = read(), prev = rows.find(entry => entry.id === id);
		if (!prev) return;
		const patch = typeof fn === "function" ? fn(prev) : fn;
		if (!patch || Object.keys(patch).every(key => Object.is(prev[key], patch[key]))) return;
		editor.stage(() => ({ characters: rows.map(entry => entry === prev ? { ...entry, ...patch } : entry) }));
	};
	function transform({ characterId, patch }) {
		update(characterId, entry => {
			const next = createCharacterEntry({ ...entry, ...patch });
			const fields = Object.fromEntries(Object.keys(patch).filter(key => key !== "id" && key in next).map(key => [key, next[key]]));
			const keys = entry.ikEdits?.keys;
			if (!placementRows(keys).length || !["x", "z", "rot"].some(key => key in fields)) return fields;
			const frame = playbackFrame(), location = placementOf(entry, keys, frame);
			for (const key of ["x", "z", "rot"]) {
				if (key in fields) location[key] = fields[key];
				delete fields[key];
			}
			const old = keys.find(row => row.frame === frame);
			const keyed = { frame, tracks: { ...old?.tracks, [PLACEMENT_TRACK]: placementTrackKey(location) } };
			const rows = [...keys.filter(row => row !== old), keyed].sort((a, b) => a.frame - b.frame);
			return { ...fields, ikEdits: { ...entry.ikEdits, keys: rows } };
		});
	}
	return { read, update, transform, run: editor.perform, edit(id, args) { editor.beginPointer(); return editor.perform(id, args); },
		beginGesture: editor.beginPointer, finishGesture: editor.finishPointer, undoScene: editor.undoScene, redoScene: editor.redoScene };
}

export function characterRows(characters, { tlFrame, shots, partColoursEnabled, partColoursMode, setMounted }) {
	return characters.flatMap((entry, index) => {
		if (entry.hidden) return [];
		const at = placementAt(entry, tlFrame, { shotAt: frame => shotAtFrame(shots, frame) });
		return [{
			position: [at.x, entry.y ?? 0, at.z], rot: at.rot, posture: at.posture,
			id: entry.id, pickId: entry.id, model: entry.model, entry, parent: entry.parent,
			tint: entry.tint ?? defaultCharacterTint(entry, index), colour: entry.tint ?? defaultCharacterColour(entry, index),
			partColoursEnabled, partColoursMode, scale: bodyScale(entry),
			// without a pose the figure leaves its bones to the motion (stage-characters.jsx)
			pose: entry.take ? null : entry.pose ?? DEFAULT_POSE,
			...(isProxyFigure(entry) ? {} : { onRig: rig => setMounted(prev => prev[entry.id] === rig ? prev : { ...prev, [entry.id]: rig }) }),
		}];
	});
}

export function useSceneCast(editor, view) {
	const { characters: entries, activeChar, tlFrame, shots, selectedHierarchyId, setSelectedHierarchyId,
		sceneObjects, partColoursEnabled, partColoursMode, setWorkflowMode, exitPreview } = view;
	const [owner] = useState(() => castOwner(editor));
	const castDomain = useMemo(() => ({ ...owner, activeId: activeChar.id }), [owner, activeChar.id]);
	const [mounted, setMounted] = useState({});
	const characters = useMemo(() => registerCastRigs(entries).map(entry => ({
		...entry, placementKeys: placementRows(entry.ikEdits?.keys), take: savedTake(entry.motionTake),
	})), [entries]);
	const rigs = useMemo(() => Object.fromEntries(characters.filter(entry => !entry.hidden && !isProxyFigure(entry) && mounted[entry.id])
		.map(entry => [entry.id, mounted[entry.id]])), [characters, mounted]);
	if (Object.keys(mounted).length !== Object.keys(rigs).length) setMounted(rigs);
	const characterViews = useMemo(() => characterRows(characters, { tlFrame, shots, partColoursEnabled, partColoursMode, setMounted }), [characters, partColoursEnabled, partColoursMode, shots, tlFrame]);
	const gizmoView = characterGizmoView({ selected: !!characterIdFromHierarchyId(selectedHierarchyId), characters,
		activeCharacterId: activeChar.id, activeCharacter: activeChar, activeId: activeChar.id, shots, frame: tlFrame });
	const objectTracks = useMemo(() => savedTracks(entries), [entries]);
	const attachFrameAtRef = useRef(null), carrierRegistryRef = useRef(new Set());
	const attachFrameRef = useMemo(() => ({ current: (id, bone, out) => attachFrameMatrix(rigs[id] ?? null, bone, out) }), [rigs]);
	const sceneObjectLookupRef = useMemo(() => ({ current: new Map(sceneObjects.map(object => [object.id, object])) }), [sceneObjects]);
	const syncCarriers = () => { for (const place of carrierRegistryRef.current) place(); };
	function add({ character }) {
		const rows = owner.read(), id = character.id ?? nextCharacterId(rows);
		const entry = land(editor.view, createCharacterEntry({ model: NEW_CHARACTER_MODEL, pose: DEFAULT_POSE, ...character, id }, rows.length), character);
		editor.stage(() => ({ characters: [...rows, entry] }));
		setSelectedHierarchyId(characterRowId(id));
		return { affectedIds: [id], characterId: id };
	}
	function removeCharacter(id) {
		editor.edit(row => ({ ...row, stage: { ...row.stage, characters: row.stage.characters.filter(entry => entry.id !== id) },
			objects: row.objects.map(object => object.attach?.characterId === id ? { ...object, attach: null } : object) }));
		if (id === activeChar.id) setSelectedHierarchyId("shot");
	}
	function moveCharacter(id, next) {
		const entry = owner.read().find(item => item.id === id);
		if (entry) return owner.edit("character.update", { characterId: id, patch: typeof next === "function" ? next(entry) : next });
	}
	function moveGizmo(_id, patch) {
		const next = {};
		for (const key of ["x", "y", "z"]) if (patch[key] !== undefined) next[key] = patch[key];
		if (patch.rotY !== undefined) next.rot = patch.rotY;
		const scale = patch.scaleX ?? patch.scaleY ?? patch.scaleZ;
		if (scale !== undefined) next.scale = scale;
		moveCharacter(activeChar.id, next);
	}
	function openStudio(id) {
		const entry = owner.read().find(item => item.id === id);
		const refusal = proxyRefusal(entry, "pose");
		if (refusal) {
			editor.notify(refusal);
			return;
		}
		setSelectedHierarchyId(characterRowId(id) + ".rig");
		setWorkflowMode("pose");
		exitPreview();
	}
	return {
		...view, characters, rigs, characterViews, objectTracks, activeRig: rigs[activeChar.id], activeCharacterId: activeChar.id,
		activeChar: characters.find(row => row.id === activeChar.id) ?? activeChar, castDomain,
		rigMountEpoch: view.glRecovery.epoch, attachFrameRef, attachFrameAtRef, syncCarriers, carrierRegistryRef, sceneObjectLookupRef,
		gizmoView, characterGizmoObject: characterGizmoObject(gizmoView, activeChar), moveGizmo, moveCharacter, removeCharacter,
		posing: false, openStudio, selectablePoses,
		spawnCharacter: (model, x, z) => add({ character: { model: model ?? NEW_CHARACTER_MODEL, x, z } }).characterId,
		actions: {
			"cast.replace": ({ characters }) => editor.stage(() => ({ characters: characters.map((row, index) => createCharacterEntry(row, index)) })),
			"character.add": ({ character = {} } = {}) => add({ character }),
			"character.remove": ({ characterId }) => {
				if (!owner.read().some(entry => entry.id === characterId)) return { refusedEn: "Character not found." };
				removeCharacter(characterId);
			},
			"character.update": owner.transform,
			"character.setPose": ({ characterId, pose, clearMotion }) => {
				const next = { pose: pose && typeof pose === "object" ? pose : DEFAULT_POSE, ...(clearMotion ? { ikEdits: null } : {}) };
				owner.update(characterId, entry => Object.keys(next).some(name => !sameJson(entry[name] ?? null, next[name])) ? next : null);
			},
			"character.addWaypoint": ({ characterId, frame, x, z, rot }) => {
				let refused;
				owner.update(characterId, entry => {
					const keys = entry.ikEdits?.keys ?? [];
					const places = placementRows(keys);
					const seeded = !places.length && frame > 0
						? [...keys.filter(r => r.frame !== 0), { frame: 0, tracks: { ...keys.find(r => r.frame === 0)?.tracks, [PLACEMENT_TRACK]: placementTrackKey({ x: entry.x, z: entry.z, rot: entry.rot }) } }]
						: keys;
					const prev = placementOf(entry, seeded, Math.max(0, frame - 1));
					const heading = rot ?? (x !== prev.x || z !== prev.z ? Math.round(Math.atan2(x - prev.x, z - prev.z) * 180 / Math.PI * 100) / 100 : prev.rot);
					const old = seeded.find(r => r.frame === frame);
					const nextKeys = [...seeded.filter(r => r !== old), { frame, tracks: { ...old?.tracks, [PLACEMENT_TRACK]: placementTrackKey({ x, z, rot: heading }) } }].sort((a, b) => a.frame - b.frame);
					if (sameJson(keys, nextKeys)) { refused = `Waypoint at frame ${frame} already has those coordinates.`; return null; }
					return { ikEdits: { ...entry.ikEdits, keys: nextKeys } };
				});
				if (refused) return { refusedEn: refused };
			},
			"character.moveWaypoint": ({ characterId, from, to = from, x, z, rot }) => {
				let refused;
				owner.update(characterId, entry => {
					const keys = entry.ikEdits?.keys ?? [];
					const src = keys.find(r => r.frame === from && r.tracks?.[PLACEMENT_TRACK]?.p);
					if (!src) { refused = `No route waypoint at frame ${from}.`; return null; }
					if (to !== from && keys.some(r => r.frame === to && r.tracks?.[PLACEMENT_TRACK]?.p)) { refused = `A route waypoint already exists at frame ${to}.`; return null; }
					const p = src.tracks[PLACEMENT_TRACK].p;
					const loc = { x: x ?? p.x, z: z ?? p.z, rot: rot ?? p.y };
					const without = keys.flatMap(r => {
						if (r !== src) return [r];
						const { [PLACEMENT_TRACK]: _drop, ...rest } = r.tracks;
						return Object.keys(rest).length ? [{ ...r, tracks: rest }] : [];
					});
					const dst = without.find(r => r.frame === to);
					const nextKeys = [...without.filter(r => r !== dst), { frame: to, tracks: { ...dst?.tracks, [PLACEMENT_TRACK]: placementTrackKey(loc) } }].sort((a, b) => a.frame - b.frame);
					if (sameJson(keys, nextKeys)) { refused = `Waypoint at frame ${from} already matches.`; return null; }
					return { ikEdits: { ...entry.ikEdits, keys: nextKeys } };
				});
				if (refused) return { refusedEn: refused };
			},
			"character.removeWaypoint": ({ characterId, frame }) => {
				let refused;
				owner.update(characterId, entry => {
					const keys = entry.ikEdits?.keys ?? [];
					if (!keys.some(r => r.frame === frame && r.tracks?.[PLACEMENT_TRACK]?.p)) { refused = `No route waypoint at frame ${frame}.`; return null; }
					const nextKeys = keys.flatMap(r => {
						if (r.frame !== frame) return [r];
						const { [PLACEMENT_TRACK]: _drop, ...rest } = r.tracks;
						return Object.keys(rest).length ? [{ ...r, tracks: rest }] : [];
					});
					return { ikEdits: nextKeys.length || entry.ikEdits?.pins?.length ? { ...entry.ikEdits, keys: nextKeys } : null };
				});
				if (refused) return { refusedEn: refused };
			},
			"character.clearWaypoints": ({ characterId }) => {
				let refused;
				owner.update(characterId, entry => {
					const keys = entry.ikEdits?.keys ?? [];
					if (!placementRows(keys).length) { refused = "Character has no route waypoints to clear."; return null; }
					const nextKeys = keys.flatMap(r => {
						if (!r.tracks?.[PLACEMENT_TRACK]) return [r];
						const { [PLACEMENT_TRACK]: _drop, ...rest } = r.tracks;
						return Object.keys(rest).length ? [{ ...r, tracks: rest }] : [];
					});
					return { ikEdits: nextKeys.length || entry.ikEdits?.pins?.length ? { ...entry.ikEdits, keys: nextKeys } : null };
				});
				if (refused) return { refusedEn: refused };
			},
		},
	};
}
