import * as THREE from "three";
import { createRef } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import "../styles/tokens.css";
import "../styles/themes.css";
import SceneEditor from "./SceneEditor.jsx";
import ErrorBoundary from "../error-boundary.jsx";
import "../styles.css";
import "./accents.css";
import "./camera-keys.css";
import "./lanes.css";
import "./filmstrip.css";
import "./tools.css";
import "./dock.css";
import "./shot-settings.css";
import "./surfaces.css";
import { ko, LOCALE } from "../locale.js";
import { installDomMutationGuard } from "../dom-mutation-guard.js";
import { installLine2RaycastGuard } from "../line2-raycast-guard.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { livePreview } from "./live-preview.js";
import { pictureFirst } from "./picture-first.js";
import { warmUp } from "./warm-up.js";
import { sourceDefaults, sourceUpdate } from "./source-update.js";
import { openSource, rememberSource, savedIdentities } from "./source-session.js";
import { openSceneEdits } from "./scene-edits.js";
import { allow, allowance, counted } from "./endless.js";
import { createRuntimeErrors } from "./source-error.js";
import { createSource } from "./source.js";
import { importedThree } from "./loose-three.js";
import { drawnElsewhere } from "./scene-page.js";
import { loadSceneSource } from "./source-loader.js";
import { noteAutosave, noteReady, noteSourceFailed, startTelemetry } from "./telemetry.js";
import SceneStage, { SceneRoot } from "./SceneStage.jsx";

// A scene and its add-ons import this copy of three (scene/three-addons.js): objects of two copies do not mix.
globalThis.__cozyclayThree = { scene: importedThree, library: THREE };
installDomMutationGuard();
installLine2RaycastGuard();
document.documentElement.lang = LOCALE === "zh" ? "zh-CN" : LOCALE;
document.title = "CozyClay · " + ko("Scene", "장면", "场景");

const root = createRoot(document.getElementById("root"));
const host = document.querySelector('meta[name="cozyclay-scene"]');
// Where hand edits are kept: a host's scene has its own store, any other a slot of this browser.
let scope = host?.dataset.scope ?? "bundled";
const session = createRef();
const geometryPool = new Map();
let current;
async function moduleFromText(code, revision) {
	const sourceURL = "/scene/content.js" + (revision ? "?revision=" + revision : "");
	async function run(text) {
		const url = URL.createObjectURL(new Blob([text + "\n//# sourceURL=" + sourceURL], { type: "text/javascript" }));
		try { return (await import(/* @vite-ignore */ url)).default; }
		finally { URL.revokeObjectURL(url); }
	}
	const text = counted(code, revision ?? null);
	try { return await run(text); }
	catch (error) {
		// Text the count could not read right runs as it is, and one with a fault says so in its own words.
		if (text === code || !(error instanceof SyntaxError)) throw error;
		return run(code);
	}
}

async function load(revision) {
	const url = new URL("/scene/content.js", document.baseURI);
	allow(!!current, current?.page.notes.took);
	if (revision) url.searchParams.set("revision", revision);
	// Import the verified bytes from one response. The previous path fetched the
	// same module once for its text and once again for dynamic import.
	const { code, sha256, factory } = await loadSceneSource(url, revision, {
		importSource: (text, sourceRevision) => moduleFromText(text, sourceRevision),
	});
	const prior = current?.identities ?? savedIdentities(scope);
	return bind(factory, { code, sha256 }, prior, revision);
}

async function restore(saved) {
	return bind(await moduleFromText(saved.code), saved, saved, saved.sha256, true);
}

function bind(factory, { code, sha256 }, prior, revision, detached = false) {
	const source = createSource(factory, LOCALE, detached ? new Map() : geometryPool, prior);
	const roots = source.identities.roots.map(({ name, id }) => ({ name, id }));
	const program = { code, sha256, id: source.sceneId, roots };
	function renderRoot(object) {
		const binding = source.instances.bindingFor(object);
		return binding ? <SceneRoot binding={binding} id={object.id} instances={source.instances} path={object.path} autoColor={object.autoColor} /> : null;
	}
	try {
		const template = source.createDocument();
		const defaults = sourceDefaults(template.scenes[0]);
		let mounted = false, resolveMount;
		const ready = new Promise(resolve => { resolveMount = resolve; });
		const runtimeErrors = createRuntimeErrors(revision);
		return { ...source, template, defaults, revision, program, detached, restore, retire, runtimeErrors, Stage: SceneStage, renderRoot,
			ready, get mounted() { return mounted; },
			markMounted(value) {
				mounted = value;
				if (!value) return;
				resolveMount();
				noteReady();
				// The canvas was made anew: what the scene drew into textures went with the old one.
				if (current?.page === source.page && drawnElsewhere(source)) void again(revision, () => current?.page === source.page).catch(error => console.error(error));
			} };
	} catch (error) { source.dispose(); throw error; }
}

