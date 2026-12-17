import { useEffect, useEffectEvent, useRef, useState, useSyncExternalStore } from "react";
import { SCENES_STORAGE_KEY, createSceneDocument, serializeSceneDocument } from "../scenes.js";
import { readProjectFile, rememberRecentProject, requestHandlePermission, storeProjectSession } from "../project.js";
import { decodeProject, saveProject } from "./project-files.js";
import { resolveProjectSource } from "./portable-source.js";
import { restoreProjectAssets } from "../project-assets.js";
import { resourceManifest } from "../project-resources.js";
import { subscribeHostProjectOpen } from "../host-project-files.js";
import { pickProjectToOpen } from "../project-open-file.js";
import { projectSummary } from "../project-summary.js";
import { WORKSPACE_LAYOUT_KEY } from "../stage-startup-defaults.js";
import { setPlaybackFrame } from "../motion/playback-frame-store.js";
import { ko } from "../locale.js";
import ProjectBrowser from "../project-browser.jsx";
import { createSession } from "./session.js";

function useLocalCopy(editor, blocked, storage) {
	useEffect(() => {
		if (blocked) return;
		let timer;
		const save = () => {
			if (!timer) return;
			clearTimeout(timer);
			timer = null;
			try { storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(editor.read())); }
			catch (error) { editor.notify(error.message); }
		};
		const unsubscribe = editor.store.subscribe(() => { clearTimeout(timer); timer = setTimeout(save, 130); });
		window.addEventListener("pagehide", save);
		return () => { unsubscribe(); save(); window.removeEventListener("pagehide", save); };
	}, [editor, blocked, storage]);
}

function session(document, project, handle = null, embedded = null) {
	const editor = createSession(document);
	return { editor, project, handle, embedded, baseline: editor.read(), key: crypto.randomUUID() };
}

