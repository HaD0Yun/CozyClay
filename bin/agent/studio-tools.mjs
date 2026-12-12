import { validateStudioCommand, validateStudioIdentity, STUDIO_TOOL_SCHEMAS, STUDIO_TOOLS, StudioProtocolError } from "../../src/studio-agent-protocol.js";
import { MAX_COMMAND_TIMEOUT_MS } from "../../mcp/live-hub.mjs";
import { createRebaser } from "./studio-rebase.mjs";
import { withActionLook } from "./action-look.mjs";
import { splitPatchByDomain } from "./patch-domains.mjs";
import { waitWhileNotReady } from "./wait-not-ready.mjs";

const STUDIO_TOOL_RECEIPT_NOTE = ` The result may be a receipt with status "partial": ops[].droppedPaths names exactly which authored path each op refused, and delta[].after carries the value actually landed for that target -- quote both the requested and the landed value when you report this, never say only that some paths were not applied. The sidecar re-sends a command once, by itself, when the scene revision moved but every target is unchanged, when it moved right after your own edit with nothing else changed, or when the editor was briefly mid-gesture; such a receipt carries autoRebased: true and an AUTO_REBASED warning -- mention it. A STALE_SCENE error that still reaches you lists what changed (ids and fields) and the admission is already refreshed: adapt the operation to that and resubmit it; call inspect_studio again only for ids the list does not cover; it is not a permanent failure. A TARGET_BUSY error means the user is mid-gesture; do not loop on it.`; // a NOT_READY_WAITED warning says itself what the sidecar waited for (wait-not-ready.mjs)
const STUDIO_INSPECT_NOTE = ' The per-turn context holds entityIndex, actionIndex and relations (read again with scope "relations"). Scope "document" reads authored state and its set schemas; a take answers its specId, its spec only for a character named in ids; kinds that do not fit one read are listed in omitted. Legacy scene/shot/motion/selection scopes are document projections. Scope "entities" reads entity rows. Both narrow by ids, query, select (kinds; a renderer, e.g. light), under (a group\'s parts), near (box gap to id, nearest first), box, inView (seen by the Studio camera) and since (changed after that revision, with removedIds); fields keeps only those keys (no set schemas then). Pass nextCursor as cursor for the next page; on STALE_CURSOR restart without it. Scope "catalogue" lists placeable kinds and patchable paths, and made: cards of objects made before in any scene, newest first (query keeps those whose name and note hold every word; limit; madeLeftOut counts the rest); the context\'s assets rows of type made are the newest (madeOmitted counts the cards they leave out). object.add { kind: <card id>, placement } places a copy.';
// Each primitive's box at scale 1, [x, y, z] m: the library's footprint width, height, footprint depth (src/scene-objects.js
// OBJECT_LIBRARY; the sidecar does not load that module, test/bus/verify-size-answers.mjs holds the two equal).
const PRIMITIVE_BOX_M = { cube: [1, 1, 1], sphere: [1, 1, 1], capsule: [0.7, 1.4, 0.7], cylinder: [1, 1, 1], cone: [1, 1, 1], plane: [2, 0, 2] };
// What src/receipt-sizes.js adds to a receipt, as it does it: the listing rule, the number, and what happens without room.
const OBJECT_SIZE_NOTE = ` At scale 1 a primitive's box is [x, y, z] m: ${Object.entries(PRIMITIVE_BOX_M).map(([kind, box]) => `${kind} [${box.join(", ")}]`).join(", ")}; scale multiplies each axis. In an agent turn or task, a "completed" receipt (kind mutation, job or document; no nextHost) states in output.sizeM, for each object whose id the scene did not have before the command or whose size changed, [x, y, z] m: footprint width, height and footprint depth, each times its scale, the same however it is turned. When the 8 KiB receipt cannot hold them all, a SIZES_TRUNCATED warning counts those left out. A "partial" receipt in its place has no output: a SIZES_INLINE warning carries them, or SIZES_OMITTED their count. A receipt with no room for that warning states no size.`;
const OBJECT_TOOLS = new Set(["arrange_objects", "patch_elements", "run_action"]);
const STUDIO_MUTATION_TOOLS = new Set(["operate_studio", "arrange_objects", "arrange_characters", "patch_elements", "frame_shot", "verify_result", "undo_edit", "run_action"]);
// run_action's confirmationToken only the trusted UI can mint (src/command-bus.js confirm), so the model's copy of the schema leaves it out.
const modelSchema = name => (name === "run_action" ? { ...STUDIO_TOOL_SCHEMAS[name], properties: Object.fromEntries(Object.entries(STUDIO_TOOL_SCHEMAS[name].properties).filter(([key]) => key !== "confirmationToken")) } : STUDIO_TOOL_SCHEMAS[name]);
const GUIDANCE = {
	verify_result: " Pass exactly one of receiptId or targets (not both). An earlier receipt stays verifiable after later edits: it answers stale: true with evidenceRevision (the revision that receipt describes) beside revision (the current one), and a requested frame is captured from the current scene; report the evidence as stale, never as current.",
	frame_shot: " On an empty timeline call frame_shot directly for one full-length shot. For full figures filling the frame use medium-wide shot (about 66% height). For a wider view with room for travel use wide shot (about 41%). For cuts, call it once per range { startFrame, endFrameExclusive } in free time. Neither needs shot.create, seeking or shot.setRange. Make independent cuts in the same message. For over-the-shoulder cuts, use subjectIds for the actor beyond the foreground shoulder and framing: { overShoulderOf: foregroundId }. Swap the actors for the reverse angle. The edge check measures whole bodies. For intentional crops, check that all requested features stay visible. A direct call attaches look: framing measurements and a contact sheet for checks.shotRange. This checks the cut. Scripts get the receipt only. Use verify_result for the whole sequence.",
	inspect_studio: `${STUDIO_INSPECT_NOTE} Scope "actions" lists run_action's actions and their availability; with ids, their input schemas.`,
	run_action: " Run one editor action by id (actionIndex in the context lists them) with args matching its input schema; inspect_studio scope \"actions\" with ids reads it, and a turn's first refusal of an action's args carries it unless the turn has read it. A mutating action answers with a receipt (action, summary, delta) that undo_edit reverts; a job action answers status \"started\", or \"completed\" with its output when it runs to its end. A document action (scenes, the project file) answers status \"completed\" and is not undoable; when it opens another scene, its host names that scene and later commands are admitted there.",
	patch_elements: " Ops of several target kinds run as one command per kind, each with its own receipt and undo entry; the answer then has splitByDomain: true and commands[] { kind, opIndices, receipt | error }.",
};

