import { useCallback, useEffect, useEffectEvent, useMemo, useReducer, useRef, useState, useSyncExternalStore } from "react";
import { SCENES_STORAGE_KEY, createSceneDocument, serializeSceneDocument } from "../scenes.js";
import { DEFAULT_CAST_STYLE, readProjectFile, rememberRecentProject, requestHandlePermission, storeProjectSession } from "../project.js";
import { decodeProject, saveProject } from "./project-files.js";
import { noteAutosave, noteOpened, noteSaved, noteSaveFailed } from "./telemetry.js";
import { resolveProjectSource } from "./portable-source.js";
import { restoreProjectAssets } from "../project-assets.js";
import { resourceManifest } from "../project-resources.js";
import { hasHostProjectFiles, subscribeHostProjectOpen } from "../host-project-files.js";
import { pickProjectToOpen } from "../project-open-file.js";
import { WORKSPACE_LAYOUT_KEY } from "../stage-startup-defaults.js";
import { playbackFrame, setPlaybackFrame } from "../motion/playback-frame-store.js";
import { ko } from "../locale.js";
import { sameJson } from "../same-json.js";
import { createSession } from "./session.js";
import { untitledProject } from "./source-session.js";
import { paneView, rememberPaneView } from "./pane-view.js";
import { lostMotions } from "../domains/motion/saved-take.js";

function useLocalCopy(editor, blocked, storage) {
	useEffect(() => {
		if (blocked) return;
		let timer;
		const save = () => {
			if (!timer) return;
			clearTimeout(timer);
			timer = null;
			try { storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(editor.read())); noteAutosave(); }
			catch (error) { noteAutosave(error); editor.notify(error.message); }
		};
		const unsubscribe = editor.store.subscribe(() => { clearTimeout(timer); timer = setTimeout(save, 130); }, "project");
		const suspend = () => {
			save();
			rememberPaneView(storage, paneView(editor.view, playbackFrame()));
		};
		const hide = () => { if (document.hidden) suspend(); };
		window.addEventListener("pagehide", suspend);
		window.addEventListener("cozyclay:save-edits", suspend);
		document.addEventListener("visibilitychange", hide);
		return () => {
			unsubscribe();
			save();
			window.removeEventListener("pagehide", suspend);
			window.removeEventListener("cozyclay:save-edits", suspend);
			document.removeEventListener("visibilitychange", hide);
		};
	}, [editor, blocked, storage]);
}

function session(document, project, handle = null, embedded = null, apart = false) {
	const editor = createSession(document);
	return { editor, project, handle, embedded, apart, baseline: editor.read(), key: crypto.randomUUID() };
}

