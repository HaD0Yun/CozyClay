// The stage's one path through a lost graphics device (#1428). A GPU reset (sleep and wake, a driver restart,
// video-memory pressure from an export) takes the viewport's WebGPU device away and the stage stops drawing. The
// viewport (src/kernel/view-shadow.js) sees the loss (the module's `gpu_lost`), says it here and opens a new device;
// until it has one, the viewport says it is paused. If the device has not come back after the wait the module names
// (stage.rs GL_RESTORE_WAIT_MS), the notice offers a reload; the scene document autosaves (400 ms debounce, and
// flushed on pagehide, which a reload fires), so the project survives it. The lost -> paused -> stuck -> restored
// machine is the viewport module's (crate cc-viewport, stage.rs `Recovery`); this file keeps the page's timer, its
// telemetry and the notice's markup.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { reportGlLost, reportGlRecovery } from "./crash-telemetry.js";
import { recoveryStep } from "./kernel/stage-kernel.js";
import { ko } from "./locale.js";

const VIEW = "main";

/** App state for one stage: the notice status and the machine the viewport tells (`lost()`, `restored()`). */
export function useGlRecovery() {
	const [status, setStatus] = useState(null);
	const machine = useMemo(() => {
		let timer = null;
		const apply = (step) => {
			if (!step) return;
			if (step.report) {
				if (timer !== null) clearTimeout(timer);
				timer = null;
				reportGlRecovery(step.report.outcome, step.report.waitMs);
			}
			if ("status" in step) setStatus(step.status);
			if (step.waitMs) timer = setTimeout(() => { timer = null; apply(recoveryStep(VIEW, "stuck")); }, step.waitMs);
		};
		return {
			lost() { reportGlLost("context_lost"); apply(recoveryStep(VIEW, "lost")); },
			restored() { apply(recoveryStep(VIEW, "restored")); },
			/** The notice's Reload: report first, then reload (pagehide flushes the scene save). */
			reload(reloadPage = () => globalThis.location?.reload()) { apply(recoveryStep(VIEW, "reload")); reloadPage(); },
			/** The page went away while the stage was still lost. */
			left() { apply(recoveryStep(VIEW, "left")); },
			isLost: () => Boolean(recoveryStep(VIEW, "state")?.lost),
		};
	}, []);
	useEffect(() => {
		const onPageHide = () => machine.left();
		window.addEventListener("pagehide", onPageHide);
		return () => window.removeEventListener("pagehide", onPageHide);
	}, [machine]);
	return { status, machine };
}

/** The in-viewport note: "paused" while the device comes back, a reload offer once it is "stuck". */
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
