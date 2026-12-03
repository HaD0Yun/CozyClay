// The saved baseline of the open project outlives a reload (#1480). The full
// checkpoint stays in memory (projectSnapshotRef); a hash of it is kept in the
// browser next to the session, with whether it came from the remembered
// project file. A fresh page compares the session with that hash, so unsaved
// work still counts as unsaved, and restoring the remembered file never
// replaces work the file lacks without asking.
import { useEffect } from "react";
import { ko } from "../locale.js";

const PROJECT_BASELINE_KEY = "cozyclay.project-baseline.v1";

// cyrb53: a fast 53-bit string hash; a checkpoint is compared, not secured.
function snapshotHash(text) {
	let h1 = 0xdeadbeef, h2 = 0x41c6ce57;
	for (let i = 0; i < text.length; i++) {
		const code = text.charCodeAt(i);
		h1 = Math.imul(h1 ^ code, 2654435761);
		h2 = Math.imul(h2 ^ code, 1597334677);
	}
	h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
	h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
	return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(36);
}

function readBaseline(storage = globalThis.localStorage) {
	try {
		const value = JSON.parse(storage?.getItem(PROJECT_BASELINE_KEY) || "null");
		return typeof value?.hash === "string" ? { hash: value.hash, file: value.file === true } : null;
	} catch {
		return null;
	}
}

function writeBaseline(value, storage = globalThis.localStorage) {
	try { storage?.setItem(PROJECT_BASELINE_KEY, JSON.stringify(value)); } catch { /* the in-memory baseline still holds */ }
}

// Adds to the scenes domain: setBaseline (every saved checkpoint goes through
// it), isBaseline (the dirty test) and confirmReplace (asked before the
// remembered file replaces the session). `collect(name)` is the checkpoint of
// the current session.
export function attachProjectBaseline(appContext, domain, collect) {
	// Read when used: the App declares the ref after the domain is created.
	const saved = () => appContext.shared.projectSnapshotRef;
	domain.setBaseline = (snapshot) => {
		saved().current = snapshot;
		writeBaseline({ hash: snapshotHash(snapshot), file: Boolean(appContext.shared.projectHandleRef.current) });
	};
	domain.isBaseline = (snapshot) => {
		// A fresh page: the stored hash stands in for the checkpoint until the
		// session matches it. With nothing stored the session is its own baseline.
		const ref = saved(), stored = ref.current ? null : readBaseline();
		if (!ref.current) ref.current = stored ? `#${stored.hash}` : snapshot;
		if (ref.current.startsWith("#")) {
			if (`#${snapshotHash(snapshot)}` !== ref.current) return false;
			ref.current = snapshot;
		}
		return snapshot === ref.current;
	};
	// True only when the session is exactly what was last saved to or opened
	// from the remembered file: then that file replaces nothing.
	domain.matchesSavedFile = () => {
		const stored = readBaseline(), name = domain.metadata().name;
		return Boolean(stored?.file && name !== null && snapshotHash(collect(name)) === stored.hash);
	};
	const question = () => ko("Discard unsaved changes in this browser and open the saved project file?",
		"이 브라우저의 저장되지 않은 변경사항을 버리고 저장된 프로젝트 파일을 열까요?", "放弃此浏览器中未保存的更改并打开已保存的项目文件？");
	domain.confirmReplace = () => domain.matchesSavedFile() || globalThis.window?.confirm?.(question()) === true;
}

// Closing or reloading the tab with unsaved changes asks first. A host app
// (the desktop app) owns its window's close, so the page leaves it alone there.
export function useUnsavedChangesGuard(domain) {
	useEffect(() => {
		const warn = (event) => {
			if (globalThis.window?.cozyclayHost || !domain.dirtyStore.read("projectDirty")) return;
			event.preventDefault();
			event.returnValue = "";
		};
		window.addEventListener("beforeunload", warn);
		return () => window.removeEventListener("beforeunload", warn);
	}, [domain]);
}
