// The editor's own controls for an agent (scene_control): the actions behind its buttons, through the same undo history.
import { ko } from "../locale.js";

// Files and projects stay the user's: an agent has the module and scene_export for those.
const usersOwn = /^(?:project|asset|export|run)\./;

const moduleScene = editor => {
	const { source } = editor.view, template = source.template.scenes[0];
	if (editor.scene().id !== template.id) throw new Error("Select the source scene in the editor first.");
	return template;
};

const extra = {
	"undo": editor => editor.undoScene(),
	"redo": editor => editor.redoScene(),
	"playhead": (editor, { frame }) => {
		if (!Number.isInteger(frame) || frame < 0 || frame >= editor.view.tlFrameCount) throw new Error("Select a frame inside the timeline.");
		editor.view.setTlFrame(frame);
	},
	"shot.reset": editor => {
		const { shotDocument } = moduleScene(editor);
		editor.edit(scene => ({ ...scene, shotDocument }));
	},
	"object.reset": (editor, { id } = {}) => {
		const rows = moduleScene(editor).objects.filter(row => id === undefined || row.id === id || row.name === id);
		if (!rows.length) throw new Error("The module has no object " + JSON.stringify(id));
		const fresh = new Map(rows.map(row => [row.id, row]));
		editor.edit(scene => {
			const kept = scene.objects.map(row => fresh.get(row.id) ?? row);
			return { ...scene, objects: [...kept, ...rows.filter(row => !scene.objects.some(old => old.id === row.id))] };
		});
	},
};

export async function control(editor, steps, pause) {
	const names = [...Object.keys(extra), ...Object.keys(editor.actions).filter(name => !usersOwn.test(name))].sort();
	if (!steps) return { actions: names };
	const done = [];
	for (const { action, args = {} } of steps) {
		const at = "Step " + (done.length + 1) + " (" + action + "): ";
		const kept = done.length ? " The steps before it stand." : "";
		if (!names.includes(action)) throw new Error(at + "no such action." + kept + " Actions: " + names.join(", "));
		const document = editor.read(), view = editor.view;
		let refused;
		if (extra[action]) {
			try { extra[action](editor, args); } catch (error) { throw new Error(at + error.message + kept, { cause: error }); }
		} else {
			const result = await editor.app.bus.run(action, args);
			if (!result.ok) throw new Error(at + result.message + kept);
			({ refused } = result);
		}
		const changed = editor.read() !== document;
		// The next step and the answer read the editor after it has drawn this one.
		for (let i = 0; changed && editor.view === view && i < 20; i++) await pause();
		// Only a step on the scene can have changed nothing (a wrong ID); the view is not part of it.
		done.push(action === "playhead" || action.startsWith("view.") ? { action } : { action, changed, ...(refused ? { reason: refused } : {}) });
	}
	editor.notify(ko("The agent changed the editor. Undo takes it back.", "에이전트가 편집기를 바꿨어요. 실행 취소로 되돌릴 수 있습니다.", "代理更改了编辑器，可以撤销。"));
	return { done };
}
