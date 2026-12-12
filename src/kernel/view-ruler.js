import { ko } from "../locale.js";
import { setViewportTool, viewportTools } from "../viewport-tools.js";

// Use the system font for translated instructions. The GPU still draws both points,
// the line, and the measured distance in world space.
export function bindRuler(host) {
	let label;
	function remove() {
		label?.remove();
		label = null;
	}
	function points(count) {
		if (count == null || count >= 2) {
			remove();
			if (count == null && viewportTools().measure) setViewportTool("measure", false);
			return;
		}
		if (!label) {
			label = document.createElement("div");
			label.setAttribute("role", "status");
			Object.assign(label.style, {
				position: "absolute", top: "16%", left: "50%", transform: "translateX(-50%)",
				padding: "6px 10px", borderRadius: "6px", background: "#16191de6", color: "white",
				fontSize: "12px", pointerEvents: "none",
			});
			host.appendChild(label);
		}
		const message = count === 0
			? ko("Pick the first surface point", "표면에서 첫 번째 점 선택", "选择第一个表面点")
			: ko("Pick second point", "두 번째 점 선택", "选择第二个点");
		if (label.textContent !== message) label.textContent = message;
	}
	return { points, remove };
}
