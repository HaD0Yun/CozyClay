import { useState, useEffect, useLayoutEffect, useMemo, useImperativeHandle } from "react";
import { AppContext } from "../app-context.js";
import StudioShell from "../shell/StudioShell.jsx";
import { StudioShellContext } from "../shell/studio-shell-context.js";
import { activeScene, NEW_CHARACTER_MODEL } from "../scenes.js";
import { useAssets } from "./use-assets.js";
import { useWebGlAvailable } from "../use-webgl-available.js";
import { useGlRecovery } from "../gl-context-recovery.jsx";
import { Toast } from "../ui.jsx";
import { useProject } from "./use-project.jsx";
import { useControls } from "./use-controls.js";
import { useTimeline } from "./use-timeline.js";
import { useObjects } from "./use-objects.js";
import { useSceneCast } from "./use-cast.js";
import { usePose } from "./use-pose.js";
import { useCamera } from "./use-camera.js";
import { useExports } from "./use-exports.js";
import { useCapture } from "./use-capture.js";
import * as noteActions from "./markers.js";
import { useInput } from "./use-input.js";
import { useShotDeleteKey } from "./use-shot-delete-key.js";
import { shotActions } from "./edit-shots.js";
import { bindPencilStrokes } from "./pencil-store.js";
import { useRuntimeError } from "./source-error.js";
import { ko } from "../locale.js";
import SceneViewport from "./SceneViewport.jsx";
import "../previs.css";
import "../shell/mode.css";

const empty = [];
export default function SceneEditor({ source: live, ref }) {
	const files = useProject(live);
	useImperativeHandle(ref, () => files, [files]);
	const { editor, document: project, source } = files;
	const scene = activeScene(project.scenes, project.activeSceneId);
	const [toast, setToast] = useState(live.startup.toast);
	useEffect(() => editor.subscribeToasts(event => setToast(event.uiMessage)), [editor]);
	const pencilStorage = files.embedded ? null : live.startup.storage;
	const pencilReadOnly = live.startup.saveBlocked || !!files.embedded;
	useLayoutEffect(() => {
		bindPencilStrokes(pencilStorage, scene.id, { readOnly: pencilReadOnly });
	}, [pencilStorage, scene.id, pencilReadOnly]);
	const activeSource = source.applies(scene.id, scene.objects) ? source : null;
	const runtimeError = useRuntimeError(activeSource);
	const [dismissedError, setDismissedError] = useState(null);
	return <Workspace key={files.key + scene.id} editor={editor} project={project} scene={scene} source={activeSource} files={files}>
		<Toast message={toast} onDone={() => setToast(prev => prev === toast ? "" : prev)} />
		{runtimeError && dismissedError !== runtimeError && (
			<div className="toast scene-runtime-error" role="alert" data-testid="scene-runtime-error">
				<span>{runtimeError.text}</span>
				<button type="button" className="scene-runtime-error-close" aria-label={ko("Dismiss", "닫기", "关闭")} onClick={() => setDismissedError(runtimeError)}>×</button>
			</div>
		)}
	</Workspace>;
}

function Workspace({ editor, project, scene, source, files, children }) {
	const controls = useControls(editor, scene, source, files.resume?.sceneId === scene.id ? files.resume : null);
	const timeline = useTimeline(editor, scene);
	const shared = {
		...editor.scenes, ...controls, ...timeline, source, noteActions, appContext: editor.app, scenes: project.scenes, activeSceneId: scene.id,
		glRecovery: useGlRecovery(), webGlAvailable: useWebGlAvailable(),
		runStudioAction: editor.perform, setToast: editor.notify,
		waypoints: controls.activeChar.layer?.waypoints ?? empty,
		...files.fields,
	};
	const cast = useSceneCast(editor, shared);
	const pose = usePose(editor, cast);
	const camera = useCamera(cast);
	const objects = useObjects(editor, cast);
	const stage = { ...cast, ...pose, ...camera, ...objects };
	const assets = useAssets(editor, stage);
	const capture = useCapture(stage);
	const output = useExports({ ...stage, ...capture });
	const view = { ...stage, ...capture, ...assets, ...output };
	useLayoutEffect(() => {
		editor.bind(view, {
			...files.actions, ...assets.actions, ...output.actions, ...controls.actions, ...cast.actions, ...objects.actions, ...pose.actions, ...shotActions(editor, view),
			"shot.captureCamera": view.captureCamera, "shot.frame": ({ preset }) => view.applyPreset(preset),
		});
	});
	useInput(editor);
	useShotDeleteKey(view.shots, editor.perform);
	const skins = view.characterViews.filter(entry => entry.model === NEW_CHARACTER_MODEL && view.rigs[entry.id]).length;
	const app = useMemo(() => editor.forCast(cast.castDomain), [editor, cast.castDomain]);
	return <AppContext.Provider value={app}><StudioShellContext.Provider value={view}>
		<StudioShell className={"app" + (view.renderActive ? "" : " render-idle")} style={view.workspaceStyle}
			data-workflow-mode={view.workflowMode} data-lowvis-skins={skins || undefined}
			data-rail-draw={view.railDraw ? 1 : undefined} data-shot-look={view.lookThroughShot ? 1 : undefined}
			data-plan-draw={view.railDraw || view.pathDraw ? 1 : undefined} viewport={<SceneViewport view={view} />}>
			{children}
		</StudioShell>
	</StudioShellContext.Provider></AppContext.Provider>;
}
