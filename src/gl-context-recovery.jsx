// The stage's one path through a lost WebGL context (#1428). A GPU reset (sleep
// and wake, a driver restart, video-memory pressure from an export) kills the
// context and the stage goes black. preventDefault on webglcontextlost is the
// documented opt-in to the browser restoring it; until it does, the viewport
// says it is paused. On webglcontextrestored the Canvas is mounted again with
// a fresh renderer, so every GPU resource (prefiltered environment maps and
// render targets included, which three cannot refill in place) is built again
// from the scene, which lives in React state outside the Canvas and is never
// touched. If the browser has not restored it after GL_RESTORE_WAIT_MS, the
// notice offers a reload; the scene document autosaves (400 ms debounce, and
// flushed on pagehide, which a reload fires), so the project survives it.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useThree } from "@react-three/fiber";
import { reportGlLost } from "./crash-telemetry.js";
import { createGlRecovery } from "./gl-recovery-machine.js";
import { ko } from "./locale.js";

/** App state for one stage: the Canvas key (bumped to rebuild after a restore) and the notice status. */
export function useGlRecovery() {
	const [status, setStatus] = useState(null);
	const [epoch, setEpoch] = useState(0);
	const machine = useMemo(() => createGlRecovery({ onStatus: setStatus, onRestored: () => setEpoch((value) => value + 1) }), []);
	useEffect(() => {
		const onPageHide = () => machine.left();
		window.addEventListener("pagehide", onPageHide);
		return () => window.removeEventListener("pagehide", onPageHide);
	}, [machine]);
	return { status, epoch, machine };
}

/** Inside the Canvas: wires the renderer's canvas to the machine. */
export function ContextLossGuard({ recovery }) {
	const gl = useThree((state) => state.gl);
	const { machine } = recovery;
	useEffect(() => {
		const canvas = gl.domElement;
		const onLost = (event) => {
			event.preventDefault();
			reportGlLost("context_lost");
			machine.lost();
		};
		const onRestored = () => machine.restored();
		canvas.addEventListener("webglcontextlost", onLost);
		canvas.addEventListener("webglcontextrestored", onRestored);
		return () => {
			canvas.removeEventListener("webglcontextlost", onLost);
			canvas.removeEventListener("webglcontextrestored", onRestored);
		};
	}, [gl, machine]);
	return null;
}

/** The in-viewport note: "paused" while the browser restores, a reload offer once it is "stuck". */
export function GlRecoveryNotice({ recovery }) {
	const { status, machine } = recovery;
	const reloading = useRef(false);
	const reload = useCallback(() => {
		if (reloading.current) return;
		reloading.current = true;
		machine.reload();
	}, [machine]);
	if (!status) return null;
	if (status === "paused") {
		return (
			<div className="gl-lost-overlay paused" role="status" data-testid="gl-paused">
				<div className="gl-lost-card">
					<strong>{ko("3D view paused, restoring…", "3D 화면 일시 정지, 복구 중…", "3D 视图已暂停，正在恢复…")}</strong>
				</div>
			</div>
		);
	}
	return (
		<div className="gl-lost-overlay" role="alert" data-testid="gl-stuck">
			<div className="gl-lost-card">
				<strong>{ko("The 3D view did not come back", "3D 화면이 돌아오지 않았어요", "3D 视图没有恢复")}</strong>
				<p>{ko("Reload the studio to restart graphics. Your project is saved and opens again as it is.", "스튜디오를 새로 고쳐 그래픽을 다시 시작하세요. 프로젝트는 저장돼 있어 그대로 다시 열려요.", "重新加载工作室以重启图形。你的项目已保存，会原样重新打开。")}</p>
				<button type="button" onClick={reload}>{ko("Reload", "새로 고침", "重新加载")}</button>
			</div>
		</div>
	);
}
