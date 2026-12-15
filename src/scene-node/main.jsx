import { createRoot } from "react-dom/client";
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
import { SCENES_STORAGE_KEY, serializeSceneDocument } from "../scenes.js";
import { loadProjectSession, storeProjectSession } from "../project.js";
import { loadSceneStartup } from "../stage-startup-defaults.js";
import { setPlaybackFrame } from "../motion/playback-frame-store.js";
import { createSource } from "./source.js";
import SceneStage, { SceneRoot } from "./SceneStage.jsx";

installDomMutationGuard();
installLine2RaycastGuard();
document.documentElement.lang = LOCALE === "zh" ? "zh-CN" : LOCALE;
document.title = "CozyClay · " + ko("Scene", "장면", "场景");

const root = createRoot(document.getElementById("root"));
async function boot() {
	const url = new URL("./content.js", document.baseURI);
	const { default: factory } = await import(/* @vite-ignore */ url.href);
	const source = createSource(factory, LOCALE);
	const startup = loadSceneStartup();
	if (startup.storageStatus === "absent") {
		startup.document = source.createDocument();
		localStorage.setItem(SCENES_STORAGE_KEY, serializeSceneDocument(startup.document));
		storeProjectSession(source.title);
	} else source.restoreRails(startup.document);
	startup.session = loadProjectSession();
	source.localizeDefaults(startup.document, startup.session);
	const doc = startup.document, active = doc.scenes.find(s => s.id === doc.activeSceneId);
	if (active && source.applies(active.id, active.objects)) setPlaybackFrame(source.poster);
	function renderRoot(object) {
		const binding = source.instances.bindingFor(object);
		return binding ? <SceneRoot binding={binding} id={object.id} instances={source.instances} /> : null;
	}
	root.render(<ErrorBoundary><SceneEditor source={{ ...source, startup, Stage: SceneStage, renderRoot }} /></ErrorBoundary>);
}
boot().catch(error => {
	console.error(error);
	root.render(<p role="alert">{ko("Cannot open the scene.", "장면을 열 수 없습니다.", "无法打开场景。")} {error.message}</p>);
});
