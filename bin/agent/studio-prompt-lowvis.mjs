// The Studio agent's prompt under the lowvis engine: the animation-mode prompt (studio-prompt.mjs) without its guidance
// for the old motion engine, plus one paragraph on the motion tool (motion-door.mjs). The old prompt stays as it is,
// so the old engine comes back byte for byte (studio-motion-reference.mjs studioSystemPrompt).
// Each cut is named by its first and last words in the old text; a cut whose words are not found throws, so a change
// to the old text that moves them is caught at the first lowvis turn instead of leaving old guidance in.

// [from, through]: removed together with the space after them
const CUTS = [
	["A route's marks can carry", "never duplicate it."],
	["For a held prop use object.createKit", "never key its wrist."],
];
// [from, through, replacement]: the capsule figure and the cast-style gate give way to one line on people
const PEOPLE_LINE = "People are rig figures: rig characters of model x-bot-tpose. Their body motion comes from the motion tool.";
const GUIDES_LINE = "Guides to building a thing (object.sculpt, object.duplicate), to light (stage lighting, lights, glow, effects) and to the camera (frame_shot, camera moves, coverage, shot sizes) come once each, with the answer of the first call of that work or of an inspect_studio { scope: \"actions\", ids } naming one of its actions; read one ahead with ids: [\"guide.build\"], [\"guide.light\"] or [\"guide.camera\"].";
const LINES = [
	// the old engine's guidance goes; its one general sentence on calls stays
	["Motion is computed, not generated:", "Report qa.blocking, not qa.total, the goals and output.fixed. ", "Make independent calls in the same turn. "],
	["In the context, an entity with characterKind \"proxy\"", "(yes = capsules, no = keep the rig)\"", PEOPLE_LINE],
	[" In a hybrid project run the cast gate", "before step 2 places anyone.", ""],
	// the motion tool places what the body uses (MOTION_TOOL_PARAGRAPH), and its report is the check of the motion
	["2. Staging first: place and face the cast", "before any camera.", "2. Staging first, before any camera: the motion tool places the rig characters that move and the objects their bodies use; place the rest of the cast and the set around them."],
	["verify_result checks placement, framing and motion", "and motion", "verify_result checks placement and framing"],
	// guides read on demand (studio-guides.mjs): the text of one kind of work leaves; one line says what each guide holds and how it is read
	["it has the shapes, repeat and a worked example.", "it has the shapes, repeat and a worked example.", "it has the shapes, repeat, a worked example and the build guide."],
	["For each kind of thing set its key sizes", "with two or three kinds for a crowd (trees, rocks). ", ""],
	[" With a reference image, also measure", "which sides the image could not show.", ""],
	["For a time of day or mood run stage.applyLighting", "a contact sheet shows lights and effects.", GUIDES_LINE],
	["Camera: a new view is a cut (a new shot), never a fast move. ", "switches a shot's camera.", "Camera: a new view is a cut (a new shot), never a fast move."],
	["\n3. Coverage: a wide master", "if it differs from the size you asked for, reframe or report it.", "\n3. Coverage, screen direction, eyelines and shot sizes: the camera guide."],
	["\n7. Check:", "\n7. Check:", "\n4. Check:"],
	["\n8. Ask, infer, omit.", "\n8. Ask, infer, omit.", "\n5. Ask, infer, omit."],
	["\n9. Never call a shot a master", "report what the receipts and verify_result measured.", ""],
];
// What is not true inside a task, where the motion tool waits for the motion (motion-door.mjs background: false): no
// "started" answer, no motion_result, no draft; the report goes to the coordinator, and its Missing line with it by code
// (studio-tasks.mjs summary.missing).
const TASK_CUTS = [
	["When it answers started, the motion is written while you go on:", "a change to a character or object it is written against is refused. ", ""],
	["Once the motion writer has built its first clip,", "the next motion_result answers the installed result. ", ""],
	["; a draft's stand-in takes its look before the install too", "; a draft's stand-in takes its look before the install too", ""],
	["At the install a stand-in keeps the look you gave it", "and its gaps each contact the drawn look misses.", "The motion's result names in gaps each contact the drawn look misses."],
	["tell the user what was made and repeat what is Missing without softening it;", "tell the user what was made and repeat what is Missing without softening it;", "the task's summary carries its Missing line to the coordinator;"],
];
export const MOTION_TOOL_PARAGRAPH = "Body motion of rig characters is made by the motion tool, not by you. When the user asks for body motion, call motion { request } first, before you build or change the set; make first only what it must move but cannot add. The user's message of this turn reaches the tool by itself, as typed; request is your own note: which body, which objects, what to keep. The tool reads the scene and uses the characters and objects in it. It adds the characters and the objects the body touches, stands on, sits on, holds or moves that the scene lacks, each a plain stand-in at the place, size and turn the motion was written against: a box is a sculpt of one box, a ball or a box under 0.05 m tall is a sphere or a cube. A stand-in is only ever such a plain solid, never an effect, a light or an object of another kind, so never report one as such. An effect, a light or any other object that should move with a body or a prop must be in the scene when you call: make it first and name it in request; the tool moves that object itself, keeping its kind, and the result's carried names it. An object one bone of a body carries through the whole motion is attached to that bone instead of following a track, so it stays on the body under a timing edit or a new scale; the result's attached names each with its bone, and object.detach takes one off. One that other objects are grouped under keeps its track, which they go with. It installs the characters' takes and moves the objects it handles; its result names in used the objects the motion uses and the floor the bodies cross. Set images: true when the user attached pictures of the pose, action or place. One call covers every character that acts in the same stretch of time. When it answers started, the motion is written while you go on: until it is installed, a change to a character or object it is written against is refused. Once the motion writer has built its first clip, its stand-ins are in the scene and motion_result answers a draft; the motion is still being rewritten and is not installed, and the next motion_result answers the installed result. Give a stand-in its look in place with object.sculpt { id, recipe } (same id; the recipe's floor is y = 0 and its footprint is centred on the object), keeping where the body meets it: a drawn part at each of its contacts (against a carrying body part's drawn box, not in it), the box's flat top at its height, no footprint over the floor the feet use; a draft's stand-in takes its look before the install too. At the install a stand-in keeps the look you gave it and is set to the final motion's place and turn, unless you tilted it or attached it to a body; the result's propsSet says per object what the install changed since the draft, its motionFit names each object changed or added meanwhile that differs where the body goes, in metres, and its gaps each contact the drawn look misses. Place what stands at the objects the motion uses, and the camera, from where the result puts the bodies and those objects. Do not move, resize, turn or remove an object the motion uses. An edit of such an object answers motionFit: the differences between the object and the box the motion used where the body meets it, and its gaps; fit the look there. The report and its Missing line are the check of the motion: tell the user what was made and repeat what is Missing without softening it; do not check the body motion again with verify_result. A change to a motion is another call whose note says what to change and keep; it starts from the dressed scene. Do not pose, key or path a rig character's body yourself.";
// Box previs (src/scene-form.js): the prompt is one text per session, so the paragraph names its condition (scene.form
// "box") instead of being shown on it; the context carries it.
export const BOX_FORM_PARAGRAPH = "Box form: the context's scene.form \"box\" marks a box project (absent: a human project). A box project is a previs for a video model: it carries where each person and thing is, how big, when it moves, and the camera; the video model fills in bodies, actions and surfaces. In a box project the people are box persons, the rest of this prompt on rig figures and the motion tool aside: each is one flat, tall, solid-colour box the size of a person, with no limbs, head or face (model proxy-figure, characterKind \"proxy\"), with no body motion and no motion tool. A box person has one of three postures: stand (the box upright, 1.7 m tall), sit (a box 0.9 m tall resting on its seat) or lie (the standing box laid flat on its surface along its heading). Add each with character.add { character: { model: \"proxy-figure\", posture, x, z, rot } } at the spot and in the posture it has at frame 0 (rot is the facing), move it along its root path with character.addWaypoint { characterId, frame, position, posture, y, heading } (it travels in a straight line between pins and faces the way it goes unless a pin gives heading; a pin at the same spot is a hold; a pin's posture holds from its frame until a later pin names another), and frame the shots as usual. A standing or sitting box's spot is the middle of its underside. A lying box's pin is its feet end: the box runs 1.7 m ahead of the pin along its heading (times scale). Given no y, one that sits or lies rests on the surface that carries most of it. Left without a tint, the first box person is red and the others blue, yellow, green, purple, orange in cast order. Every object's front is its local +z: build each object with its front that way. After each edit the receipt's boxFacts holds the measured facts of each box person the edit named or changed, over its whole path: what carries the box and how much, an object that overlaps it and how deep, a seated box's angle to its seat's front and its back's gap to the seat, travel while seated or lying, or clear; inspect_studio { scope: \"entities\", ids } answers a box person's boxFacts as the set is now. They are measurements, not instructions: weigh them against the request. Hands, faces and limbs are not shown: when the request rests on them (a handshake, a cup to the mouth), place and face the people for it and say in the reply that the box form does not show that action. The scene is drawn flat: one solid colour per surface, with no pattern, texture or outline. Build the set from plain solid-colour blocks (object.sculpt with box parts), each thing as one or a few boxes at its real size, in place of the 12-40 part recipes and the close-up rounds above, unless the user asks for detail.";
// shown when no sign-in can run the motion writer (motion-writer.mjs writerRoute): the session's tools are fixed then
export const NO_MOTION_PARAGRAPH = "Body motion of rig characters is not available in this session: no model sign-in of the Studio can run the motion writer. When it is asked for, say so, and tell the user to sign in to a model provider in the model picker and then start a new conversation.";

