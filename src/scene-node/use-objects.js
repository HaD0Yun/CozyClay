import { useMemo, useRef, useState } from "react";
import { Box3, Matrix4 } from "three";
import { EFFECT_KIND } from "../effects/effect-record.js";
import { TEXT_KIND } from "../text/text-record.js";
import { autoColorHex } from "../auto-color.js";
import { CUTOUT_KIND, createSculptObject, createSceneObject, updateSceneObject, removeSceneObject, sceneObjectHierarchyId, sceneObjectIdFromHierarchy,
	groupUnderNewEmpty, setSceneObjectParent, setSceneObjectAttach, descendantsOf } from "../scene-objects.js";
import { ATTACH_BONE_ROWS, attachPlacementPatch, placeSceneObject, sceneObjectMatrix } from "../stage-attach-frames.js";
import { characterIdFromHierarchyId, parseRigNodeId } from "../hierarchy-model.js";
import { sceneObjectsAt } from "../object-travel.js";
import { routeOwnerFor } from "../route-owner.js";
import { createStableItemId } from "../stable-items.js";
import { characterName } from "../character-name.js";
import { ko } from "../locale.js";

export function useObjects(editor, view) {
	const { selectedSceneObject, selectedSceneObjectId, sceneObjects, autoColor, source, characters,
		setSelectedHierarchyId, setGizmoMode, tlFrame, tlFrameCount, tlFps } = view;
	const [pathDraw, setPathDraw] = useState(false), [pathPointIndex, setPathPointIndex] = useState(null);
	const [renameRequest, setRenameRequest] = useState(null);
	const pathDragTokenRef = useRef(null), planPathTokenRef = useRef(null), timingTokenRef = useRef(null);
	const propWorldRef = useRef(null), propSyncRef = useRef(null);
	const stageSceneObjects = useMemo(() => !autoColor ? sceneObjects : sceneObjects.map(object => {
		if (object.renderer === CUTOUT_KIND) return object;
		return { ...object, autoColor: autoColorHex(object.id) };
	}), [sceneObjects, autoColor]);
	const routeOwner = routeOwnerFor(sceneObjects, selectedSceneObjectId);
	const pathTarget = selectedSceneObject?.attach ? null : routeOwner ?? selectedSceneObject;
	const animated = useMemo(() => sceneObjectsAt(sceneObjects, tlFrame, { frameCount: tlFrameCount, fps: tlFps }),
		[sceneObjects, tlFrame, tlFrameCount, tlFps]);
	const gizmoSceneObject = animated.find(row => row.id === selectedSceneObjectId) ?? selectedSceneObject;
	const [recentObjectColors, setRecent] = useState([]), [objectColorDraft, setObjectColorDraft] = useState(null);
	const [selectedPath, setSelectedPath] = useState(pathTarget?.id);
	if (selectedPath !== pathTarget?.id) {
		setSelectedPath(pathTarget?.id);
		setPathPointIndex(null);
		setPathDraw(false);
	}
	const [colorTarget, setColorTarget] = useState(selectedSceneObjectId);
	if (colorTarget !== selectedSceneObjectId) {
		setColorTarget(selectedSceneObjectId);
		setObjectColorDraft(null);
	}

	const read = () => editor.scene().objects;
	const change = fn => editor.edit(row => {
		const objects = fn(row.objects);
		return row.objects === objects ? row : { ...row, objects };
	});
	const select = id => setSelectedHierarchyId(id ? sceneObjectHierarchyId(id) : "props");
	const beginSceneTransaction = ({ cancel } = {}) => editor.begin("object.update", { cancel });
	const endSceneTransaction = (token, { commit = true } = {}) => editor.finish(!commit, token);
	const changeSceneObject = (id, patch) => change(rows => updateSceneObject(rows, id, patch));
	function insertObject(object) {
		if (!object) throw new Error(ko("Unknown object", "알 수 없는 오브젝트", "未知对象"));
		change(rows => [...rows, object]);
		select(object.id);
		setGizmoMode("move");
		return { affectedIds: [object.id] };
	}
	/** Words and effects are born on the floor at the origin; where something stands there they step aside to be seen. */
	function clearX({ footprint, height }) {
		const taken = read().filter(row => !row.hidden).map(row => source?.instances.boxOf(row.id)).filter(Boolean);
		const half = footprint.width / 2, deep = Math.max(footprint.depth / 2, 0.05);
		const spot = new Box3();
		for (let x = 0; x <= 10; x += 0.5) {
			spot.min.set(x - half, 0.05, -deep);
			spot.max.set(x + half, Math.max(height, 0.1), deep);
			if (!taken.some(box => box.intersectsBox(spot))) return x;
		}
		return 0;
	}
	function addSceneObject(kind, placement = {}) {
		const made = createSceneObject(kind, read(), placement);
		const object = placement.x === undefined && (made?.renderer === TEXT_KIND || made?.renderer === EFFECT_KIND) ? { ...made, x: clearX(made) } : made;
		const result = insertObject(object);
		if (object.renderer === "empty") setRenameRequest({ id: sceneObjectHierarchyId(object.id), nonce: Date.now() });
		return result;
	}
	function duplicate({ objectId = selectedSceneObjectId }) {
		const rows = read(), original = rows.find(row => row.id === objectId);
		if (!original) return;
		const names = new Set(rows.map(row => row.name));
		let name = original.name;
		for (let count = 2; names.has(name); count++) name = original.name + " " + count;
		const copy = { ...original, id: createStableItemId("object"), name, ...source?.instances.duplicateFields(original, rows) };
		// moved like any other object, so a route comes along
		return insertObject(updateSceneObject([copy], copy.id, { x: original.x + 0.5 })[0]);
	}
	function deleteSceneObject(id = selectedSceneObjectId) {
		if (!id) return;
		editor.edit(row => ({ ...row, objects: removeSceneObject(row.objects, id), stage: { ...row.stage,
			characters: row.stage.characters.map(entry => entry.parent === id ? { ...entry, parent: null } : entry) } }));
		if (id === selectedSceneObjectId) select(null);
	}
	function groupObjectUnderNewEmpty(id = selectedSceneObjectId) {
		const group = groupUnderNewEmpty(read(), id);
		if (!group) return;
		change(() => group.objects);
		select(group.emptyId);
		setRenameRequest({ id: sceneObjectHierarchyId(group.emptyId), nonce: Date.now() });
	}
	function toggleHierarchyHidden(id) {
		const objectId = sceneObjectIdFromHierarchy(id);
		if (objectId) changeSceneObject(objectId, { hidden: !read().find(row => row.id === objectId)?.hidden });
		const characterId = characterIdFromHierarchyId(id);
		if (characterId) editor.perform("character.update", { characterId, patch: { hidden: !characters.find(row => row.id === characterId)?.hidden } });
	}
	function attach(id, target) {
		const row = read().find(object => object.id === id);
		if (!row) return;
		const world = propWorldRef.current?.(id, new Matrix4()) ?? sceneObjectMatrix(row);
		const patch = attachPlacementPatch(world, target, editor.view.attachFrameRef.current);
		if (patch) change(rows => placeSceneObject(setSceneObjectAttach(rows, id, target), id, patch));
	}
	function reparent(child, destination, commit) {
		const id = sceneObjectIdFromHierarchy(child), char = characterIdFromHierarchyId(child);
		const parent = sceneObjectIdFromHierarchy(destination), target = characterIdFromHierarchyId(destination);
		if (!parent && !target && destination !== "props" && destination !== "shot") return false;
		if (char && !target && !parseRigNodeId(child)) {
			if (commit) editor.perform("character.update", { characterId: char, patch: { parent } });
			return true;
		}
		if (!id || id === parent || descendantsOf(read(), id).some(row => row.id === parent)) return false;
		if (commit) {
			if (target) attach(id, { characterId: target, bone: ATTACH_BONE_ROWS.get(parseRigNodeId(destination)?.token) ?? null });
			else change(rows => setSceneObjectParent(rows, id, parent));
		}
		return true;
	}
	const group = (children, parent) => change(rows => children.reduce((list, id) => setSceneObjectParent(list, id, parent), rows));
	return {
		stageSceneObjects, gizmoSceneObject, routeOwner, pathDraw, setPathDraw, pathTarget, pathPointIndex, setPathPointIndex,
		pathDragTokenRef, planPathTokenRef, timingTokenRef, propWorldRef, propSyncRef, store: { objects: sceneObjects },
		recentObjectColors, objectColorDraft, setObjectColorDraft, rememberSceneObjectColor: hex => setRecent(list => [hex, ...list.filter(x => x !== hex)].slice(0, 8)),
		objectDomain: { read, write: change }, insertObject, addSceneObject, changeSceneObject, deleteSceneObject, deleteSelectedSceneObject: () => deleteSceneObject(),
		renameSceneObject: (id, name) => changeSceneObject(id, { name }), renameRequest, groupObjectUnderNewEmpty, toggleHierarchyHidden,
		beginSceneTransaction, endSceneTransaction, hierarchyReparent: { canDrop: (a, b) => reparent(a, b, false), onDrop: (a, b) => reparent(a, b, true) },
		attachTargetLabel: ({ characterId, bone }) => [characterName(characters.find(row => row.id === characterId)), bone].filter(Boolean).join(" · "),
		actions: {
			"object.update": ({ id, patch }) => changeSceneObject(id, patch), "object.duplicate": duplicate,
			"object.add": ({ kind, placement }) => addSceneObject(kind, placement),
			"objects.replace": ({ objects }) => change(() => objects),
			"object.sculpt": ({ recipe, name, placement }) => insertObject(createSculptObject({ recipe, name }, read(), placement).object),
			"object.remove": ({ objectId }) => deleteSceneObject(objectId),
			"object.detach": ({ objectId }) => attach(objectId, null),
			"object.group": ({ children, parent }) => group(children, parent),
			"object.ungroup": ({ children }) => group(children, null),
		},
	};
}
