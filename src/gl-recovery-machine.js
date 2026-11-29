// The lost-context state machine behind gl-context-recovery.jsx (#1428), kept free
// of React and the DOM so node tests can drive it.
import { reportGlRecovery } from "./crash-telemetry.js";

export const GL_RESTORE_WAIT_MS = 4000;

/**
 * The lost → paused → (stuck) → restored machine, free of React and the DOM so
 * it can be tested. onStatus gets "paused", "stuck" or null; report gets the
 * closed outcome ("restored", "reloaded", "left") and the wait in ms.
 */
export function createGlRecovery({ onStatus, onRestored = () => {}, report = reportGlRecovery, now = () => Date.now(), setTimer = setTimeout, clearTimer = clearTimeout, waitMs = GL_RESTORE_WAIT_MS }) {
	let lostAt = null, timer = null;
	const settle = (outcome) => {
		if (lostAt === null) return false;
		if (timer !== null) clearTimer(timer);
		report(outcome, now() - lostAt);
		lostAt = null;
		timer = null;
		return true;
	};
	return {
		lost() {
			if (lostAt !== null) return;
			lostAt = now();
			onStatus("paused");
			timer = setTimer(() => { timer = null; onStatus("stuck"); }, waitMs);
		},
		restored() {
			if (!settle("restored")) return;
			onStatus(null);
			onRestored();
		},
		/** The notice's Reload: report first, then reload (pagehide flushes the scene save). */
		reload(reloadPage = () => globalThis.location?.reload()) {
			settle("reloaded");
			reloadPage();
		},
		/** The page went away while the stage was still lost. */
		left() { settle("left"); },
		isLost: () => lostAt !== null,
	};
}
