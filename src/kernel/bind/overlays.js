// Bind slot "overlays" (index.js, native/kernel/PORT-BIND.md). Owner: lane page-overlays.
// The page's overlays of the active character's motion, drawn by the kernel viewport (cc-view page/overlays.rs): the
// onion-skin ghosts (view-ghosts.js setting: the View menu's Ghosts group, view.setGhosts), the physics overlay
// (physics-overlay-settings.js: the motion controls' Physics box, motion.physicsOverlay), the agent's draft ghost
// (view-ghosts.js draft switch, agent-progress.js latestDraft) and the active character (cast.js activeChar). Once per drawn
// frame of the page, what changed goes to the session as one `view.event` of type `overlays`; a shown draft moves on
// its own clock (draftGhostState, studio-kernel.js, at Date.now()), so while one shows the page's clock goes too, at the take's rate.
import { draftGhostShown, ghostSettings } from "../../view-ghosts.js";
import { physicsOverlaySettings } from "../../physics-overlay-settings.js";
import { draftLabel } from "../../qa-label.js";
import { draftGhostState } from "../studio-kernel.js";
import { latestDraft } from "../../agent-progress.js";

const numbers = a => (a == null ? a : Array.from(a));
const takes = new WeakMap();
/** A compiled take v3 as numbers (its typed arrays as arrays), once per take. */
function takeJson(take) {
	if (!take || typeof take !== "object") return null;
	if (!takes.has(take)) {
		const objects = Object.fromEntries(Object.entries(take.objects ?? {}).map(([id, t]) => [id, { pos: numbers(t?.pos), quat: numbers(t?.quat), vis: numbers(t?.vis) }]));
		takes.set(take, { schema: take.schema, rig: take.rig, bones: take.bones, frameCount: take.frameCount, fps: take.fps, rot: numbers(take.rot), hips: numbers(take.hips), objects, scale: take.scale ?? undefined });
	}
	return takes.get(take);
}

/** The draft as the session reads it (draft_ghost.rs and overlays.rs): its clock, state fields, label and take. */
const draftJson = draft => ({ characterId: draft.characterId, at: draft.at, n: draft.n, installed: draft.installed, ended: draft.ended, qa: draft.qa, label: draftLabel(draft), take: takeJson(draft.take) });

/** ctx = { call(method, params) -> Promise, view, appContext } (index.js). Answers the uninstall. */
export function install(ctx) {
	if (!ctx?.call || typeof globalThis.requestAnimationFrame !== "function") return null;
	const record = globalThis.__cozyclayKernelOverlays = { sent: 0, error: null };
	let stopped = false, id = null, busy = false;
	const sent = { ghosts: undefined, physics: undefined, shown: undefined, active: undefined, draft: undefined, frame: undefined };
	const step = async () => {
		if (stopped) return;
		id = globalThis.requestAnimationFrame(step);
		if (busy) return;
		const event = { type: "overlays" };
		const ghosts = ghostSettings(), physics = physicsOverlaySettings(), shown = draftGhostShown();
		const active = globalThis.__cozyclay?.activeChar?.id ?? null, draft = latestDraft();
		if (ghosts !== sent.ghosts) event.ghosts = { ...ghosts };
		if (physics !== sent.physics) event.physics = { ...physics };
		if (shown !== sent.shown) event.draftShown = shown;
		if (active !== sent.active) event.active = active;
		if (draft !== sent.draft) event.draft = draft ? draftJson(draft) : null;
		// a shown draft: the page's clock, when the draft's frame or fade moved (draftGhostState, draft_ghost.rs)
		const now = Date.now(), state = draft && shown ? draftGhostState(draft, now) : null;
		const frame = state?.shown ? `${state.frame}|${state.opacity}` : null;
		if ("draft" in event || frame !== sent.frame || (frame === null && sent.frame !== null)) event.now = now;
		if (Object.keys(event).length === 1) return;
		busy = true;
		try {
			await ctx.call("view.event", { view: ctx.view, events: [event] });
			Object.assign(sent, { ghosts, physics, shown, active, draft, frame });
			record.sent += 1;
			void globalThis.__cozyclayKernelView?.paint?.();
		} catch (error) {
			record.error = String(error?.message ?? error);
		} finally {
			busy = false;
		}
	};
	id = globalThis.requestAnimationFrame(step);
	return () => {
		stopped = true;
		if (id != null) globalThis.cancelAnimationFrame?.(id);
	};
}
