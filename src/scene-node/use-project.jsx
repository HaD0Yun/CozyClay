import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { SCENES_STORAGE_KEY, createSceneDocument, migrateScenesDocument, readSceneDocument, serializeSceneDocument } from "../scenes.js";
import { animationCopyOfStoryboard, createProjectDocument, downloadProjectFallback, hasFileSystemAccess, pickProjectFileForSave,
	readProjectDocument, readProjectFile, rememberRecentProject, requestHandlePermission, storeProjectSession, writeProjectFile } from "../project.js";
import { restoreProjectAssets } from "../project-assets.js";
import { resourceManifest } from "../project-resources.js";
import { pickProjectToOpen } from "../project-open-file.js";
import { projectSummary } from "../project-summary.js";
import { openAssetDb, getAsset, referencedAssetIds } from "../scene-assets.js";
import { WORKSPACE_LAYOUT_KEY } from "../stage-startup-defaults.js";
import { setPlaybackFrame } from "../motion/playback-frame-store.js";
import { ko } from "../locale.js";
import ProjectBrowser from "../project-browser.jsx";
import { createSession } from "./session.js";

async function collect(project, scenesDocument, workspaceLayout) {
	const ids = referencedAssetIds(scenesDocument.scenes);
	// Keep any opaque workflow assets that came with an older project. The
	// project writer filters this list to exactly the referenced records.
	const assets = new Map((project.assets ?? []).map(record => [record.id, record]));
	if (ids.size) {
		const db = await openAssetDb();
		try {
			await Promise.all([...ids].map(async id => {
				const record = await getAsset(db, id);
				if (record) assets.set(id, record);
			}));
		} finally { db.close(); }
	}
	return { ...project, scenesDocument, workspaceLayout, savedAt: Date.now(), assets: [...assets.values()] };
}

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

function session(document, project, handle = null) {
	const editor = createSession(document);
	return { editor, project, handle, baseline: editor.read(), key: crypto.randomUUID() };
}

export function useProject(source) {
	const { startup } = source;
	const { storage } = startup;
	const [loaded, setLoaded] = useState(() => session(startup.document, { name: source.title, castStyle: "rig", ...startup.session }));
	const { editor, project, handle, baseline, key } = loaded;
	const { slices: { project: document } } = useSyncExternalStore(editor.store.subscribe, editor.store.getSnapshot);
	const [projectMenuOpen, setProjectMenuOpen] = useState(false);
	const [projectBrowserOpen, setProjectBrowserOpen] = useState(false);
	const [projectStartupOpen, setProjectStartupOpen] = useState(false);
	const [projectSaveState, setState] = useState("saved");
	const [projectManifest, setManifest] = useState(null);
	const busy = useRef(false);
	useLocalCopy(editor, startup.saveBlocked, storage);
	const projectDirty = baseline !== document;
	function close() {
		setProjectMenuOpen(false);
		setProjectBrowserOpen(false);
		setProjectStartupOpen(false);
	}
	function install(next, doc, target) {
		if (busy.current) return;
		if (editor.read() !== baseline && !window.confirm(ko("Discard unsaved changes?", "저장하지 않은 변경 사항을 버릴까요?", "放弃未保存的更改？"))) return;
		close();
		editor.finish();
		if (next.workspaceLayout) localStorage.setItem(WORKSPACE_LAYOUT_KEY, JSON.stringify(next.workspaceLayout));
		storeProjectSession(next.name, { castStyle: next.castStyle }, storage);
		setPlaybackFrame(0);
		setState("saved");
		setManifest(resourceManifest({ ...next, scenesDocument: doc }));
		setLoaded(session(doc, next, target));
	}
	// Write the replacement only after the previous editor flushed its pending copy.
	useEffect(() => {
		if (startup.saveBlocked || !project.scenesDocument) return;
		try { storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(editor.read())); }
		catch (error) { editor.notify(error.message); }
	}, [editor, startup.saveBlocked, project.scenesDocument, storage]);
	async function open(entry) {
		try {
			let selected;
			if (entry) {
				if ((await requestHandlePermission(entry)) !== "granted") throw new Error(ko("Could not open the project.", "파일을 열 수 없어요.", "无法打开项目。"));
				selected = { handle: entry, file: await readProjectFile(entry) };
			} else selected = await pickProjectToOpen();
			if (selected.blocked) throw new Error(ko("Select the file again.", "파일을 다시 선택하세요.", "请重新选择文件。"));
			if (!selected.file) return;
			const result = readProjectDocument(selected.file.text);
			if (!result.ok) throw new Error(ko("Invalid project", "프로젝트 파일을 읽을 수 없어요", "无法读取项目") + " · " + result.reason);
			const next = result.project.wasStoryboard ? animationCopyOfStoryboard(result.project) : result.project;
			const checked = readSceneDocument(JSON.stringify(next.scenesDocument));
			if (!["valid", "migrated"].includes(checked.status) || checked.dropped) throw new Error(ko("Invalid scene", "장면을 열 수 없어요", "场景无效"));
			const doc = migrateScenesDocument(checked.document);
			source.restoreRails(doc);
			await restoreProjectAssets({ ...next, scenesDocument: doc });
			if (selected.handle) await rememberRecentProject(selected.handle, next.name, projectSummary(next));
			install(next, doc, result.project.wasStoryboard || result.problems.length ? null : selected.handle);
		} catch (error) { if (error.name !== "AbortError") editor.notify(error.message); }
	}
	async function save(asCopy) {
		if (busy.current) return;
		busy.current = true;
		setState("saving");
		try {
			editor.finish();
			const snapshot = editor.read(), layout = editor.view.workspaceLayout;
			const target = !asCopy && handle ? handle : hasFileSystemAccess() ? await pickProjectFileForSave(project.name) : null;
			const input = await collect(project, snapshot, layout);
			const manifest = resourceManifest(input);
			setManifest(manifest);
			if (manifest.missing.length) throw new Error(ko("Missing project assets", "프로젝트에 누락된 에셋이 있어요", "项目资源缺失"));
			const name = target?.name?.replace(/\.cclayproject$/i, "") || project.name;
			const serialized = JSON.stringify(createProjectDocument({ ...input, name }));
			if (target) {
				await writeProjectFile(target, serialized);
				await rememberRecentProject(target, name, projectSummary(input));
			} else downloadProjectFallback(serialized, name);
			storeProjectSession(name, { castStyle: project.castStyle }, storage);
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
		editor.store.rebase("project", update);
		const rename = !handle && project.name === source.title;
		if (rename) storeProjectSession(title, { castStyle: project.castStyle }, storage);
		setLoaded({ ...loaded, baseline: projectDirty || handle ? baseline : editor.read(),
			project: rename ? { ...project, name: title } : project });
	}
	return { editor, key, document, actions, refresh, busy,
		fields: { projectName: project.name, castStyle: project.castStyle, projectDirty, projectMenuOpen, setProjectMenuOpen,
			projectSaveState, projectStartupOpen, setProjectStartupOpen, setProjectBrowserOpen, projectManifest,
			saveStatus: { state: projectSaveState, text, dirty: projectDirty, name: project.name } },
		dialog: (projectBrowserOpen || projectStartupOpen) && <ProjectBrowser startup={projectStartupOpen} currentName={project.name}
			onOpen={entry => open(entry.handle)} onOpenFile={() => open()} onClose={close}
			onNew={(name, options) => {
				const scenesDocument = createSceneDocument();
				install({ name, ...options, scenesDocument }, scenesDocument, null);
			}} />,
	};
}
