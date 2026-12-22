import { preferences } from "../shell/dock-storage.js";
import { SHOT_ASPECT_PRESETS, loadWorkspaceLayout } from "../stage-startup-defaults.js";
import { RIG_HIERARCHY_FOCUS } from "../stage-labels-ko.js";
import { useState, useRef, useEffect, useMemo } from "react";
import { characterRowId, parseRigNodeId, characterRowExists } from "../hierarchy-model.js";
import { readAutoColor, writeAutoColor } from "../auto-color.js";
import { readSketch, saveSketch } from "./sketch.js";
import { sceneObjectIdFromHierarchy, isEffectivelyHidden } from "../scene-objects.js";
import { GUIDE_MODES, readStoredGuideMode, writeStoredGuideMode } from "../shot-guides.js";
import { readStoredGridView, writeStoredGridView } from "../grid-view.js";
import { isProxyFigure } from "../scenes.js";
import { forwardFrom, aimAt } from "../controls.jsx";
import { bodyScale } from "../lowvis/studio/figure.js";
import { useWorkspace } from "../shell/use-workspace.js";
import { characterIdFromHierarchyId } from "../hierarchy-model.js";
import { applyLightingRecipe, createKeyLight, normalizeLighting } from "../stage-lighting.js";
import { distanceToShow, openStageRect } from "./open-stage.js";
import { sameJson } from "../same-json.js";