export function useProject(live) {
	const { startup } = live;
	const { storage } = startup;
	const [loaded, setLoaded] = useState(() => session(startup.document, { name: live.title, castStyle: "rig", ...startup.session }));
	const { editor, project, handle, baseline, key, embedded } = loaded;
	const source = embedded ?? live;
	const blocked = startup.saveBlocked || !!embedded;
	const { slices: { project: document } } = useSyncExternalStore(editor.store.subscribe, editor.store.getSnapshot);
	const [projectMenuOpen, setProjectMenuOpen] = useState(false);
	const [projectBrowserOpen, setProjectBrowserOpen] = useState(false);
	const [projectStartupOpen, setProjectStartupOpen] = useState(false);
	const [projectSaveState, setState] = useState("saved");
	const [projectManifest, setManifest] = useState(null);
	const busy = useRef(false);
	useLocalCopy(editor, blocked, storage);
	useEffect(() => () => embedded?.retire(embedded, editor), [embedded, editor]);
	const projectDirty = baseline !== document;
	function close() {
		setProjectMenuOpen(false);
		setProjectBrowserOpen(false);
		setProjectStartupOpen(false);
	}
	function canReplace() {
		return editor.read() === baseline || window.confirm(ko("Discard unsaved changes?", "저장하지 않은 변경 사항을 버릴까요?", "放弃未保存的更改？"));
	}
	function install(next, doc, target, pinned = null) {
		const replacement = session(doc, next, target, pinned);
		close();
		editor.finish();
		if (next.workspaceLayout) {
			try { localStorage.setItem(WORKSPACE_LAYOUT_KEY, JSON.stringify(next.workspaceLayout)); }
			catch { /* The session can still open with its default layout. */ }
		}
		if (!pinned) storeProjectSession(next.name, { castStyle: next.castStyle }, storage);
		setPlaybackFrame(0);
		setState("saved");
		setManifest(resourceManifest({ ...next, scenesDocument: doc }));
		setLoaded(replacement);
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
			if (entry) {
				if ((await requestHandlePermission(entry)) !== "granted") throw new Error(ko("Could not open the project.", "파일을 열 수 없어요.", "无法打开项目。"));
				selected = { handle: entry, file: await readProjectFile(entry) };
			} else selected = await pickProjectToOpen();
			if (selected.blocked) throw new Error(ko("Select the file again.", "파일을 다시 선택하세요.", "请重新选择文件。"));
			if (!selected.file) return;
			const opened = decodeProject(selected);
			if (!canReplace()) return;
			candidate = await resolveProjectSource(opened, live, live.restore);
			const { project: next, document: doc, handle: target } = opened;
			candidate.restoreRails(doc);
			await restoreProjectAssets({ ...next, scenesDocument: doc });
			install(next, doc, target, candidate === live ? null : candidate);
			candidate = null;
			if (!target && selected.handle) editor.notify(ko("This is a copy: the original file is unchanged.", "복사본을 열었어요. 원본 파일은 그대로예요.", "已打开副本，原始文件保持不变。"));
			if (target) await rememberRecentProject(target, next.name, projectSummary(next));
		} catch (error) { if (error.name !== "AbortError") editor.notify(error.message); }
		finally {
			busy.current = false;
			if (candidate && candidate !== live) candidate.dispose();
		}
	}
	const openFromHost = useEffectEvent(open);
	useEffect(() => subscribeHostProjectOpen(handle => openFromHost(handle)), []);
	async function save(asCopy) {
		if (busy.current) return;
		busy.current = true;
		setState("saving");
		try {
			editor.finish();
			const snapshot = editor.read(), layout = editor.view.workspaceLayout;
			const { name, target } = await saveProject(project, snapshot, layout, asCopy ? null : handle, setManifest, source.program);
			if (!embedded) storeProjectSession(name, { castStyle: project.castStyle }, storage);
			setLoaded({ ...loaded, baseline: snapshot, handle: target, project: { ...project, name } });
			setState("saved");
		} catch (error) {
			if (error.name === "AbortError") setState("saved");
			else { setState("error"); editor.notify(error.message); }
		} finally { busy.current = false; }
	}
	const text = projectSaveState === "saving" ? ko("Saving…", "저장 중…", "保存中…")
		: projectSaveState === "error" ? ko("Save failed", "저장 실패", "保存失败")
		: projectDirty ? ko("Unsaved changes", "저장 안 된 변경 사항", "未保存的更改") : ko("Saved", "저장됨", "已保存");
	const actions = {
		"project.new": () => setProjectStartupOpen(true), "project.browse": () => setProjectBrowserOpen(true),
		"project.save": () => save(false), "project.saveAs": () => save(true),
	};
	function refresh(update, title) {
		if (embedded) return;
		editor.store.rebase("project", update);
		const rename = !handle && project.name === source.title;
		if (rename) storeProjectSession(title, { castStyle: project.castStyle }, storage);
		setLoaded({ ...loaded, baseline: projectDirty || handle ? baseline : editor.read(),
			project: rename ? { ...project, name: title } : project });
	}
	return { editor, key, document, actions, refresh, busy, embedded, source,
		fields: { projectName: project.name, castStyle: project.castStyle, projectDirty, projectMenuOpen, setProjectMenuOpen,
			projectSaveState, projectStartupOpen, setProjectStartupOpen, setProjectBrowserOpen, projectManifest,
			saveStatus: { state: projectSaveState, text, dirty: projectDirty, name: project.name } },
		dialog: (projectBrowserOpen || projectStartupOpen) && <ProjectBrowser startup={projectStartupOpen} currentName={project.name}
			onOpen={entry => open(entry.handle)} onOpenFile={() => open()} onClose={close}
			onNew={(name, options) => {
				if (busy.current || !canReplace()) return;
				const scenesDocument = createSceneDocument();
				install({ name, ...options, scenesDocument }, scenesDocument, null);
			}} />,
	};
}
