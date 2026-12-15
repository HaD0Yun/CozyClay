import { SCENES_STORAGE_KEY, serializeSceneDocument } from "../scenes.js";
import { loadProjectSession, storeProjectSession } from "../project.js";
import { loadSceneStartup } from "../stage-startup-defaults.js";
import { setPlaybackFrame } from "../motion/playback-frame-store.js";
import { sourceUpdate } from "./source-update.js";

const key = "cozyclay.scene-source.v1";

function storageFor(scope) {
	if (!scope) return localStorage;
	const prefix = "cozyclay." + scope + ".";
	return {
		getItem: name => localStorage.getItem(prefix + name),
		setItem: (name, value) => localStorage.setItem(prefix + name, value),
	};
}

export function rememberSource(source, doc) {
	const { storage, saveBlocked } = source.startup;
	if (saveBlocked || !doc.scenes.some(row => row.id === source.sceneId)) return;
	storage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(doc));
	storage.setItem(key, JSON.stringify({ revision: source.revision, defaults: source.defaults }));
}

export function openSource(source, scope) {
	const storage = storageFor(scope);
	const startup = { ...loadSceneStartup(storage), storage };
	if (startup.storageStatus === "absent") {
		startup.document = source.template;
		storeProjectSession(source.title, {}, storage);
	} else {
		let saved;
		try { saved = JSON.parse(storage.getItem(key)); } catch { /* keep the saved scene */ }
		if (source.revision && saved?.revision !== source.revision && saved?.defaults) {
			try { startup.document = sourceUpdate(saved.defaults, source.template.scenes[0])(startup.document); }
			catch { /* A missing or invalid previous baseline must not invalidate hand edits. */ }
		}
		source.restoreRails(startup.document);
	}
	startup.session = loadProjectSession(storage);
	source.localizeDefaults(startup.document, startup.session);
	const doc = startup.document, active = doc.scenes.find(s => s.id === doc.activeSceneId);
	if (active && source.applies(active.id, active.objects)) setPlaybackFrame(source.poster);
	return startup;
}