export function useControls(editor, scene, source, resume, storage) {
	const { stage, objects: sceneObjects } = scene, { shotAspect: shotAspectKey, sensorId, characters, keyLight } = stage;
	const shotOutput = SHOT_ASPECT_PRESETS[shotAspectKey] ?? SHOT_ASPECT_PRESETS["16:9"];
	const [workspaceLayout, setWorkspaceLayout] = useState(loadWorkspaceLayout);
	const workspace = useWorkspace({ workspaceLayout, setWorkspaceLayout, shotOutput, runStudioAction: editor.perform });
	const [inspectorActionsOpen, setInspectorActionsOpen] = useState(false);
	const [selectedHierarchyId, setSelectedRow] = useState(() => resume?.lookThroughShot ? "camera"
		: characterRowId(characters[0]?.id) ?? source?.selectionFor(scene) ?? "shot");
	const [mode, setWorkflowMode] = useState(selectedHierarchyId === "camera" ? "camera" : "scene");
	const workflowMode = !characters.length && mode === "pose" ? "scene" : mode;
	if (mode !== workflowMode) setWorkflowMode(workflowMode);
	const [lookThroughShot, setLookThroughShot] = useState(resume?.lookThroughShot ?? false);
	const [gizmoMode, setGizmoMode] = useState("move"), [snapEnabled, setSnapEnabled] = useState(true);
	// How the scene is drawn is kept with the scene: it shows in pictures and videos too.
	const [autoColor, setAutoColor] = useState(() => readAutoColor(storage));
	useEffect(() => writeAutoColor(storage, autoColor), [autoColor, storage]);
	const [sketch, setSketch] = useState(() => readSketch(storage));
	useEffect(() => saveSketch(sketch, storage), [sketch, storage]);
	const [partColoursEnabled, setPartColoursEnabled] = useState(false), [partColoursMode, setPartColoursMode] = useState("shaded");
	const [activeId, setActiveId] = useState(null);
	const selectedSceneObjectId = sceneObjectIdFromHierarchy(selectedHierarchyId);
	const selectedSceneObject = sceneObjects.find(entry => entry.id === selectedSceneObjectId);
	const characterId = characterIdFromHierarchyId(selectedHierarchyId);
	const activeCharIndex = Math.max(0, characters.findIndex(entry => entry.id === (characterId ?? activeId)));
	const activeChar = characters[activeCharIndex] ?? origin;
	const rowIdForCharIndex = index => characterRowId(characters[index]?.id);
	const charKeyToHierarchyId = key => characterRowId(key.startsWith("char:") ? key.slice(5) : key);
	const ikMode = workflowMode === "pose" && !!characters.length;
	const shotCamRef = useRef(null), editorCamRef = useRef(null), poserCamRef = useRef(null);
	const look = useRef({ yaw: 0, pitch: 0, roll: 0 }), editorLook = useRef({ yaw: 0, pitch: 0 }), poserLook = useRef({ yaw: 0, pitch: 0 });
	const [guideMode, setGuideMode] = useState(() => readStoredGuideMode(preferences));
	useEffect(() => {
		writeStoredGuideMode(preferences, guideMode);
	}, [guideMode]);
	const gridAsked = Boolean(source?.grid);
	const [grids, showGrid] = useState({});
	const gridView = grids[gridAsked] ?? readStoredGridView(preferences, gridAsked);
	const setGridView = (next) => {
		const on = typeof next === "function" ? next(gridView) : next;
		showGrid({ ...grids, [gridAsked]: on });
		writeStoredGridView(preferences, on, gridAsked);
	};
	const [camGlide, setCamGlide] = useState(null);
	const filmback = useMemo(
		() => ({ sensorId, aspectRatio: shotOutput.aspect }),
		[sensorId, shotOutput.aspect],
	);
	const isCameraSelection = selectedHierarchyId === "camera";
	const isCharacterSelection = selectedHierarchyId === "characters" || (!parseRigNodeId(selectedHierarchyId) && characterRowExists(selectedHierarchyId, characters));
	// The View menu's four settings, as the menu reads them: one radio choice
	// for the part colours, and a dot on the trigger whenever the viewport is
	// showing something other than the plain stage.
	const partColoursChoice = partColoursEnabled ? partColoursMode : "off";
	const viewLooksActive = gridView || autoColor || partColoursEnabled || guideMode !== "off";
	const rigSelection = characterRowExists(selectedHierarchyId, characters) ? parseRigNodeId(selectedHierarchyId) : null;
	const isRigSelection = rigSelection !== null;
	// The scene row owns no settings of its own, so it leaves the empty-panel hint up rather than a blank column.
	const inspectorHasContent = isCameraSelection || isCharacterSelection || isRigSelection
		|| selectedHierarchyId === "environment" || selectedHierarchyId === "props" || selectedHierarchyId === "light" || Boolean(selectedSceneObject);
	/** The View menu's part colours: "off", "flat" or "shaded". */
	function choosePartColours(mode) {
		setPartColoursEnabled(mode !== "off");
		if (mode !== "off") setPartColoursMode(mode);
	}
	function changeKeyLight(_source, update) {
		editor.beginPointer();
		editor.stage(before => ({ keyLight: createKeyLight(typeof update === "function" ? update(before.keyLight) : { ...before.keyLight, ...update }) }));
	}
	const keyLightSelected = selectedHierarchyId === "light";
	const lightGizmoObject = useMemo(() => {
		if (!keyLightSelected || ikMode || source) return null;
		return {
			id: "__keylight__",
			x: keyLight.x,
			y: keyLight.y - 0.2,
			z: keyLight.z,
			height: 0.4,
			footprint: { width: 0.4, depth: 0.4 },
			rotY: 0,
			scaleX: 1,
			scaleY: 1,
			scaleZ: 1,
		};
	}, [keyLightSelected, ikMode, keyLight, source]);
	/* Selecting the Light from the hierarchy must SHOW the light: the sun sits
	 * high above the stage and the default view often does not contain it, so
	 * the editor camera glides in place to face it (position untouched). */
	function aimEditorAtKeyLight() {
		if (!editorCamRef.current || lookThroughShot || ikMode || source) return;
		setCamGlide({ target: { x: keyLight.x, y: keyLight.y, z: keyLight.z } });
	}
	function changeKeyLightFromGizmo(_id, patch) {
		changeKeyLight("gizmo", (current) => ({
			...current,
			x: patch.x !== undefined ? patch.x : current.x,
			y: patch.y !== undefined ? patch.y + 0.2 : current.y,
			z: patch.z !== undefined ? patch.z : current.z,
		}));
	}
	function exitPreview() { setLookThroughShot(false); }
	function selectWorkflowMode(next) {
		if (next === "pose") {
			const rig = activeChar.id && !isProxyFigure(activeChar) ? activeChar : characters.find(entry => !isProxyFigure(entry));
			if (!rig) return;
			setSelectedHierarchyId(characterRowId(rig.id) + ".rig");
			setWorkflowMode("pose");
		} else setSelectedHierarchyId(next === "camera" ? "camera" : "shot");
		if (next !== "camera") exitPreview();
	}
	function enterShotLook() {
		editor.view.setTlPlaying(false);
		setLookThroughShot(true);
		selectWorkflowMode("camera");
	}
	function setSelectedHierarchyId(id) {
		setSelectedRow(id);
		const selected = characterIdFromHierarchyId(id);
		if (selected) setActiveId(selected);
		// Switch tools with the selection, without moving the viewer's camera.
		if (id === "camera") setWorkflowMode("camera");
		else if (!selected || !ikMode) setWorkflowMode("scene");
	}
	function selectHierarchy(id) {
		editor.finish();
		setSelectedHierarchyId(id);
		if (id !== "camera") editor.view.setCraneSelectedIndex(null);
		const focus = RIG_HIERARCHY_FOCUS[parseRigNodeId(id)?.token];
		if (focus && ikMode) editor.view.setIkFocus(focus);
	}
	function frameWorldTarget(target, reach) {
		if (ikMode) {
			editor.view.framePoseCamera?.(target, reach);
			return;
		}
		const camera = (lookThroughShot ? shotCamRef : editorCamRef).current;
		const paneLook = lookThroughShot ? look : editorLook;
		if (!camera) return;
		// The picture is drawn around the middle of the open part (viewport-visible-rect.js): only the distance has to fit it.
		const distance = distanceToShow(camera, reach, reach, openStageRect());
		const back = forwardFrom(paneLook.current.yaw, paneLook.current.pitch).multiplyScalar(-distance);
		const position = {
			x: target.x + back.x,
			y: Math.max(target.y + back.y, 0.3),
			z: target.z + back.z,
		};
		if (!lookThroughShot) {
			setCamGlide({ position, target });
			return;
		}
		camera.position.set(position.x, position.y, position.z);
		const angles = aimAt(camera.position, target);
		paneLook.current.yaw = angles.yaw;
		paneLook.current.pitch = angles.pitch;
		camera.rotation.order = "YXZ";
		camera.rotation.set(angles.pitch, angles.yaw, 0);
		editor.view.commitManualCameraFraming();
	}

	function objectBound(entry) {
		const bound = entry && source?.instances.bounds(entry.id);
		if (bound) return bound;
		if (!entry) return null;
		const size = Math.max(entry.height ?? 1, entry.footprint?.width ?? 1, entry.footprint?.depth ?? 1);
		return { center: { x: entry.x, y: (entry.y ?? 0) + (entry.height ?? 1) / 2, z: entry.z }, reach: size / 2 };
	}
	function sceneBounds() {
		const rows = [
			...characters.map(entry => ({ x: entry.x, y: (entry.y ?? 0) + 0.9 * bodyScale(entry), z: entry.z, radius: bodyScale(entry) })),
			...sceneObjects.filter(entry => !isEffectivelyHidden(entry, sceneObjects, characters)).map(entry => {
				const { center, reach } = objectBound(entry);
				return { x: center.x, y: center.y, z: center.z, radius: reach };
			}),
		];
		if (!rows.length) return null;
		const target = rows.reduce((sum, row) => ({ x: sum.x + row.x / rows.length, y: sum.y + row.y / rows.length, z: sum.z + row.z / rows.length }), { x: 0, y: 0, z: 0 });
		const radius = Math.max(1, ...rows.map(row => Math.hypot(row.x - target.x, row.y - target.y, row.z - target.z) + row.radius));
		return { target, radius };
	}
	function wholeSceneFrame() { return sceneBounds() ?? { target: { x: 0, y: 1, z: 0 }, radius: 2 }; }
	function frameAll() { const { target, radius } = wholeSceneFrame(); frameWorldTarget(target, radius); }
	function setAxisView(axis) {
		const { target, radius } = wholeSceneFrame(), camera = editorCamRef.current;
		if (!camera) return;
		const distance = distanceToShow(camera, radius, radius, openStageRect());
		const offsets = { front: { x: 0, y: radius * 0.2, z: distance }, side: { x: distance, y: radius * 0.2, z: 0 }, top: { x: 0, y: distance, z: 0.001 } };
		const offset = offsets[axis];
		if (!offset || lookThroughShot || ikMode) return;
		setCamGlide({ position: { x: target.x + offset.x, y: Math.max(0.3, target.y + offset.y), z: target.z + offset.z }, target });
	}
	function frameSelection(id) {
		const object = id ? sceneObjects.find(item => item.id === id) : selectedSceneObject;
		const bound = object && source?.instances.bounds(object.id);
		if (bound) frameWorldTarget(bound.center, bound.reach);
		else if (object) frameWorldTarget({ x: object.x, y: object.y + object.height / 2, z: object.z }, Math.max(0.5, object.height));
		else if (keyLightSelected) frameWorldTarget(keyLight, 0.8);
		else if (activeChar.id && (isCharacterSelection || isRigSelection)) {
			const scale = bodyScale(activeChar);
			frameWorldTarget({ x: activeChar.x, y: (activeChar.y ?? 0) + 0.9 * scale, z: activeChar.z }, 1.8 * scale);
		}
		else frameAll();
	}
	const setStage = fn => editor.edit(row => {
		const patch = typeof fn === "function" ? fn(row.stage) : fn;
		if (!patch || Object.entries(patch).every(([k, v]) => sameJson(row.stage[k], v))) return row;
		return { ...row, stage: { ...row.stage, ...patch } };
	});
	return {
		...stage, ...workspace, workspaceLayout, setWorkspaceLayout, shotOutput, shotAspectKey, filmback,
		workflowMode, setWorkflowMode, selectWorkflowMode, lookThroughShot, setLookThroughShot, enterShotLook, exitShotLook: exitPreview, exitPreview,
		preview: false, playMode: false, uiTheme: "dark",
		inspectorActionsOpen, setInspectorActionsOpen, inspectorHasContent, isCameraSelection, isCharacterSelection, isRigSelection,
		activeCharIndex, activeChar, rowIdForCharIndex, charKeyToHierarchyId, rigSelection, ikMode,
		shotCamRef, editorCamRef, poserCamRef, look, editorLook, poserLook, camGlide, setCamGlide,
		editorSeed: source?.editor, editorResume: resume?.auto ? null : resume,
		aimEditor: (position, target) => { exitPreview(); setCamGlide({ position, target }); },
		frameAll, frameSelection, setAxisView, objectBound, sceneBounds, selectedHierarchyId, setSelectedHierarchyId, selectHierarchy,
		selectedSceneObjectId, selectedSceneObject, sceneObjects, gizmoMode, setGizmoMode, snapEnabled, setSnapEnabled,
		keyLightSelected, lightGizmoObject, aimEditorAtKeyLight, changeKeyLight, changeKeyLightFromGizmo, endGestureUndo: () => editor.finishPointer(),
		guideMode, gridView, setGridView, sketch, setSketch, autoColor, setAutoColor, partColoursChoice, partColoursEnabled, partColoursMode, viewLooksActive,
		actions: {
			"stage.setFilmback": setStage, "stage.setStyle": setStage, "stage.setEnvironment": setStage,
			"stage.setKeyLight": ({ keyLight }) => { if (!sameJson(editor.scene().stage.keyLight, createKeyLight({ ...editor.scene().stage.keyLight, ...keyLight }))) changeKeyLight("field", keyLight); },
			"stage.applyLighting": ({ preset, keep }) => setStage(before => applyLightingRecipe(before, preset, keep)),
			"stage.set": ({ lighting }) => setStage(before => ({ lighting: normalizeLighting({ ...before.lighting, ...lighting }) })),
			"view.setPartColours": ({ mode }) => partColoursChoice === mode ? { refusedEn: `Part colours already set to ${mode}.` } : choosePartColours(mode),
			"view.setGuideMode": ({ mode }) => !GUIDE_MODES.includes(mode) ? undefined : guideMode === mode ? { refusedEn: `Guide mode already set to ${mode}.` } : setGuideMode(mode),
			"view.setGridView": ({ enabled }) => gridView === Boolean(enabled) ? { refusedEn: `Reference Grid is already ${enabled ? "on" : "off"}.` } : setGridView(Boolean(enabled)),
			"view.setAutoColor": ({ enabled }) => autoColor === Boolean(enabled) ? { refusedEn: `Auto Color is already ${enabled ? "on" : "off"}.` } : setAutoColor(Boolean(enabled)),
			"view.setLookThrough": ({ enabled }) => lookThroughShot === Boolean(enabled) ? { refusedEn: `Look through shot is already ${enabled ? "on" : "off"}.` } : (enabled ? enterShotLook() : exitPreview()),
			"view.setInset": ({ collapsed }) => workspaceLayout.insetCollapsed === Boolean(collapsed) ? { refusedEn: `Inset viewport is already ${collapsed ? "collapsed" : "expanded"}.` } : workspace.setInsetCollapsed(Boolean(collapsed)),
			"view.select": ({ shotId }) => editor.view.selectTimelineShot(shotId),
		},
	};
}

const origin = { id: null, x: 0, y: 0, z: 0, rot: 0, scale: 1, layer: {} };
