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
import "./filmstrip.css";
import "./object-path.css";
import "./tools.css";
import "./dock.css";
import "./shot-settings.css";
import "./surfaces.css";
import { ko, LOCALE } from "../locale.js";
import { installDomMutationGuard } from "../dom-mutation-guard.js";
import { installLine2RaycastGuard } from "../line2-raycast-guard.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { livePreview } from "./live-preview.js";
import { sourceDefaults, sourceUpdate } from "./source-update.js";
import { openSource, rememberSource, savedIdentities } from "./source-session.js";
import { createSource } from "./source.js";
import SceneStage, { SceneRoot } from "./SceneStage.jsx";

installDomMutationGuard();
installLine2RaycastGuard();
document.documentElement.lang = LOCALE === "zh" ? "zh-CN" : LOCALE;
document.title = "CozyClay · " + ko("Scene", "장면", "场景");

const root = createRoot(document.getElementById("root"));
const host = document.querySelector('meta[name="cozyclay-scene"]');
const scope = host?.dataset.scope ?? "bundled";
const session = createRef();
const geometryPool = new Map();
let current;
async function load(revision) {
	const url = new URL("/scene/content.js", document.baseURI);
	if (revision) url.searchParams.set("revision", revision);
	const { default: factory } = await import(/* @vite-ignore */ url.href);
	const source = createSource(factory, LOCALE, geometryPool, current?.identities ?? savedIdentities(scope));
	function renderRoot(object) {
		const binding = source.instances.bindingFor(object);
		return binding ? <SceneRoot binding={binding} id={object.id} instances={source.instances} /> : null;
	}
	try {
		const template = source.createDocument();
		const defaults = sourceDefaults(template.scenes[0]);
		let mounted = false, resolveMount;
		const ready = new Promise(resolve => { resolveMount = resolve; });
		return { ...source, template, defaults, revision, Stage: SceneStage, renderRoot,
			ready, get mounted() { return mounted; },
			markMounted(value) { mounted = value; if (value) resolveMount(); } };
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

async function refresh(revision, latest, pause) {
	if (revision === current?.revision) return;
	let source;
	try {
		source = await load(revision);
		while (latest() && (session.current?.busy.current || session.current?.editor.editing ||
			(session.current && session.current.editor.view.recState !== "idle"))) await pause();
		if (!latest()) { source.dispose(); return; }
		const previous = current;
		source.startup = previous?.startup ?? openSource(source, scope);
		if (previous) source.seek(playbackFrame());
		flushSync(() => {
			if (previous) session.current.refresh(sourceUpdate(previous.defaults, source.template.scenes[0]), source.title);
			root.render(<ErrorBoundary><SceneEditor source={source} ref={session} /></ErrorBoundary>);
		});
		current = source;
		const editor = session.current?.editor;
		if (editor) {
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
	} catch (error) {
		if (source !== current) source?.dispose();
		if (!current && latest()) root.render(<p role="alert">{ko("Cannot open the scene.", "장면을 열 수 없습니다.", "无法打开场景。")} {error.message}</p>);
		throw error;
	}
}

if (host) livePreview(host.content, refresh, () => session.current?.editor);
else refresh(null, () => true).catch(error => console.error(error));
