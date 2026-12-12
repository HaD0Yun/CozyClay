import { Type } from "typebox";

const MOTION_PARAMETERS = Type.Object({
	scene: Type.Optional(Type.Object({
		frames: Type.Number(),
		characters: Type.Array(Type.Object({ id: Type.String(), at: Type.Array(Type.Number()), heading: Type.Number() })),
		props: Type.Optional(Type.Array(Type.Object({ id: Type.String(), size: Type.Optional(Type.Array(Type.Number())), line: Type.Optional(Type.Object({ length: Type.Number(), thick: Type.Number() })), at: Type.Array(Type.Number()), turn: Type.Optional(Type.Number()), moves: Type.Optional(Type.Boolean()), shape: Type.Optional(Type.String()) }))),
	}, { description: "The scene: in the first call, then only when it changes." })),
	spec: Type.Optional(Type.Record(Type.String(), Type.Array(Type.Any()), { description: "The motion spec: { <characterId or propId>: [[frame, verb, options], ...] }. It replaces the kept spec whole. In pose, nod counts full cycles within over frames. For conversational nods allow about 12 frames per cycle unless the user asks for another pace." })),
	look: Type.Optional(Type.Object({
		frames: Type.Optional(Type.Array(Type.Number())), view: Type.Optional(Type.String()), focus: Type.Optional(Type.Union([Type.String(), Type.Object({ joint: Type.String(), of: Type.String() })])), props: Type.Optional(Type.String()),
	}, { description: "Other frames (at most 12), another view (three, side, front, top), a close framing on one id or joint ({ joint, of }), props \"outline\" for props as edges, in place of the default sheet." })),
});
export const MOTION_DESCRIPTION = "Compiles the scene and spec, checks the clip, returns check numbers and contact sheets. Keeps the last scene and spec: send only what changed.";
const EDIT_PARAMETER = Type.Optional(Type.Record(Type.String(), Type.Any(), { description: "Changes in place of spec: { <id>: [[frame, verb, options], ...] } replaces that id's action of the same frame and verb, or adds it; [frame, verb, null] removes it; { <id>: { field: value } } sets scene fields; <id>: null removes it; frames: n." }));
// the report and what the code reads of it, as fields (words): the prose is the user's, missing and install are read (motion-run.mjs)
const REPORT_PARAMETER = Type.Optional(Type.String({ description: "Your closing report, 2 or 3 sentences in the user's language, with the call of your last compile or alone after it. It is taken, and the run ends after that call, when you have read a compile before it and no row of that compile is new or worse than in the compile before; else the answer says why and the run goes on." }));
const MISSING_PARAMETER = Type.Optional(Type.String({ description: "With report: what the engine could not express, or none." }));
const INSTALL_PARAMETER = Type.Optional(Type.Boolean({ description: "With report: false keeps your last compile out of the Studio (the report says why); left out, it is installed." }));
const BODY_CHARACTER = Type.Object({ id: Type.String(), at: Type.Array(Type.Number()), heading: Type.Number(), scale: Type.Optional(Type.Number()), tint: Type.Optional(Type.String()) });
/** The tool parameters of a variant (f: its features, told.prompt): the edit argument, and a character's scale and tint, only where the variant has them. */
export function motionParameters(f) {
	const scene = f.body ? Type.Optional(Type.Object({ ...MOTION_PARAMETERS.properties.scene.properties, characters: Type.Array(BODY_CHARACTER) }, { description: MOTION_PARAMETERS.properties.scene.description })) : MOTION_PARAMETERS.properties.scene;
	return f.edit || f.body ? Type.Object({ ...MOTION_PARAMETERS.properties, scene, ...(f.edit ? { edit: EDIT_PARAMETER } : {}), ...(f.words ? { report: REPORT_PARAMETER, missing: MISSING_PARAMETER, install: INSTALL_PARAMETER } : {}) }) : MOTION_PARAMETERS;
}
