import {
	LEGACY_SCENE_STORAGE_KEY, LEGACY_SCENES_STORAGE_KEYS, SCENES_STORAGE_KEY,
	createSceneDocument, loadSceneDocumentFromStorage, serializeSceneDocument,
} from "../scenes.js";
import { createProjectDocument, loadProjectSession, storeProjectSession } from "../project.js";
import { ko } from "../locale.js";
import { setPlaybackFrame } from "../motion/playback-frame-store.js";
import { sourceUpdate } from "./source-update.js";
import { hasHostProjectFiles } from "../host-project-files.js";
import { readPaneView } from "./pane-view.js";
import { withOldStrokes } from "./pencil-store.js";

const key = "cozyclay.scene-source.v1";
const studioKeys = [SCENES_STORAGE_KEY, ...LEGACY_SCENES_STORAGE_KEYS, LEGACY_SCENE_STORAGE_KEY];
export const untitledProject = () => ko("Untitled Project", "제목 없는 프로젝트", "未命名项目");

const studioStore = storage => !storage.getItem(key) && studioKeys.some(name => storage.getItem(name));

/** The scenes a 3.x Studio kept in this browser and never in a file: { name, read }, or null. They stay where they
 * are. `read` gives them as the text of a project file, which opens as a copy. */
export function earlierWork(storage = globalThis.localStorage) {
	try {
		if (!studioStore(storage)) return null;
		const { status, document } = loadSceneDocumentFromStorage({ getItem: name => storage.getItem(name), setItem() {} });
		if (status !== "valid" && status !== "migrated") return null;
		const session = loadProjectSession(storage), name = session?.name ?? untitledProject();
		return { name, read: () => ({ text: JSON.stringify(createProjectDocument({ ...session, name, scenesDocument: document })) }) };
	} catch { return null; }
}

function storageFor(scope) {
	// A host's scene brings its own store, kept in the scene's folder.
	if (typeof scope === "object") return scope;
	// Older Studio tabs wrote a different document to this origin (earlierWork). Only
	// use the unscoped key for a clean checkout or a previous scene-editor save.
	try {
		if (!scope && (localStorage.getItem(key) || (!hasHostProjectFiles() && !studioStore(localStorage)))) return localStorage;
	} catch { /* loadSaved handles denied persistence */ }
	scope ||= "bundled";
	const prefix = "cozyclay." + scope + ".";
	return {
		getItem: name => localStorage.getItem(prefix + name),
		setItem: (name, value) => localStorage.setItem(prefix + name, value),
	};
}

// With no usable document, open the source itself. Never overwrite a
// newer document.
function loadSaved(storage) {
	try {
		const { status, document, dropped } = storage.readOnly ? { status: "future" } : loadSceneDocumentFromStorage(storage);
		if (status === "future") {
			return { saveBlocked: true, toast: ko("Saved scenes were written by a newer CozyClay — they have been left untouched and this session will not save", "저장된 장면은 더 최신 CozyClay에서 만들어졌어요. 이 세션에서는 건드리지 않고 저장도 하지 않습니다.") };
		}
		if (status === "absent" && !storage.damaged) return { saveBlocked: false };
		if (status === "corrupt" || storage.damaged) {
			return { saveBlocked: false, toast: ko("Saved scenes were unreadable — starting fresh; your previous scenes were kept for recovery", "저장된 장면을 읽을 수 없어 새로 시작합니다. 이전 장면은 복구용으로 보관했어요.", "无法读取已保存的场景 — 将重新开始；之前的场景已保留以便恢复。") };
		}
		return {
			document, saveBlocked: false,
			toast: dropped > 0 ? ko(`${dropped} saved scene(s) could not be restored`, `저장된 장면 ${dropped}개를 복원하지 못했어요.`, `有 ${dropped} 个已保存的场景无法恢复。`) : null,
		};
	} catch {
		return { saveBlocked: true };
	}
}

// Resolve root IDs before constructing the replacement scene, including
// changes written by an external editor while this tab was closed.
export function savedIdentities(scope) {
	try { return JSON.parse(storageFor(scope).getItem(key))?.identities; }
	catch { return null; }
}

export function rememberSource(source, doc) {
	const { storage, saveBlocked } = source.startup;
	if (saveBlocked || !doc.scenes.some(row => row.id === source.sceneId)) return;
	storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(doc));
	storage.setItem(key, JSON.stringify({ revision: source.revision, defaults: source.defaults, identities: source.identities }));
}

export function openSource(source, scope, defaultScene = false) {
	const storage = storageFor(scope);
	const startup = { ...loadSaved(storage), storage };
	// A host's unassigned pane has no scene yet. Explicit --file sources and
	// existing local projects still take priority over this empty stage.
	const blank = !startup.document && defaultScene && hasHostProjectFiles();
	if (!startup.document) {
		startup.document = blank ? createSceneDocument() : source.template;
		if (blank && !startup.saveBlocked) {
			try { storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(startup.document)); }
			catch { startup.saveBlocked = true; }
		}
		if (!startup.saveBlocked) storeProjectSession(blank ? untitledProject() : source.title, {}, storage);
	} else if (!startup.saveBlocked) {
		let saved;
		try { saved = JSON.parse(storage.getItem(key)); } catch { /* keep the saved scene */ }
		if (source.revision && saved?.revision !== source.revision && saved?.defaults) {
			try { startup.document = sourceUpdate(saved.defaults, source.template.scenes[0])(startup.document); }
			catch { /* A missing or invalid previous baseline must not invalidate hand edits. */ }
		}
		source.restoreRails(startup.document);
	}
	startup.session = startup.saveBlocked ? null : loadProjectSession(storage);
	if (blank && !startup.session) startup.session = { name: untitledProject() };
	source.localizeDefaults(startup.document, startup.session);
	if (!startup.saveBlocked) startup.document = withOldStrokes(startup.document, storage);
	const doc = startup.document, active = doc.scenes.find(s => s.id === doc.activeSceneId);
	if (active && !startup.saveBlocked) startup.view = readPaneView(storage, active);
	setPlaybackFrame(startup.view?.frame ?? (active && source.applies(active.id, active.objects) ? source.poster : 0));
	return startup;
}
