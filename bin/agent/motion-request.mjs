// The request the motion writer reads (motion-run.mjs): the user's words, the Studio agent's note, the Studio scene,
// what a count left out, and the motion before with what its writer left.
import { leftText } from "./motion-left.mjs";

// The labels of the two texts of a request. The user's words come as typed; the Studio agent's note is its own text.
const WORDS = {
	turn: "USER'S WORDS (the user's message of this turn, exactly as typed):",
	task: "USER'S WORDS (the user's last message to the Studio, exactly as typed; this task may do only part of it):",
};
const NOTE = "STUDIO AGENT'S NOTE (the Studio agent's own text: which characters and objects, what to keep):";
// What becomes of what the motion writer adds; DRESSED only when the Studio agent called (it dresses the set after)
const ADDED = "What your scene adds becomes Studio content: a new character a figure, a new prop a plain object named by its id, at the place, size and turn you give.";
// said while the kinds step is on: what the Studio does with a new prop (it never makes an object of another kind)
const PLAIN = "A new prop is only ever a plain box, ball or line, never an object of another kind: when the request needs one the scene does not list with its kind, say so in missing.";
// said while the body step is on (motion-engine.mjs motionOff): what a character's scale and tint are in the Studio
const BODIES = "A character's scale and tint are the Studio character's own scale and tint: the ones your scene gives are set on it, one it leaves out stays as the Studio has it.";
const DRESSED = "After you, the Studio agent gives your props a look over the same box and adds what the body does not touch (background, light, camera); it keeps their place, size and turn.";
// The compile can return a requested view with its own checks. Studio gets
// the action timeline from motion-facts.mjs and the limitations from the writer.
const HANDOFF = "If a special view or key frames will help you check the action, send look with scene and spec on the first call. Inspect the pictures and numbers and fix defects. When the action reads, send the report. The Studio agent receives the action timeline separately. Give it two short sentences with the result and any timing it needs for cuts. In missing, list every unmet motion, contact or prop requirement. Camera and lighting are the Studio agent's next steps.";

/** The request the motion writer reads: the user's words, the agent's note, the pictures' count, the Studio's scene and the last motion. */
export function requestOf({ words, wordsOf, note, studioAgent = Boolean(note) }, pictures, studio, before, body = false, kinds = false) {
	const parts = [];
	if (words) parts.push(`${WORDS[wordsOf] ?? WORDS.turn}\n${words}`);
	if (note) parts.push(`${NOTE}\n${note}`);
	if (pictures) parts.push(`The user attached ${pictures} picture${pictures === 1 ? "" : "s"}.`);
	if (studio.characters.length || studio.props.length) {
		// the scene JSON holds what a scene line holds, a prop's drawn parts too (scene.js)
		parts.push([`The Studio scene already has these (the user or an earlier step put them there). Use them in your scene with the same id, size and place, and add others only when the request needs them. A prop the request does not ask to move stays where it is.`, JSON.stringify({ characters: studio.characters, props: studio.props })].join("\n"));
	}
	// what the count left out (scene.js left): said, with how one is given
	if (studio.left?.length) parts.push(`The Studio scene has ${studio.left.length} more object${studio.left.length === 1 ? "" : "s"}, not given here: ${studio.left.join(", ")}. A request that names one gives it whole: name any you need in missing.`);
	if (studio.attached?.length) parts.push(`These objects ride a bone of a character (attached in the Studio, so they go with that bone and are not props above), each with the size of its box or, when it has no box of its own, its kind: ${studio.attached.map(a => `${a.id} (${a.kind ?? `size ${JSON.stringify(a.size)}`}) on ${a.on}'s ${a.bone}${a.place ? ` ${a.place}` : ""}`).join(", ")}. A prop of your scene with such an id is that object: one bone carrying it the whole clip keeps it attached, anything else takes it off the body.${studio.attached.some(a => a.place) ? " One set by hand keeps that place and turn while your clip keeps it on that bone: your clip's place for it is not drawn." : ""}`);
	if (studio.studioIds) parts.push(`The objects a take already moves or a bone carries, as your ids and the Studio's: ${Object.entries(studio.studioIds).map(([id, studioId]) => `${id} = ${studioId}${studio.tilted?.includes(id) ? " (tilted in the Studio, upright here about the same centre)" : ""}`).join(", ")}.`);
	if (studio.others?.length) parts.push(`These characters cannot be animated by the engine and stand as they are: ${studio.others.map(other => `${other.id} (${other.why})`).join(", ")}.`);
	parts.push([ADDED, kinds && PLAIN, body && BODIES, studioAgent && DRESSED, studioAgent && kinds && HANDOFF].filter(Boolean).join(" "));
	if (before) {
		// the tool starts from them (harness.mjs kept); from the spec alone where the Studio scene is no longer that scene
		const held = `The motion tool already holds them, as if you had sent them: a call may send only edit, scene or look.${before.since.length ? ` The scene it holds is your last scene as the Studio has it now; since it: ${before.since.join("; ")}.` : ""}`;
		// a prop's parts are told once: by the Studio scene above for a prop it lists, here for one a bone carries (no prop above);
		// the look the tool keeps with a scene whose spec names a body's part (parts.js withFigure) is the tool's, not a word of the scene
		const onBone = new Set((studio.attached ?? []).map(a => a.id)), scene = { ...before.held, figure: undefined, props: before.held.props?.map(({ parts: drawn, ...prop }) => (drawn && onBone.has(prop.id) ? { ...prop, parts: drawn } : prop)) };
		parts.push(`Your last scene and spec (the Studio plays them now). ${held} When the request changes or continues that motion, start from them and keep what it does not mention.\nscene: ${JSON.stringify(scene)}\nspec: ${JSON.stringify(before.spec)}`);
		if (before.left) parts.push(leftText(before.left));
	}
	return parts.join("\n\n");
}
