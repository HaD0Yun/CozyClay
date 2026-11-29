// Wait for a character's rig before a command that compiles against it (#1430). A character's target token includes
// its rig (studio-app-binding.js), so a motion.compile admitted while the rig is still downloading is refused when the
// rig lands mid-job ("char-1 changed while the job was running"). cast.js reportRig marks a loaded rig on
// window.__cozyclayMcpRigReady and dispatches cozyclay:mcp-rig-ready; this waits for that mark.

/** Resolves true once `characterId`'s rig has loaded, or false after `timeoutMs` (the caller then runs anyway and the
 * command says what is wrong). `win` is the window (tests pass an EventTarget). */
export function whenRigReady(characterId, timeoutMs = 20_000, win = globalThis.window) {
	if (!win?.addEventListener) return Promise.resolve(false);
	if (win.__cozyclayMcpRigReady?.includes?.(characterId)) return Promise.resolve(true);
	return new Promise((resolve) => {
		const done = (ok) => { clearTimeout(timer); win.removeEventListener("cozyclay:mcp-rig-ready", heard); resolve(ok); };
		const heard = (event) => { if (event?.detail === characterId) done(true); };
		const timer = setTimeout(() => done(false), timeoutMs);
		win.addEventListener("cozyclay:mcp-rig-ready", heard);
	});
}
