import { useState, useEffect, useRef, useLayoutEffect } from "react";
import { usePlaybackFrameState, playbackFrame, registerPlaybackFrameApplier } from "../motion/playback-frame-store.js";
import { useCraneSelection } from "../motion/use-crane-selection.js";
import { advancePlayback } from "../domains/playback.js";
import { shotControls } from "../domains/shot-controls.js";
import { TIMELINE_FPS } from "../timeline-defaults.js";
import { shotAtFrame } from "../cuts.js";
import { createCameraBlock } from "../camera-block.js";
import { timelineOf } from "./edit-shots.js";
import { useRenderActivity } from "../use-render-activity.js";

function createShotOwner(editor) {
	const state = () => timelineOf(editor.scene());
	const read = () => state().shots;
	const edit = (id, args) => {
		editor.beginPointer();
		return editor.perform(id, args);
	};
	return { state, read, edit, run: editor.perform, beginGesture: editor.beginPointer, finishGesture: editor.finishPointer,
		changeLens: fovDeg => edit("shot.setLens", { fovDeg }) };
}

export function useTimeline(editor, scene) {
	const [owner] = useState(() => createShotOwner(editor));
	const cameraPreviewEndRef = useRef(null), manualCameraOverrideRef = useRef(false);
	const { shots, frameCount } = timelineOf(scene), tlFrameCount = frameCount || 240;
	const [tlPlaying, setTlPlaying] = useState(false);
	const [movePlaying, setMovePlaying] = useState(false);
	const [railDraw, setRailDraw] = useState(false);
	const [stoppedFrame, setStoppedFrame] = useState(playbackFrame);
	const frameCountRef = useRef(tlFrameCount), propFrameRef = useRef(stoppedFrame);
	// The length as it is now, also before the render that shows a timeline that just grew.
	const frame = usePlaybackFrameState({ getFrameCount: () => owner.state().frameCount || 240, setReactFrame: setStoppedFrame, shots });
	const tlFrame = tlPlaying ? playbackFrame() : stoppedFrame;
	const { activeShot, activeShotIdx } = frame;
	const activeCamera = createCameraBlock(activeShot?.camera);
	const [craneSelectedIndex, setCraneSelectedIndex] = useCraneSelection(activeShot?.id, activeCamera.craneHeight);
	const activeShotDuration = activeShot ? activeShot.endFrame - activeShot.startFrame + 1 : 0;
	const cameraRail = activeCamera.cameraRail;
	const setTlFrame = value => {
		manualCameraOverrideRef.current = false;
		frame.setTlFrame(value);
	};
	const renderActive = useRenderActivity(tlPlaying || movePlaying, { playing: tlPlaying, commit: frame.commitPlaybackFrame });
	useLayoutEffect(() => {
		frameCountRef.current = tlFrameCount;
		if (playbackFrame() >= tlFrameCount) frame.setTlFrame(tlFrameCount - 1);
		propFrameRef.current = playbackFrame();
	}, [tlFrameCount, tlFrame, frame]);
	useEffect(() => registerPlaybackFrameApplier(at => {
		propFrameRef.current = at;
		editor.view.poseAt(at);
	}), [editor]);
	const playback = { cameraPreviewEndRef, tlFrameRef: propFrameRef, frameCountRef, setTlFrame, setTlPlaying };
	const controls = shotControls({
		appContext: editor.app,
		notify: editor.notify, domain: owner,
		selectedShotId: () => shotAtFrame(owner.read(), playbackFrame())?.id,
		activeShot, activeCamera, cameraRail,
		setTlFrame: at => editor.view.setTlFrame(at), setMovePlaying, setCraneSelectedIndex,
		craneSelectedIndex, railDraw, setRailDraw, keepHandFraming: capture => capture(),
	});
	return {
		...playback, ...controls, cameraRail, activeCamera, activeShotDuration, activeShot, activeShotIdx,
		renderActive, shots, tlFrame, tlPlaying, playMode: tlPlaying, tlFrameCount, tlFps: TIMELINE_FPS, propFrameRef, railDraw, setRailDraw,
		movePlaying, setMovePlaying, craneSelectedIndex, setCraneSelectedIndex, manualCameraOverrideRef,
		shotsDomain: { ...owner, ...controls }, hasCameraKeys: shots.some(shot => shot.cameraKeys.length),
		cameraKeys: activeShot?.cameraKeys ?? [], stepFrame: delta => setTlFrame(f => f + delta),
		advanceFrame: (steps = 1) => advancePlayback(playback, steps),
	};
}
