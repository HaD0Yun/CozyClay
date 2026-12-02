// The figure a new project starts with (#1431). A new project opened on an empty stage (#986), so the first Pose click
// landed on a disabled tab: 101 people in 14 days clicked it. Now a project the user creates (the first open, Create
// on the start screen, File > New Project) gets one figure on its first scene, the Cube figure (a rigged X Bot, so Pose
// works on it), or a capsule figure in a capsule-cast project.
//
// What does NOT get one: a project file the user opens or restores (its cast is what was saved, empty or not), a
// starter, an agent's project.new (it builds its own cast), a scene added to a project later, and a stage the user
// emptied. The rule is the project's creation, never "the stage is empty".
import { useContext, useEffect, useRef } from "react";
import { AppContext } from "./app-context.js";
import { NEW_CHARACTER_MODEL, PROXY_FIGURE_MODEL } from "./scenes.js";
import { useStudioShell } from "./shell/studio-shell-context.js";

// "off": the browser QA harness's returning author (tools/qa-browser.mjs); its suites add their own character.
export const STARTER_FIGURE_KEY = "cozyclay.starter-figure.v1";
const listeners = new Set();

/** The scenes domain created a project from the UI: `sceneId` is its first scene. */
export function markFreshProject(sceneId, castStyle) {
	for (const listener of listeners) {
		try { listener({ sceneId, castStyle }); } catch { /* the project stands without its figure */ }
	}
}

export function onFreshProject(listener) {
	listeners.add(listener);
	return () => listeners.delete(listener);
}

export const starterFigureModel = (castStyle) => (castStyle === "capsule" ? PROXY_FIGURE_MODEL : NEW_CHARACTER_MODEL);

export function starterFigureOff(storage = globalThis.localStorage) {
	try {
		return storage?.getItem(STARTER_FIGURE_KEY) === "off";
	} catch {
		return false;
	}
}

/** True when the fresh project's first scene is the one on screen and nobody has put a character on it yet. */
export function shouldAddStarterFigure({ fresh, activeSceneId, cast, off = false }) {
	return !off && Boolean(fresh?.sceneId) && fresh.sceneId === activeSceneId && Array.isArray(cast) && cast.length === 0;
}

/**
 * The fresh project's figure, when it still belongs there (shouldAddStarterFigure); true when it was added. It is the
 * Studio's setup, not the user's edit: its character.add runs as an automatic command, so it neither counts as authored
 * activity nor takes the one-shot craft:first_edit (#1472; 3.3.6 and 3.3.7 counted it, docs/analytics-queries.md).
 */
export function addStarterFigure(app, shell, fresh, off = starterFigureOff()) {
	const cast = app?.storeDomain?.("cast")?.read?.();
	const activeSceneId = app?.storeDomain?.("scenes")?.metadata?.()?.activeSceneId;
	if (!shouldAddStarterFigure({ fresh, activeSceneId, cast, off })) return false;
	shell?.spawnCharacter?.(starterFigureModel(fresh.castStyle), 0, 0, { automatic: true });
	return true;
}

/**
 * Adds the figure once the project.new that marked it has returned (never inside its command). `skipNext` (a ref):
 * while true, the next fresh project gets none and the ref goes back to false (the first-open tour sets its own stage).
 */
export function useStarterFigure(skipNext = null) {
	const app = useContext(AppContext), shell = useStudioShell();
	const latest = useRef(shell);
	useEffect(() => { latest.current = shell; });
	useEffect(() => onFreshProject((fresh) => {
		if (skipNext?.current) { skipNext.current = false; return; }
		setTimeout(() => addStarterFigure(app, latest.current, fresh), 0);
	}), [app]);
}
