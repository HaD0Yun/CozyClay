// What an agent or MCP client is told when it calls a command only the Studio UI may run (command-bus.js exposure).
// The action index hides ui-only commands (studio-agent-context.js), so a model that calls one guessed its name;
// "available only from the Studio UI" alone left it nothing to do next (#1426: shot.placeCamera, shot.clearKeys,
// shot.setCamera, shot.addKey, objects.replace, cast.replace, character.applyWalk ... were refused hundreds of times).
// Each hint names the agent-callable way to the same result.

const FRAME_EXACT = 'frame_shot (run_action "shot.frame") with subjectIds and framing.exact { position, lookAt, focalMm }';
const KEYS = 'patch_elements on the shot (target { kind: "shot", id }, set { cameraKeys: [...] }); [] clears them';
const HINTS = Object.freeze({
	'shot.placeCamera': `To place the camera, use ${FRAME_EXACT}, or framing.intent { size, view, level, side } to let the Studio measure it.`,
	'shot.setCamera': `To move a shot's camera, use ${FRAME_EXACT} (with shotId; keyAtFrame adds a key instead of reframing the held shot).`,
	'shot.captureCamera': `To store a framing in a shot, use ${FRAME_EXACT} with shotId.`,
	'shot.setLens': 'To change the lens, send frame_shot (run_action "shot.frame") again with framing.intent.focalMm or framing.exact.focalMm.',
	'shot.addKey': 'To add a camera key, use frame_shot (run_action "shot.frame") with shotId and keyAtFrame.',
	'shot.recordKeys': `To write camera keys, use ${KEYS}.`,
	'shot.moveKey': `To retime a camera key, use ${KEYS}, or frame_shot with keyAtFrame at the new frame.`,
	'shot.removeKey': `To remove a camera key, use ${KEYS}.`,
	'shot.clearKeys': `To clear a shot's camera keys, use ${KEYS}.`,
	'shot.replace': 'To change shots, use run_action shot.create, shot.setRange or shot.remove, one shot at a time.',
	'shot.setReview': 'Shot review marks are the user\'s; leave them to the Studio UI.',
	'objects.replace': 'To change objects, use arrange_objects (create, update, remove, group ops) or patch_elements.',
	'cast.replace': 'To change the cast, use arrange_characters (create, update, remove ops) or patch_elements.',
	'cast.setLayer': 'To change a character, use arrange_characters update or patch_elements on the character.',
	'character.applyWalk': 'To lay a root path, use run_action character.addWaypoint once per pin ({ characterId, position: { x, z }, frame }), or motion.compile for a walk.',
	'cast.savePose': 'To pose a character, use run_action character.setPose { characterId, pose }.',
	'cast.removePose': 'The pose library is the user\'s; leave it to the Studio UI.',
});

/** The refusal message for an agent/MCP call of ui-only command `id`. */
export function uiOnlyRefusal(id) {
	const hint = HINTS[id] ?? 'inspect_studio scope "actions" lists every command run_action can call.';
	return `${id} is a Studio UI control; agents and MCP clients cannot call it. ${hint}`;
}
