import { useMemo } from "react";
import { trackFeature } from "../analytics.js";
import { insertPathMark, pathMarks, pathPointAtFraction, pathProgressAt } from "../object-path.js";
import { liftPath, pathAtSpeed, pathHeights, pathPace, pathWithHeights } from "../object-ride.js";
import { timingIsFlat } from "../speed-envelope.js";
import { sceneObjectNameDisplayKo } from "../stage-labels-ko.js";
import { ko } from "../locale.js";
import { useStudioShell } from "../shell/studio-shell-context.js";

/**
 * The path of the picked object for the timeline, where it is drawn and shaped as the camera's rail is: null without an
 * object that can have one, `path` null as long as none is drawn. While a curve is dragged (`dragging`) all changes are one
 * step of the history and `giveUp` takes them back.
 */
export function useObjectRide(frame) {
	const { pathTarget, pathDraw, setPathDraw, setRailDraw, setWorkspaceLayout, changeSceneObject, shotsDomain, ikMode, pathPointIndex, setPathPointIndex,
		tlFrameCount, tlFps, tlPlaying, setTlPlaying, setTlFrame, cameraPreviewEndRef, setToast } = useStudioShell();
	const path = pathTarget?.path ?? null;
	const facts = useMemo(() => path && { heights: pathHeights(path), pace: pathPace(path, tlFrameCount, tlFps) }, [path, tlFrameCount, tlFps]);
	if (!pathTarget || ikMode) return null;
	const change = (next, { dragging = false } = {}) => {
		if (dragging) shotsDomain.beginGesture();
		changeSceneObject(pathTarget.id, { path: next });
	};
	const name = sceneObjectNameDisplayKo(pathTarget.name) ?? pathTarget.id;
	const tools = {
		name, drawing: pathDraw, playing: tlPlaying, path, change,
		toggleDrawing() {
			trackFeature("object_path");
			setPathDraw(!pathDraw);
			if (pathDraw) return;
			setRailDraw(false);
			setWorkspaceLayout((current) => ({ ...current, insetCollapsed: false }));
			setToast(ko(`Draw the path of ${name} on the floor, here or in the Top-View`, `3D 화면이나 탑뷰의 바닥에 ${name}의 경로를 그리세요`, `在三维视图或顶视图的地面上绘制 ${name} 的路径`));
		},
		preview() {
			cameraPreviewEndRef.current = null;
			if (!tlPlaying) setTlFrame(0);
			setTlPlaying(!tlPlaying);
		},
		remove() {
			changeSceneObject(pathTarget.id, { path: null });
			setPathPointIndex(null);
		},
	};
	if (!path) return { ...tools, ride: null };
	const { heights, pace } = facts, picked = heights[pathPointIndex], inner = picked && pathPointIndex > 0 && pathPointIndex < heights.length - 1;
	const here = pathPointAtFraction(path, pathProgressAt(path, frame, { frameCount: tlFrameCount, fps: tlFps }) ?? 0)?.y ?? 0;
	return { ...tools, ride: {
		heights, pace, picked, pointIndex: pathPointIndex, timing: path.timing ?? null, height: picked?.height ?? here,
		heightAt: (t) => pathPointAtFraction(path, t).y,
		pick: setPathPointIndex,
		addPoint(t) {
			const added = insertPathMark(path, t);
			if (!added) return;
			change({ ...path, marks: added.marks });
			setPathPointIndex(added.index);
		},
		removePoint: inner ? () => {
			change({ ...path, marks: pathMarks(path).filter((_, i) => i !== pathPointIndex - 1) });
			setPathPointIndex(null);
		} : null,
		setHeights: (points, options) => change(pathWithHeights(path, points), options),
		setHeight: (next) => change(picked ? pathWithHeights(path, heights.map((point) => point === picked ? { ...point, height: next } : point)) : liftPath(path, next - here)),
		setTiming: (timing, options) => change({ ...path, timing: timingIsFlat(timing) ? null : timing }, options),
		resetTiming: timingIsFlat(path.timing) ? null : () => change({ ...path, timing: null }),
		setSpeed: (speed) => change(pathAtSpeed(path, tlFrameCount, tlFps, speed)),
		giveUp: () => shotsDomain.finishGesture(true),
	} };
}