// Every standalone command describes its own receipt. When the agent sees the
// whole catalogue, put the shared rules in one place beside the action index.
function schema(name, bundled) {
	const receipts = bundled ? name === "inspect_studio" : STUDIO_MUTATION_TOOLS.has(name);
	const sizes = bundled ? name === "arrange_objects" : OBJECT_TOOLS.has(name);
	const notes = [
		"Studio " + name.replaceAll("_", " ") + " command.",
		GUIDANCE[name] ?? "",
		receipts && bundled ? " Receipt rules for all Studio commands." : "",
		receipts ? STUDIO_TOOL_RECEIPT_NOTE : "",
		sizes ? OBJECT_SIZE_NOTE : "",
	];
	return { type: "function", name, description: notes.join(""), parameters: modelSchema(name) };
}


export function createStudioTools({ liveHub, workspaceHandle, session, resolveImage, bundled = false } = {}) {
  if (!liveHub?.command || !workspaceHandle) throw new StudioProtocolError("LIVE_HUB_UNAVAILABLE", "An exact Studio workspace is required.");
  const mutationNames = STUDIO_MUTATION_TOOLS;
  // The turn's command index (the context's actionIndex, from the editor's own
  // registry) carries each action's declarations: `timeoutMs` is the hub
  // deadline it runs under, which the hub bounds by MAX_COMMAND_TIMEOUT_MS.
  const declared = new Map((session?.actionIndex ?? []).map(row => [row.id, row]));
  // What the agent last saw per entity: the basis for deciding that a stale
  // revision left its targets untouched (studio-rebase.mjs).
  const rebaser = createRebaser({ session, liveHub, workspaceHandle, mutationNames, attempt: (name, args, scratch) => attempt(name, args, scratch) });
  // One admission attempt. `scratch` carries what the recovery path needs from
  // a refusal: the revision it was admitted at and the context re-read for it.
  // scratch.callId: the model's tool call this command belongs to (a script's nested commands share the script's)
  const attempt = async (name, args, scratch = {}) => {
    const command = validateStudioCommand({ name, args });
    const action = name === "run_action" ? declared.get(command.args.action) : undefined;
    const payload = mutationNames.has(name) && session?.admission
      ? { name, args: command.args, commandId: session.admission.commandId(), host: session.admission.host, expectedRevision: session.admission.revision, ...(session.admission.turnId ? { turnId: session.admission.turnId } : {}), ...(session.admission.taskId ? { taskId: session.admission.taskId } : {}), ...(typeof scratch.callId === "string" && scratch.callId ? { callId: scratch.callId } : {}) }
      : command.args;
    Object.assign(scratch, { refusedRevision: payload.expectedRevision });
    let result;
    try {
      // A motion check samples the whole take in the editor, minutes on a long
      // take, so it waits under the hub ceiling rather than the Studio default.
      const timeoutMs = name === "run_action" ? (action?.timeoutMs === undefined ? undefined : Math.min(MAX_COMMAND_TIMEOUT_MS, action.timeoutMs))
        : name === "verify_result" && command.args.checks.includes("motion") ? MAX_COMMAND_TIMEOUT_MS : undefined;
      result = await (timeoutMs === undefined ? liveHub.command(name, payload, workspaceHandle) : liveHub.command(name, payload, workspaceHandle, { timeoutMs }));
    } catch (error) {
      // A STALE_SCENE re-admits whichever family met it, so the retry the
      // model is told to make is admitted at the live revision.
      // A refresh that fails (the editor went away) keeps the error that happened, not the refresh's.
      if (session?.admission && (error?.code === "STALE_SCENE" || (mutationNames.has(name) && error?.code === "UNCERTAIN_APPLY"))) scratch.fresh = await session.admission.refresh().catch(() => null);
      throw error;
    }
    if (result?.ok === false) {
      // Rejection receipts carry code/message at the top level, not under `error`;
      // the receipt itself holds phase, recovery and target evidence the model needs.
      const code = result.code ?? result.error?.code;
      const message = result.message ?? result.error?.message ?? "Studio command failed";
      if (session?.admission && (code === "STALE_SCENE" || result.mutated === true)) scratch.fresh = await session.admission.refresh();
      throw Object.assign(new Error(message), { code, receipt: result });
    }
    // A scene action that opened another scene answers the new host; later
    // commands in this turn are admitted there, never in another workspace.
    if (name === "run_action" && result?.host && session?.admission && result.host.workspaceId === session.admission.host.workspaceId) {
      session.admission.host = validateStudioIdentity(result.host);
    }
    // An inspect reports the live revision at its top level (older editors embedded a context).
    if (name === "inspect_studio") rebaser.afterInspect(result);
    if (mutationNames.has(name) && session?.admission) {
      if (Number.isSafeInteger(result?.revision?.after)) session.admission.revision = result.revision.after; else await session.admission.refresh();
      await rebaser.observeOwnEdit(result);
    }
    return result;
  };
	const availableTools = STUDIO_TOOLS;
	// A patch_elements across domains runs as one command per domain (patch-domains.mjs); a target still loading is waited for (wait-not-ready.mjs).
	const run = splitPatchByDomain(waitWhileNotReady(rebaser.run, { signal: session?.signal, ...(session?.sleep ? { sleep: session.sleep } : {}) }));
	// An action that declares a look answers with that picture of what it changed attached (action-look.mjs).
	const lookOf = id => (typeof id === "string" ? declared.get(id)?.look ?? null : null);
	// The first refusal of an action's arguments in this turn carries the action's input schema, read from the editor's own
	// declaration; not for an action whose declaration this turn already read (inspect_studio scope "actions" with ids).
	const schemaSent = new Set();
	const withSchema = async (args, error) => {
		const id = args?.action;
		if (error?.code !== "INVALID_ARGUMENT" || typeof id !== "string" || schemaSent.has(id) || !declared.has(id)) return error;
		schemaSent.add(id);
		try {
			const input = (await liveHub.command("inspect_studio", { scope: "actions", ids: [id] }, workspaceHandle))?.actions?.find(row => row?.id === id)?.input;
			if (input && typeof input === "object") error.schema = input;
		} catch { /* the refusal stands without it */ }
		return error;
	};
	const tools = availableTools.map(name => ({ ...schema(name, bundled), handler: async (args, call = {}) => {
		let result;
		try { result = await run(name, args, call.callId ?? call.toolCallId); } catch (error) { throw name === "run_action" ? await withSchema(args, error) : error; }
		if (name === "inspect_studio" && args?.scope === "actions" && Array.isArray(args.ids)) for (const row of result?.actions ?? []) if (row?.input) schemaSent.add(row.id);
		return withActionLook(name, args, call, result, { invoke: rebaser.run, resolveImage: tools.resolveImage, lookOf });
	} }));
  tools.resolveImage = async (imageId, correlation = {}) => {
    if (typeof resolveImage !== "function") return { visualStatus: "unavailable", reason: "image resolver unavailable" };
    try {
      const result = await resolveImage(imageId, correlation);
      if (!result?.dataUrl?.startsWith("data:image/")) return { visualStatus: "unavailable", reason: "editor did not provide image bytes" };
      return { visualStatus: "attached", dataUrl: result.dataUrl, imageId, revision: result.revision ?? null, receiptId: result.receiptId ?? correlation.receiptId ?? null };
    } catch { return { visualStatus: "unavailable", reason: "image attachment failed", imageId }; }
  };
  tools.internal = { invoke: run };
  return tools;
}