// Three.js retains a compiled program while a material still uses it. Let the
// new scene draw once before dropping the old materials (also in a hidden tab).
function retire(previous, editor) {
	if (!previous) return;
	const release = () => {
		cancelAnimationFrame(raf);
		clearTimeout(timer);
		try { previous.dispose(); } catch (error) { editor?.notify(error.message); }
	};
	const timer = setTimeout(release, 500);
	let raf = requestAnimationFrame(() => { raf = requestAnimationFrame(release); });
}

const again = (revision, latest) => refresh(revision, latest, () => later(50), true);

async function refresh(revision, latest, pause, anew = false) {
	if (revision === current?.revision && !anew) return;
	let source;
	try {
		source = await load(revision);
		while (latest() && (session.current?.busy.current || session.current?.editor.editing ||
			(session.current && session.current.editor.view.recState !== "idle"))) await pause();
		if (!latest()) { source.dispose(); return; }
		const previous = current;
		source.startup = previous?.startup ?? openSource(source, scope, !host || host.hasAttribute("data-default"));
		if (previous) source.seek(playbackFrame());
		pictureFirst(revision);
		flushSync(() => {
			if (previous) session.current.refresh(sourceUpdate(previous.defaults, source.template.scenes[0]), source.title);
			root.render(<ErrorBoundary><SceneEditor source={source} ref={session} /></ErrorBoundary>);
		});
		current = source;
		const editor = session.current?.editor;
		if (editor && !session.current.embedded) {
			try { rememberSource(source, editor.read()); } catch (error) { editor.notify(error.message); }
		}
		// Fiber commits the canvas after the shell. Do not wait for another
		// polling interval or read pixels from the preceding revision.
		if (pause && latest() && editor?.view.source === source && !source.mounted) {
			let timer;
			try { await Promise.race([source.ready, new Promise(resolve => { timer = setTimeout(resolve, 4000); })]); }
			finally { clearTimeout(timer); }
		}
		retire(previous, editor);
		// The first scene of a page is built before there is a canvas.
		if (!anew && source.mounted && drawnElsewhere(source)) await refresh(revision, latest, pause, true);
	} catch (error) {
		noteSourceFailed("load", error);
		if (source !== current) source?.dispose();
		if (!current && latest()) root.render(<p role="alert">{ko("Cannot open the scene.", "장면을 열 수 없습니다.", "无法打开场景。")} {error.message}</p>);
		throw error;
	}
}

// Before the host shows another scene: the pending edit goes to the store, and the store to the folder.
async function saveEdits() {
	window.dispatchEvent(new Event("cozyclay:save-edits"));
	await scope.flush?.();
}

async function start() {
	if (!host) return refresh(null, () => true);
	if (host.dataset.scene) scope = await openSceneEdits(host.dataset.scene, scope, error => { noteAutosave(error); session.current?.editor.notify(error.message); });
	livePreview(host.content, host.dataset.scene ?? "", refresh, () => session.current?.editor, saveEdits, () => allowance(current?.page.notes.took));
}
const idle = () => new Promise(resolve => { requestIdleCallback(resolve, { timeout: 4000 }); });
const later = ms => new Promise(resolve => { setTimeout(resolve, ms); });
// The page an agent writes to stands idle until the first scene arrives, often for a minute. Building shaders holds the
// page up, for seconds on a slow one, so it ends as soon as somebody uses the page.
async function prepare() {
	const used = new AbortController();
	for (const name of ["pointerdown", "keydown", "wheel"]) window.addEventListener(name, () => used.abort(), { capture: true, passive: true, once: true, signal: used.signal });
	await later(1500);
	await idle();
	await warmUp(session.current?.editor.view?.captureRef.current, () => later(400).then(idle), used.signal);
}
void startTelemetry(host ? host.hasAttribute("data-counted") : null);
if (host) prepare().catch(error => console.warn("Could not warm up", error));
start().catch(error => {
	console.error(error);
	if (!current) root.render(<p role="alert">{ko("Cannot open the scene.", "장면을 열 수 없습니다.", "无法打开场景。")} {error.message}</p>);
});
