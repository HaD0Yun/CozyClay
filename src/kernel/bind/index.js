// The page's bind slots (native/kernel/PORT-BIND.md): what drives the kernel viewport from the page besides the
// pointer (view-canvas.js, view-events.js). One module per lane; each exports install(ctx) and answers a function
// that undoes it (or null). ctx = { call(method, params) -> Promise of the answer, view: the session's name,
// appContext: the page's context }. The kernel viewport (view-shadow.js, lane bind-input) calls installAll once the
// session is open.
import * as camera from "./camera.js";
import * as exporter from "./export.js";
import * as panels from "./panels.js";
import * as overlays from "./overlays.js";
import * as playback from "./playback.js";

export const SLOTS = { playback, camera, export: exporter, panels, overlays };

export function installAll(ctx) {
	const undo = Object.values(SLOTS).map((slot) => slot.install(ctx)).filter(Boolean);
	return () => { for (const u of undo) u(); };
}
