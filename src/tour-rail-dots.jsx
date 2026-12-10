// The tour's refine step (studio-tour-steps.jsx) on the rail the visitor drew: the scene view glides to a raised view
// of the whole rail (it also leaves the shot camera, so no Esc is needed), and the dot to drag is marked on the
// viewport, so the visitor sees where the dots are and which one to take. The dots are the Studio's own crane handles
// (drawn by the kernel view, cc-view furniture/crane_marks.rs); this only finds them on screen.
import { createPortal } from "react-dom";
import { buildRail, railPoint } from "./kernel/page-math.js";
import { ko } from "./locale.js";
import { useScreenRect } from "./tour-screen.js";

/** The first shot with a rail: its rail curve and its crane dots in the world ({ x, y, z }), or null. */
function railDots(shell) {
	const shot = (shell?.shots ?? []).find((entry) => Array.isArray(entry.camera?.cameraRail) && entry.camera.cameraRail.length >= 2);
	const rail = shot ? buildRail(shot.camera.cameraRail) : null;
	if (!rail) return null;
	const marks = shot.camera.craneHeight?.points ?? [];
	const dots = marks.map((mark) => { const at = railPoint(rail, mark.t * rail.length); return { x: at.x, y: mark.height, z: at.z }; });
	return { rail, dots };
}

/** Glide the scene view to look down on the whole rail from in front of it, a little raised. */
export function aimAtRail(shell) {
	const found = railDots(shell);
	if (!found) return;
	const { points, length } = found.rail;
	const centre = points.reduce((sum, point) => ({ x: sum.x + point.x / points.length, z: sum.z + point.z / points.length }), { x: 0, z: 0 });
	const height = found.dots.length ? found.dots.reduce((sum, dot) => sum + dot.y, 0) / found.dots.length : 1.5;
	const back = Math.max(6, length * 1.1);
	shell?.aimEditor?.({ x: centre.x, y: height + Math.max(3, length * 0.45), z: centre.z + back }, { x: centre.x, y: height * 0.6, z: centre.z });
}

/** The middle dot of the rail, the one the cue marks. */
const middleDot = (shell) => { const dots = railDots(shell)?.dots ?? []; return dots.length ? [dots[Math.floor(dots.length / 2)]] : null; };

/** The mark on the dot to drag: a pulsing ring and a label beside it. It never takes the pointer. */
export function RailDotCue({ shell }) {
	const spot = useScreenRect(shell, middleDot);
	if (!spot) return null;
	return createPortal(
		<div className="tour-dot-cue" style={{ left: spot.left, top: spot.top }} aria-hidden="true">
			<i className="tour-dot-cue-ring" />
			<span className="tour-dot-cue-label">{ko("drag this dot", "이 점을 끌기", "拖动这个点")}</span>
		</div>,
		document.body,
	);
}
