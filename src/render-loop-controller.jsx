import { useEffect, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { createRenderScheduler, RENDER_ACTIVITY_EVENT, RENDER_DIRTY_EVENT } from "./render-scheduler.js";

export function RenderLoopController({ stageRef, active = false }) {
	const invalidate = useThree((state) => state.invalidate);
	const schedulerRef = useRef(null);
	useEffect(() => {
		const scheduler = createRenderScheduler({ invalidate });
		schedulerRef.current = scheduler;
		const onActivity = (event) => scheduler.setActive(event.detail, "activity-event");
		const onDirty = (event) => scheduler.wake(event.detail || "external");
		window.addEventListener(RENDER_ACTIVITY_EVENT, onActivity);
		window.addEventListener(RENDER_DIRTY_EVENT, onDirty);
		if (active) scheduler.setActive(true, "mount");
		const snapshot = scheduler.snapshot;
		if (typeof window !== "undefined") window.__cozyclayRenderStats = snapshot;
		if (stageRef.current) {
			stageRef.current.dataset.actualRenderLoop = "demand";
			stageRef.current.dataset.renderActivity = scheduler.active ? "active" : "idle";
		}
		return () => {
			window.removeEventListener(RENDER_ACTIVITY_EVENT, onActivity);
			window.removeEventListener(RENDER_DIRTY_EVENT, onDirty);
			scheduler.dispose();
			if (typeof window !== "undefined" && window.__cozyclayRenderStats === snapshot) delete window.__cozyclayRenderStats;
			schedulerRef.current = null;
		};
	}, [invalidate, stageRef]);
	useEffect(() => {
		schedulerRef.current?.setActive(active, "react-activity");
		if (stageRef.current) {
			stageRef.current.dataset.actualRenderLoop = "demand";
			stageRef.current.dataset.renderActivity = active ? "active" : "idle";
		}
	}, [active, stageRef]);
	useFrame(() => {
		const scheduler = schedulerRef.current;
		scheduler?.recordRender();
		if (stageRef.current) {
			stageRef.current.dataset.actualRenderLoop = "demand";
			stageRef.current.dataset.renderActivity = scheduler?.active ? "active" : "idle";
		}
	});
	return null;
}

