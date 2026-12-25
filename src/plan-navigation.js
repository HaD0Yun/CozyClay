import { useCallback, useEffect, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { applyPlanView, clampZoom, openingPlanView, pannedPlanView, planContentBounds, planFocusBoxes, roundZoom, zoomedPlanView } from "./plan-view.js";
import { createWheelGlide } from "./scene-node/wheel-glide.js";

// Where the Top-View looks and how far it reaches: a centre on the floor and
// a zoom, on the bindings of the Studio's other views. The left button stays
// the content's (pucks, strokes); the view lives on the other buttons, as in
// the editor camera (controls.jsx) and the matte painter (matte-editor.js):
//
//   middle-drag or right-drag    pan; also while a stroke is held, and the
//                                floor point under the pointer stays put, so
//                                the stroke carries on across the pan
//   Alt + left-drag              pan (the editor's Alt-drag is the view's too):
//                                the drag a touchpad without those buttons has
//   wheel                        zoom about the pointer
//   horizontal two-finger swipe  pan sideways, like the timeline's swipe
//   Home over the Top-View       back to the framing it opened with
//
// The layout keeps the zoom the wheel set. A framing the view chose itself
// (an opening, Home) is shown in the tag and not kept, so a long scene's
// framing is not the zoom the next small scene opens with.

const WHEEL_RATE = 1.0015;
const isTyping = (target) => target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement || !!target?.isContentEditable;

/**
 * Wire the view gestures onto the Top-View host. The live view rides on the
 * plan camera (`userData.planView`), which the renderer reads, so a gesture
 * and a stroke always see one camera. `open` is true while the Top-View is up
 * for a drawing (a rail, an object path, root waypoints): each time it comes
 * up, the view takes its opening framing. `onPlanZoom(zoom, kept)` reports the
 * zoom to show, and whether the layout keeps it. Returns `isPanMove(event)`:
 * true when a window pointermove belongs to a pan, so the board's own drags
 * skip it.
 */
export function usePlanNavigation({ hostRef, planCamRef, planZoom = 1, onPlanZoom, content, open }) {
	const invalidate = useThree((three) => three.invalidate);
	const view = useRef({ x: 0, z: 0, zoom: clampZoom(planZoom) });
	// The zoom the layout keeps (the wheel's): a prop equal to it is this view's echo.
	const keptZoom = useRef(planZoom);
	const home = useRef(null);
	const pan = useRef(null);
	const settling = useRef(0); // frames until the opening framing is final: on a reload the camera and the set take their places after it
	const latest = useRef({});
	const wheel = useRef(null); // { glide, u, v }: the zoom still to come, in powers of e, and the pane point it is about
	// Declared first, so the effects below read this render's callbacks.
	useEffect(() => {
		latest.current = { onPlanZoom, invalidate, content };
	});
	const contentBounds = () => {
		const board = latest.current.content?.();
		if (!board) return null;
		const points = [...board.targets.filter((entry) => !entry.objectId), ...(board.waypoints ?? []), ...(board.track ?? []), ...(board.travel ?? []), ...(board.rail ?? []), ...(board.objects ?? []).flatMap((object) => object.path?.points ?? [])];
		const boxes = board.targets.filter((entry) => entry.footprint).map((entry) => ({ x: entry.x, z: entry.z, yaw: entry.yaw, ...entry.footprint }));
		return planContentBounds({ points, boxes: planFocusBoxes(points, boxes) });
	};

	const aspectOf = (host) => {
		const rect = host.getBoundingClientRect();
		return rect.width > 1 && rect.height > 1 ? rect.width / rect.height : 1;
	};
	// `zoom` says what a changed zoom is: "kept" (the wheel's, the layout keeps it) or "shown" (a framing's).
	const publish = (next, zoom) => {
		const host = hostRef.current;
		view.current = next;
		const camera = planCamRef.current;
		if (camera && host) {
			camera.userData.planView = next;
			applyPlanView(camera, next, aspectOf(host));
		}
		if (zoom) {
			const stored = roundZoom(next.zoom);
			if (zoom === "kept") keptZoom.current = stored;
			latest.current.onPlanZoom?.(stored, zoom === "kept");
		}
		latest.current.invalidate?.();
	};

	/** While the plan alone moves, the renderer draws the plan alone (dualview.jsx); the frame after it draws everything. */
	const setMoving = (moving) => {
		if (planCamRef.current) planCamRef.current.userData.moving = moving;
		latest.current.invalidate?.();
	};
	// Before the marks measure the board (plan-marks.jsx), so they are the size of this frame's view.
	useFrame((_, delta) => {
		const host = hostRef.current, turn = wheel.current;
		if (host && settling.current > 0) {
			if (pan.current || turn?.glide.moving() || view.current !== home.current) settling.current = 0;
			else if (--settling.current === 0) {
				home.current = openingView(host);
				publish(home.current, "shown");
			} else latest.current.invalidate?.();
		}
		if (!host || !turn?.glide.moving()) return;
		const factor = Math.exp(turn.glide.step(delta)), before = view.current.zoom;
		publish(host.classList.contains("plan") ? zoomedPlanView(view.current, factor, turn.u, turn.v, aspectOf(host)) : { ...view.current, zoom: clampZoom(before * factor) });
		if (view.current.zoom === before) turn.glide.stop();
		if (turn.glide.moving()) { setMoving(true); return; }
		publish(view.current, "kept");
		setMoving(!!pan.current);
	}, -1);

	// A zoom set elsewhere (a restored layout) is the view's zoom too.
	useEffect(() => {
		if (planZoom !== keptZoom.current) {
			keptZoom.current = planZoom;
			publish({ ...view.current, zoom: clampZoom(planZoom) }, "kept");
		} else if (planCamRef.current) planCamRef.current.userData.planView = view.current;
	}, [planZoom]); // eslint-disable-line react-hooks/exhaustive-deps

	// Each time the Top-View comes up for a drawing it frames what matters; Home returns there.
	function openingView(host) { return openingPlanView(contentBounds(), aspectOf(host), keptZoom.current); }
	useEffect(() => {
		const host = hostRef.current;
		if (!open || !host) return;
		home.current = openingView(host);
		publish(home.current, "shown");
		settling.current = 6;
	}, [open]); // eslint-disable-line react-hooks/exhaustive-deps

	useEffect(() => {
		const host = hostRef.current;
		if (!host) return undefined;
		const isPlan = () => host.classList.contains("plan");
		let hovered = false;
		// A left press that began on the board (a stroke, a puck): only then is a second button its chord.
		// A fly or a pan of the editor camera holds the same buttons over the main view and is not the board's.
		let stroke = false;
		const onDown = (event) => {
			if (!isPlan()) return;
			stroke = event.button === 0 && !event.altKey;
			if (stroke || event.button > 2) return;
			event.preventDefault();
			event.stopPropagation();
			pan.current = { x: event.clientX, y: event.clientY };
			host.style.cursor = "grabbing";
		};
		const onMove = (event) => {
			// A middle or right button held during a left stroke is a pan too.
			const chord = stroke && (event.buttons & 6) !== 0 && isPlan();
			if (pan.current?.chord && !chord) {
				// The chord's button lifted while the stroke's left button stays down.
				pan.current = null;
				return;
			}
			if (!pan.current && !chord) return;
			if (!pan.current) pan.current = { x: event.clientX, y: event.clientY, chord: true };
			const dx = event.clientX - pan.current.x, dy = event.clientY - pan.current.y;
			pan.current.x = event.clientX;
			pan.current.y = event.clientY;
			if (dx || dy) { setMoving(!chord); publish(pannedPlanView(view.current, dx, dy, host.getBoundingClientRect().height)); }
		};
		const endPan = () => {
			stroke = false;
			if (!pan.current) return;
			pan.current = null;
			setMoving(false);
			host.style.cursor = "";
		};
		const onWheel = (event) => {
			event.preventDefault();
			hovered = true;
			const rect = host.getBoundingClientRect();
			if (Math.abs(event.deltaX) > Math.abs(event.deltaY)) {
				if (isPlan()) publish(pannedPlanView(view.current, -event.deltaX, 0, rect.height));
				return;
			}
			const u = rect.width > 1 ? ((event.clientX - rect.left) / rect.width) * 2 - 1 : 0;
			const v = rect.height > 1 ? ((event.clientY - rect.top) / rect.height) * 2 - 1 : 0;
			wheel.current ??= { glide: createWheelGlide(0.001) };
			Object.assign(wheel.current, { u, v }).glide.push(Math.log(WHEEL_RATE) * -event.deltaY);
			latest.current.invalidate?.();
		};
		const onKey = (event) => {
			// In a text field Home is the caret's, wherever the pointer rests.
			if (event.code !== "Home" || isTyping(event.target) || !hovered || !isPlan() || host.classList.contains("collapsed")) return;
			// Capture phase: the same press must not also frame the editor camera.
			event.preventDefault();
			event.stopPropagation();
			publish(home.current ?? openingView(host), "shown");
		};
		const onEnter = () => { hovered = true; };
		const onLeave = () => { hovered = false; };
		const onMenu = (event) => { if (isPlan()) event.preventDefault(); };
		host.addEventListener("pointerdown", onDown, true);
		host.addEventListener("pointerenter", onEnter);
		host.addEventListener("pointerleave", onLeave);
		host.addEventListener("contextmenu", onMenu);
		host.addEventListener("wheel", onWheel, { passive: false });
		window.addEventListener("pointermove", onMove, true);
		window.addEventListener("pointerup", endPan, true);
		window.addEventListener("pointercancel", endPan, true);
		window.addEventListener("blur", endPan);
		window.addEventListener("keydown", onKey, true);
		return () => {
			host.removeEventListener("pointerdown", onDown, true);
			host.removeEventListener("pointerenter", onEnter);
			host.removeEventListener("pointerleave", onLeave);
			host.removeEventListener("contextmenu", onMenu);
			host.removeEventListener("wheel", onWheel);
			window.removeEventListener("pointermove", onMove, true);
			window.removeEventListener("pointerup", endPan, true);
			window.removeEventListener("pointercancel", endPan, true);
			window.removeEventListener("blur", endPan);
			window.removeEventListener("keydown", onKey, true);
			pan.current = null;
			wheel.current?.glide.stop();
			setMoving(false);
		};
	}, [hostRef, planCamRef]); // eslint-disable-line react-hooks/exhaustive-deps

	return useCallback((event) => !!pan.current || ((event.buttons & 6) !== 0 && !!hostRef.current?.classList.contains("plan")), [hostRef]);
}
