// The editor's own controls for an agent (scene_control): the actions behind its buttons, through the same undo history.
import { ko } from "../locale.js";
import { sameJson } from "../same-json.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { actionTable, validateAgentStep } from "./agent-actions.js";
import { timelineOf } from "./edit-shots.js";

const moduleScene = editor => {
	const { source } = editor.view, template = source.template.scenes[0];
	if (editor.scene().id !== template.id) throw new Error("Select the source scene in the editor first.");
	return template;
};

const stageLightingActions = new Set(["stage.applyLighting", "stage.setKeyLight", "stage.set"]);
const errorCodes = {
	SHOT_RANGE_OCCUPIED: "A new shot needs free frames inside the timeline.",
	TIMELINE_FULL: "Timeline is full (28800 frames max).",
};

function viewSnapshot(view) {
	return {
		frame: playbackFrame(),
		selected: view.selectedHierarchyId,
		guideMode: view.guideMode,
		partColours: view.partColoursChoice,
		insetCollapsed: view.workspaceLayout?.insetCollapsed,
		gridView: view.gridView,
		autoColor: view.autoColor,
		lookThroughShot: view.lookThroughShot,
		preset: view.preset,
		fovDeg: view.fovDeg,
	};
}

const extra = {
	"undo": editor => editor.undoScene() ? undefined : { refusedEn: "Nothing to undo." },
	"redo": editor => editor.redoScene() ? undefined : { refusedEn: "Nothing to redo." },
	"playhead": (editor, { frame }) => {
		if (!Number.isInteger(frame) || frame < 0 || frame >= editor.view.tlFrameCount) throw new Error("Select a frame inside the timeline.");
		if (playbackFrame() === frame) return { refusedEn: `Playhead is already at frame ${frame}.` };
		editor.view.setTlFrame(frame);
	},
	"shot.reset": editor => {
		const { shotDocument } = moduleScene(editor);
		let unchanged = false;
		editor.edit(scene => {
			if (sameJson(scene.shotDocument, shotDocument)) { unchanged = true; return scene; }
			return { ...scene, shotDocument };
		});
		if (unchanged) return { refusedEn: "Shots already match the module." };
	},
	"object.reset": (editor, { id } = {}) => {
		const rows = moduleScene(editor).objects.filter(row => id === undefined || row.id === id || row.name === id);
		if (!rows.length) throw new Error("The module has no object " + JSON.stringify(id));
		const fresh = new Map(rows.map(row => [row.id, row]));
		let unchanged = false;
		editor.edit(scene => {
			const kept = scene.objects.map(row => fresh.get(row.id) ?? row);
			const nextObjects = [...kept, ...rows.filter(row => !scene.objects.some(old => old.id === row.id))];
			if (sameJson(scene.objects, nextObjects)) { unchanged = true; return scene; }
			return { ...scene, objects: nextObjects };
		});
		if (unchanged) return { refusedEn: "Objects already match the module." };
	},
};

function stageBlockedReason(editor, action, args) {
	if (stageLightingActions.has(action) && editor.view.source) {
		return {
			skip: true,
			reason: "This scene's module owns its lighting and sky; stage lighting actions do not show on module scenes. Edit lights in the module with scene_edit or add practical lights with object.add.",
		};
	}
	const look = action === "object.update" && ["color", "material", "finish"].filter(key => args.patch[key] !== undefined);
	if (look?.length && editor.scene().objects.some(row => row.id === args.id && editor.view.source?.instances.bindingFor(row))) {
		const onlyLook = look.length === Object.keys(args.patch).length;
		return { skip: onlyLook, reason: `The module draws this object, so its ${look.join(" and ")} is set there. Change it with scene_edit.` };
	}
	if (action === "stage.setEnvironment" && args.floor === true && editor.view.gridView) {
		const onlyFloor = Object.keys(args).length === 1;
		return {
			skip: onlyFloor,
			reason: onlyFloor
				? "The Reference Grid hides the stage floor on this scene. Call view.setGridView { enabled: false } first to show the floor."
				: "Environment updated, but the Reference Grid hides the stage floor; call view.setGridView { enabled: false } to show it.",
		};
	}
	return null;
}

function validationContext(editor) {
	const scene = editor.scene();
	return {
		frames: editor.view.tlFrameCount,
		objects: scene.objects ?? [],
		characters: scene.stage?.characters ?? [],
		shots: timelineOf(scene).shots ?? [],
		moduleObjects: editor.view.source?.template.scenes[0]?.objects ?? [],
	};
}

export async function control(editor, steps, pause) {
	if (!steps) return { actions: actionTable() };
	const done = [];
	let anyChanged = false, undoable = false;
	for (const { action, args = {} } of steps) {
		const at = "Step " + (done.length + 1) + " (" + action + "): ";
		const kept = done.length ? " The steps before it stand." : "";
		try { validateAgentStep(action, args, validationContext(editor), kept); }
		catch (error) { throw new Error(at + error.message, { cause: error }); }
		const blocked = stageBlockedReason(editor, action, args);
		if (blocked?.skip) {
			done.push({ action, changed: false, reason: blocked.reason });
			continue;
		}
		const document = editor.read(), view = editor.view, beforeView = viewSnapshot(view);
		let refused;
		if (extra[action]) {
			try { refused = extra[action](editor, args)?.refusedEn; }
			catch (error) { throw new Error(at + (errorCodes[error.code] ?? error.message) + kept, { cause: error }); }
		} else {
			const result = await editor.app.bus.run(action, args);
			if (!result.ok) throw new Error(at + (errorCodes[result.code] ?? result.message) + kept);
			refused = result.refusedEn;
		}
		const docChanged = editor.read() !== document;
		const isViewAction = action === "playhead" || action.startsWith("view.") || action === "shot.frame";
		const waitSteps = docChanged ? 20 : (isViewAction && !refused ? 4 : 0);
		for (let i = 0; i < waitSteps && editor.view === view; i++) await pause();
		const changed = docChanged || !sameJson(beforeView, viewSnapshot(editor.view));
		if (changed) anyChanged = true;
		if (docChanged) undoable = true;
		const reason = blocked?.reason ?? (changed ? undefined : refused ?? "No change: already matches the requested value.");
		done.push({ action, changed, ...(reason ? { reason } : {}) });
	}
	if (anyChanged && !undoable) editor.notify(ko("The agent changed the view.", "에이전트가 보기를 바꿨어요.", "代理更改了视图。"));
	else if (anyChanged) editor.notify(ko("The agent changed the editor. Undo takes it back.", "에이전트가 편집기를 바꿨어요. 실행 취소로 되돌릴 수 있습니다.", "代理更改了编辑器，可以撤销。"));
	return { done };
}