export function useProject(live) {
	const { startup } = live;
	const { storage } = startup;
	const [loaded, setLoaded] = useState(() => ({
		...session(startup.document, { name: live.title, castStyle: DEFAULT_CAST_STYLE, ...startup.session }),
		resume: startup.view,
	}));
	const { editor, project, handle, baseline, key, embedded, apart } = loaded;
	const source = embedded ?? live;
	// A new project beside the scene a folder belongs to is kept by File > Save. The folder keeps its own scene.
	const blocked = startup.saveBlocked || !!embedded || apart;
	const subscribeProject = useCallback(listener => editor.store.subscribe(listener, "project"), [editor]);
	const getProjectSnapshot = useCallback(() => editor.store.getSnapshot("project"), [editor]);
	const { slices: { project: document } } = useSyncExternalStore(subscribeProject, getProjectSnapshot);
	const hostProjects = hasHostProjectFiles();
	const [projectSaveState, setState] = useState("saved");
	const [projectManifest, setManifest] = useState(null);
	const busy = useRef(false);
	const hostQueue = useRef([]);
	const [delivery, requestDelivery] = useReducer(value => value + 1, 0);
	function release() {
		busy.current = false;
		if (hostQueue.current.length) requestDelivery();
	}
	useLocalCopy(editor, blocked, storage);
	useEffect(() => () => embedded?.retire(embedded, editor), [embedded, editor]);
	const projectDirty = useMemo(() => baseline !== document && !sameJson(baseline, document), [baseline, document]);
	// Edits keep themselves beside the scene. Only a file the user opened or saved, or a copy, waits for File > Save.
	const unsaved = projectDirty && (!!handle || blocked);
	// The page keeps no copy of a project apart, so the browser asks before it is closed or reloaded. A host asks for itself.
	const atRisk = projectDirty && blocked && !hostProjects;
	useEffect(() => {
		if (!atRisk) return;
		const ask = event => event.preventDefault();
		window.addEventListener("beforeunload", ask);
		return () => window.removeEventListener("beforeunload", ask);
	}, [atRisk]);
	function canReplace() {
		return editor.read() === baseline || window.confirm(unsaved ? ko("Discard unsaved changes?", "저장하지 않은 변경 사항을 버릴까요?", "放弃未保存的更改？") : ko("Leave this scene?", "지금 장면을 닫을까요?", "离开当前场景？"));
	}
	function install(next, doc, target, { pinned = null, naming = false, apart = false } = {}) {
		const replacement = session(doc, next, target, pinned, apart);
		editor.finish();
		editor.notify("");
		if (next.workspaceLayout) {
			try { localStorage.setItem(WORKSPACE_LAYOUT_KEY, JSON.stringify(next.workspaceLayout)); }
			catch { /* The session can still open with its default layout. */ }
		}
		if (!startup.saveBlocked && !pinned && !apart) storeProjectSession(next.name, next, storage);
		setPlaybackFrame(0);
		setState("saved");
		setManifest(resourceManifest({ ...next, scenesDocument: doc }));
		setLoaded({ ...replacement, naming });
	}
	// Write the replacement only after the previous editor flushed its pending copy.
	useEffect(() => {
		if (blocked || !project.scenesDocument) return;
		try { storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(editor.read())); }
		catch (error) { editor.notify(error.message); }
	}, [editor, blocked, project.scenesDocument, storage]);
	async function open(entry) {
		if (busy.current) return;
		busy.current = true;
		let candidate;
		try {
			let selected;
			if (entry?.read) selected = { handle: null, file: entry.read() };
			else if (entry) {
				if ((await requestHandlePermission(entry)) !== "granted") throw new Error(ko("Could not open the project.", "파일을 열 수 없어요.", "无法打开项目。"));
				selected = { handle: entry, file: await readProjectFile(entry) };
			} else selected = await pickProjectToOpen();
			if (selected.blocked) throw new Error(ko("Select the file again.", "파일을 다시 선택하세요.", "请重新选择文件。"));
			if (!selected.file) return;
			const opened = decodeProject(selected);
			if (!canReplace()) return;
			const approved = editor.read();
			candidate = await resolveProjectSource(opened, live, live.restore);
			const { project: next, document: doc, handle: target } = opened;
			candidate.restoreRails(doc);
			await restoreProjectAssets({ ...next, scenesDocument: doc });
			if (editor.read() !== approved && !canReplace()) return;
			install(next, doc, target, { pinned: candidate === live ? null : candidate });
			candidate = null;
			noteOpened(next.savedAt);
			const lost = lostMotions(doc);
			if (lost) editor.notify(ko(`${lost} figure(s) and what they move stand still: their motion needs CozyClay 3 (npx cozyclay@3.3.10). It stays in the project.`, `인물 ${lost}명과 그 모션이 움직이던 물건은 움직이지 않아요. 이 모션은 CozyClay 3(npx cozyclay@3.3.10)에서만 재생돼요. 프로젝트에는 그대로 남아 있어요.`, `${lost} 个人物及其带动的物体保持静止：其动作需要 CozyClay 3（npx cozyclay@3.3.10）。动作仍保存在项目中。`));
			else if (!target && selected.handle) editor.notify(ko("This is a copy: the original file is unchanged.", "복사본을 열었어요. 원본 파일은 그대로예요.", "已打开副本，原始文件保持不变。"));
			if (target) await rememberRecentProject(target, next.name);
		} catch (error) { if (error.name !== "AbortError") editor.notify(error.message); }
		finally {
			release();
			if (candidate && candidate !== live) candidate.dispose();
		}
	}
	const openFromHost = useEffectEvent(open);
	// Dispatch after the last operation has committed its new editor and baseline.
	useEffect(() => subscribeHostProjectOpen(handle => {
		hostQueue.current.push(handle);
		requestDelivery();
	}), []);
	useEffect(() => {
		if (!busy.current && hostQueue.current.length) openFromHost(hostQueue.current.shift());
	}, [delivery]);
	async function save(asCopy) {
		if (busy.current) return;
		busy.current = true;
		setState("saving");
		try {
			editor.finish();
			const snapshot = editor.read(), layout = editor.view.workspaceLayout;
			const { name, target } = await saveProject(project, snapshot, layout, asCopy ? null : handle, setManifest, source.program);
			if (!blocked) storeProjectSession(name, project, storage);
			setLoaded({ ...loaded, baseline: snapshot, handle: target, project: { ...project, name } });
			setState("saved");
			noteSaved(snapshot);
		} catch (error) {
			if (error.name === "AbortError") setState("saved");
			else { setState("error"); noteSaveFailed(error); editor.notify(error.message); }
		} finally { release(); }
	}
	const text = projectSaveState === "saving" ? ko("Saving…", "저장 중…", "保存中…")
		: projectSaveState === "error" ? ko("Save failed", "저장 실패", "保存失败")
		: unsaved ? ko("Unsaved changes", "저장 안 된 변경 사항", "未保存的更改") : ko("Saved", "저장됨", "已保存");
	function create() {
		if (hostProjects || busy.current || !canReplace()) return;
		const name = untitledProject();
		const scenesDocument = createSceneDocument();
		install({ name, castStyle: DEFAULT_CAST_STYLE, scenesDocument }, scenesDocument, null, { naming: true, apart: !!storage.flush });
	}
	function finishNaming(value) {
		const name = value.trim() || project.name;
		if (!blocked) storeProjectSession(name, project, storage);
		setLoaded(current => ({ ...current, naming: false, project: { ...current.project, name } }));
	}
	const actions = {
		"project.new": create, "project.open": ({ handle }) => open(handle),
		"project.save": () => save(false), "project.saveAs": () => save(true),
	};
	function refresh(update, title) {
		if (embedded) return;
		editor.store.rebase("project", update);
		const rename = !handle && project.name === source.title;
		if (rename && !blocked) storeProjectSession(title, project, storage);
		setLoaded({ ...loaded, baseline: handle ? baseline : projectDirty ? update(baseline) : editor.read(),
			project: rename ? { ...project, name: title } : project });
	}
	return { editor, key, document, actions, refresh, busy, embedded, source, storage: blocked ? null : storage, resume: loaded.resume,
		fields: { projectName: project.name, castStyle: project.castStyle, projectDirty: unsaved, hostProjects,
			projectSaveState, projectManifest, finishNaming: loaded.naming ? finishNaming : null,
			saveStatus: { state: projectSaveState, text, dirty: unsaved, name: project.name } },
	};
}
