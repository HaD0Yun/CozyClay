// The stage's one-time WebGL check. It runs in a mount effect, never in render:
// probing creates a throwaway canvas and a GL context. The result is cached for
// the page, so a remount does not probe again.
import { useEffect, useState } from "react";
import { reportGlLost } from "./crash-telemetry.js";

let cached = null;

function probe() {
	if (cached !== null) return cached;
	try {
		// three r187 draws with WebGL2 only. A browser with WebGL1 alone (or WebGL2
		// blocklisted) passed a "webgl" probe, then WebGLRenderer threw "Error creating
		// WebGL context" and the stage stayed blank with no card (#1428).
		const gl = document.createElement("canvas").getContext("webgl2");
		cached = Boolean(gl);
		// Hand the throwaway context back: browsers cap live contexts per page.
		gl?.getExtension("WEBGL_lose_context")?.loseContext();
	} catch {
		cached = false;
	}
	return cached;
}

/** False once the mount check found no WebGL; true before it runs and when WebGL works. */
export function useWebGlAvailable() {
	const [available, setAvailable] = useState(cached ?? true);
	useEffect(() => {
		if (typeof document === "undefined") return undefined;
		// A task after the first commit keeps the throwaway GL context off the
		// commit path; a StrictMode remount clears the first timer.
		const timer = setTimeout(() => {
			const ok = probe();
			setAvailable(ok);
			if (!ok) reportGlLost("unavailable");
		}, 0);
		return () => clearTimeout(timer);
	}, []);
	return available;
}
