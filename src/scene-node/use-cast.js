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
			partColoursEnabled, partColoursMode, scale: bodyScale(entry), pose: entry.pose ?? DEFAULT_POSE,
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
		...entry, placementKeys: placementRows(entry.ikEdits?.keys),
	})), [entries]);
	const rigs = useMemo(() => Object.fromEntries(characters.filter(entry => !entry.hidden && !isProxyFigure(entry) && mounted[entry.id])
		.map(entry => [entry.id, mounted[entry.id]])), [characters, mounted]);
	if (Object.keys(mounted).length !== Object.keys(rigs).length) setMounted(rigs);
	const characterViews = useMemo(() => characterRows(characters, { tlFrame, shots, partColoursEnabled, partColoursMode, setMounted }), [characters, partColoursEnabled, partColoursMode, shots, tlFrame]);
	const gizmoView = characterGizmoView({ selected: !!characterIdFromHierarchyId(selectedHierarchyId), characters,
		activeCharacterId: activeChar.id, activeCharacter: activeChar, activeId: activeChar.id, shots, frame: tlFrame });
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
		...view, characters, rigs, characterViews, activeRig: rigs[activeChar.id], activeCharacterId: activeChar.id,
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
				const nextPose = typeof pose === "object" && pose !== null ? pose : DEFAULT_POSE;
				owner.update(characterId, entry => {
					const patch = {};
					if (!sameJson(entry.pose, nextPose)) patch.pose = nextPose;
					if (clearMotion && entry.ikEdits) patch.ikEdits = null;
					return Object.keys(patch).length ? patch : null;
				});
			},
		},
	};
}