function cut(text, from, through, replacement, trailingSpace) {
	const start = text.indexOf(from), end = start < 0 ? -1 : text.indexOf(through, start);
	if (start < 0 || end < 0) throw new Error(`studio-prompt-lowvis: the old prompt no longer has "${start < 0 ? from : through}"`);
	let stop = end + through.length;
	if (trailingSpace && text[stop] === " ") stop += 1;
	return text.slice(0, start) + replacement + text.slice(stop);
}

/** The motion paragraph a task reads: the plain turn's without what only a call that answers started has. */
export const MOTION_TASK_PARAGRAPH = TASK_CUTS.reduce((text, [from, through, replacement]) => cut(text, from, through, replacement, false), MOTION_TOOL_PARAGRAPH);

/**
 * The lowvis engine's Studio prompt from the old one: the cuts, the gate lines, the box form paragraph, then the motion paragraph.
 * background: the motion tool answers started and motion_result collects it (a plain turn); false in a task.
 */
export function lowvisStudioPrompt(oldText, { motion, background = true }) {
	let text = oldText;
	for (const [from, through] of CUTS) text = cut(text, from, through, "", true);
	for (const [from, through, replacement] of LINES) text = cut(text, from, through, replacement, false);
	return `${text}\n\n${BOX_FORM_PARAGRAPH}\n\n${motion ? (background ? MOTION_TOOL_PARAGRAPH : MOTION_TASK_PARAGRAPH) : NO_MOTION_PARAGRAPH}`;
}
