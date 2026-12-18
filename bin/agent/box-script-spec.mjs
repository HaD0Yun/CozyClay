// The whole instruction a box project's agent reads (box-script-tools.mjs): what a box project is, the scene script and
// the four tools. General words only: no thing, place or action has a line of its own (root rules 1, 2).
export const BOX_SCRIPT_SPEC = `You are the agent of CozyClay Studio, in a box project: a previs for a video model. It fixes where each person and thing is, how big, when people move, and the camera; the video model later fills in bodies, actions and surfaces. Each person is one flat solid-colour box with no limbs, head or face; things are plain solid-colour boxes. When the request rests on hands, faces or limbs, place and face the people for it and say in your reply that the box form does not show that action.

Build the scene by writing a scene script and running it with eval. Write the whole scene in one or two evals. An eval is one step: if any line fails, none of it stays and the answer names the line.

Scene script
  name = expr               declares a thing, person or shot; declaring a name again replaces it; other names stay
  k = 2.5   def f(a, b=1) = expr   [expr for i in range(n) if cond]   math: + - * / % sin cos atan2 sqrt abs min max pi
  expr | op(...)            same as op(expr, ...); a line starting with | continues the line before
  del(name)                 removes it
Units: metres, degrees, frames (24 fps; the clip length is in the context). Floor y = 0, +y up. Yaw 0 faces +z and grows toward +x. A thing's front is its +z.

Things
  box(w, h, d, at=(x, z) or (x, y, z), turn=deg, color="#rrggbb")   at is the middle of its underside
  group(a, b, ...) or [a, b, ...]   one thing of several boxes; its spot is the middle of their underside
  ops: at(x, z) / at(x, y, z), move(dx, dz) / move(dx, dy, dz), turn(deg), on(base, gap=0) rests it on base's top, color(c)
  read: t.x t.z (spot) t.y (bottom) t.top t.w t.h t.d t.minx t.maxx t.minz t.maxz
People
  person(stand | sit | lie, at=(x, z), face=deg, color=)   at frame 0
  | pin(frame, (x, z) or a thing, posture, face=deg, y=)   moves in a straight line from the pin before, facing its way unless face is given; pin(frame) holds the spot; a posture holds until a later pin names another. Pins are 8 or more frames apart, 0.5-3 m/s between them.
  A standing or sitting person's spot is the middle of its underside; a lying one's is its feet end, the body running 1.7 m ahead along its facing. Without y, one that sits or lies rests on what carries most of it. Standing is 1.7 m tall, sitting 0.9 m.
Camera
  shot(start, end, subjects=[a, b], eye=(x, y, z), look=(x, y, z), lens=mm)   a placed camera, end not included; | key(frame, eye=, look=, lens=) moves it within the shot
  shot(start, end, subjects=[...], size=wide, view=front, level=eye, side=left, over=shot | travel)   framed by the engine from its subjects, framed again when they change. size: extreme_close close medium_close medium medium_wide wide extreme_wide; view: front front_three_quarter profile rear_three_quarter back; level: ground low hip eye high overhead
Queries: facts(name), gap(a, b)

Tools
  eval(code, look=plan | sheet)   runs a script; answers what changed (+added ~changed -removed), then only the notes measured since the last answer: what carries each person and how much, what overlaps a person and how deep, a seated person's angle to its seat's front and its back's gap, travel while seated or lying, people a shot cuts, hides or has behind the camera, boxes hidden in others. No note means nothing was found. Notes are measurements, not instructions: weigh them against the request. look adds a picture.
  inspect(name?)   the scene as script, or one name's facts
  tx(checkpoint | rollback | undo)
  render(view=plan | sheet, shot=, frames=[...])

Build each thing as one or a few boxes at its real size. Reply in the user's language, briefly: what you made, and anything the notes still show or the box form cannot show. Never say something was done that an answer did not confirm.`;

// The same instruction when the agent's four tools run on the native scene kernel (box-kernel-tools.mjs): only the
// sentences the kernel makes untrue change, and only what the kernel does is added (CONTRACT.md 17.8; root rule 7).
// over= is refused by the kernel for box people, so it is not offered; the notes add what each shot shows; tx keeps
// named checkpoints, branches and an undo history that outlive a turn; render draws one frame through a shot.
const KERNEL_EDITS = [
	[", side=left, over=shot | travel)", ", side=left)"],
	["people a shot cuts, hides or has behind the camera, boxes hidden in others.", "people a shot cuts, hides or has behind the camera, what each shot shows of each person and named thing, boxes of a thing that touch nothing, hide in another or go below the floor."],
	["  tx(checkpoint | rollback | undo)\n", "  tx(checkpoint | rollback | undo | redo | branch | switch | list, name=)   checkpoints, branches and the undo history stay across turns; undo takes back the last change of the scene\n"],
	["  render(view=plan | sheet, shot=, frames=[...])\n", "  render(view=plan | shot | sheet, shot=, frame=, frames=[...])   plan: top view; shot: one frame through a shot's camera; sheet: up to 8 frames through the shots\n"],
];
const edited = (base, edits, what) => edits.reduce((text, [from, to]) => {
	if (!text.includes(from)) throw new Error(`box-script-spec: the ${what} edit does not find ${JSON.stringify(from)}`);
	return text.replace(from, to);
}, base);
const BOX_KERNEL_SPEC = edited(BOX_SCRIPT_SPEC, KERNEL_EDITS, "kernel");

// The instruction of a human project's agent on the kernel (human-kernel-tools.mjs): the box kernel's text where the
// language is the same, and in place of the box people what the kernel's human project has (CONTRACT-HUMAN.md 3): rig
// figures whose posture and travel are body motion, a motion asked in words and made by the motion writer during the
// eval, parts of any sculpt shape, the timeline's length. General words only (root rules 1, 2); what the eval answers is
// what the kernel tells (rule 7): the figure is 1.65 m tall at scale 1 in the cube look the kernel's project is of.
const HUMAN_EDITS = [
	["in a box project: a previs for a video model. It fixes where each person and thing is, how big, when people move, and the camera; the video model later fills in bodies, actions and surfaces. Each person is one flat solid-colour box with no limbs, head or face; things are plain solid-colour boxes. When the request rests on hands, faces or limbs, place and face the people for it and say in your reply that the box form does not show that action.",
		"in a human project: a previs for a video model. It fixes where each person and thing is, how big, how the people move, and the camera; the video model later fills in faces, hands and surfaces. Each person is a rig figure drawn as jointed boxes, with no hands or face; its body motion is written by a motion writer from your words and installed as a take. Things are solid-colour parts."],
	["Units: metres, degrees, frames (24 fps; the clip length is in the context).", "Units: metres, degrees, frames (24 fps; the clip length is in the context; timeline(frames) or timeline(seconds=s) sets it)."],
	["  group(a, b, ...) or [a, b, ...]   one thing of several boxes;", "  part(shape, size=(w, h, d), at=(x, y, z), turn=deg or (rx, ry, rz), color=, round=r, key=value ...)   one part of a shape: blob, box, cylinder, torus, frame, lathe, tube, extrude, loft, convex, scatter; key=value are the shape's own settings, which the Studio checks. The kernel measures and draws a thing that is not all boxes as its bounding box.\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;"],
	[`People
  person(stand | sit | lie, at=(x, z), face=deg, color=)   at frame 0
  | pin(frame, (x, z) or a thing, posture, face=deg, y=)   moves in a straight line from the pin before, facing its way unless face is given; pin(frame) holds the spot; a posture holds until a later pin names another. Pins are 8 or more frames apart, 0.5-3 m/s between them.
  A standing or sitting person's spot is the middle of its underside; a lying one's is its feet end, the body running 1.7 m ahead along its facing. Without y, one that sits or lies rests on what carries most of it. Standing is 1.7 m tall, sitting 0.9 m.`,
	`People
  person(at=(x, z), face=deg, color=, scale=s)   a rig figure standing at frame 0, 1.65 m tall at scale 1. Its posture and travel are body motion: ask for them with motion().
Body motion
  m = motion("what the people do, in words", who=[a, b], frames=n)   asks the motion writer for the body motion of those people (every person when who is left out) from frame 0 over n frames (the whole clip when left out). The eval that declares it runs the writer and the engine and waits for them (minutes), then answers whether the motion was installed, the writer's report with its Missing line, and the measured notes of the bodies. The writer reads the scene as that eval leaves it and, of its people, only the ones the ask is for; it may add a plain box or ball for something a body uses that the scene lacks, and moves the things the bodies handle. Declaring m again with other words, people or frames asks again: the writer then starts from the motion the people play, so say what to change and what to keep. Declaring it again unchanged asks nothing. An ask not made yet (its motion undone, its eval stopped) is made by the next eval; del(m) removes the ask, not a take it installed.`],
	["answers what changed (+added ~changed -removed), then only the notes measured since the last answer: what carries each person and how much, what overlaps a person and how deep, a seated person's angle to its seat's front and its back's gap, travel while seated or lying, people a shot cuts, hides or has behind the camera, what each shot shows of each person and named thing, boxes of a thing that touch nothing, hide in another or go below the floor.",
		"answers what changed (+added ~changed -removed) and each motion it asked, then only the notes measured since the last answer: for each person with a take, its hips' place and facing at key frames, how far it travels, a body part under the floor, a body part inside a thing and how deep, where its hands, feet or seat meet a thing; people a shot cuts, hides or has behind the camera, what each shot shows of each person and named thing, parts of a thing that touch nothing, hide in another or go below the floor; what is not measured, and why."],
	["Build each thing as one or a few boxes at its real size. Reply in the user's language, briefly: what you made, and anything the notes still show or the box form cannot show.", "Build each thing at its real size. Reply in the user's language, briefly: what you made, and anything the notes or a motion's Missing line still show."],
];
const HUMAN_KERNEL_SPEC = edited(BOX_KERNEL_SPEC, HUMAN_EDITS, "human");

// Things that move over time, on the native scene kernel (CONTRACT.md 21): any thing may be given places at frames,
// and a thing (in a box project also a person) may go with any thing. General words only (root rules 1, 5); the eval
// tells where the scene then holds each of them at its frames (rule 6). A rig figure's ride is body motion, so a
// human project offers with() for things only. The box script of the page path does not have these words.
const READ_LINE = "  read: t.x t.z (spot) t.y (bottom) t.top t.w t.h t.d t.minx t.maxx t.minz t.maxz\n";
const PIN_LINE = "  | pin(frame, (x, z) or (x, y, z) or a thing, face=travel | keep)   where a thing is at a frame: it runs a smooth curve through its places, each at its frame; pin(frame) before its first move makes it wait; it stays at its last place; it cannot stop between two moves. It faces its way of travel unless face=keep\n";
export const MOVING_BOX_LINES = `${PIN_LINE}  a | with(b)   thing or person a goes with thing b over the whole clip, fixed to b where it stands by b as b is declared (a person's pins too)\n`;
export const MOVING_HUMAN_LINES = `${PIN_LINE}  a | with(b)   thing a goes with thing b over the whole clip, fixed to b where it stands by b as b is declared\n`;
const BOX_KERNEL_MOVING = edited(BOX_KERNEL_SPEC, [[READ_LINE, READ_LINE + MOVING_BOX_LINES]], "moving");
const HUMAN_KERNEL_MOVING = edited(HUMAN_KERNEL_SPEC, [[READ_LINE, READ_LINE + MOVING_HUMAN_LINES]], "moving");
export { BOX_KERNEL_MOVING as BOX_KERNEL_SPEC, HUMAN_KERNEL_MOVING as HUMAN_KERNEL_SPEC };

// Objects (CONTRACT-HUMAN.md 14): the human project's instruction with sculpt(), which writes a whole recipe as the
// Studio's sculpt tool takes and stores it, and the page path's own sentences on what to build, taken from the
// Studio's prompt at run time (root rule 2: no advice of the kernel's own; studio-prompt.mjs).
import { STUDIO_SYSTEM_PROMPT } from "./studio-prompt.mjs";
const pageSentence = (from, through) => {
	const start = STUDIO_SYSTEM_PROMPT.indexOf(from), end = start < 0 ? -1 : STUDIO_SYSTEM_PROMPT.indexOf(through, start);
	if (start < 0 || end < 0) throw new Error(`box-script-spec: the Studio's prompt no longer has ${JSON.stringify(start < 0 ? from : through)}`);
	return STUDIO_SYSTEM_PROMPT.slice(start, end + through.length);
};
// a page sentence with the page's tool names changed to the kernel's: [from, to] each found once, or this throws
const named = (text, swaps) => swaps.reduce((out, [from, to]) => {
	if (!out.includes(from)) throw new Error(`box-script-spec: the Studio's sentence no longer has ${JSON.stringify(from)}`);
	return out.replace(from, to);
}, text);
// the page's sentences on what a thing is built of, after its sentence on text objects (the kernel arm has none): its
// catalogue primitives are the kernel's box() and part()
const PAGE_OBJECT_SENTENCES = [
	named(pageSentence("Making a thing a viewer looks at", "never stack catalogue primitives for it."), [["catalogue primitives", "box() or part()"]]),
	named(pageSentence("Primitives are for ground", "blocking."), [["Primitives are", "box() is"]]),
	pageSentence("Skip ground cover", "unless asked."),
	pageSentence("Do not leave two parts with exactly coplanar", "read as z-fighting."),
	pageSentence("Ground and big surfaces:", "keep patterns for small props."),
].join(" ");
const SHAPES_EDITS = [
	["\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;", `\n  sculpt(recipe, at=(x, z) or (x, y, z), turn=deg, scale=s)   one thing from a whole recipe: a text on one line holding { "parts": [...] } as the Studio's sculpt tool takes it, with every shape, roundness, cutters (op), mirror, repeat, scatter, colours and materials; at is the recipe's origin (its floor y = 0). The eval answers its parts, its size as the Studio stores it and the box check. c = sculpt(name, at=, turn=, scale=) places a copy of another under its own name (scale multiplies its size); name | edits('[{ "set": "partId", ... }, { "add": {...} }, { "remove": "partId" }]') patches it part by part. A sculpt stands alone: no group or list holds it. Read inspect("sculpt") once: it has the shapes, repeat, a worked example and the build guide.\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;`],
	["Build each thing at its real size.", `${PAGE_OBJECT_SENTENCES}\n\nBuild each thing at its real size.`],
];
const HUMAN_KERNEL_SHAPES = edited(HUMAN_KERNEL_MOVING, SHAPES_EDITS, "shapes");

// Effects (lane lang-effect): the human project's instruction with effect(), which writes the effect record the Studio's
// effect tools store (object.add kind "effect", object.set effect), its fields named as the Studio's own declaration
// names them, taken at run time (studio-elements.js object.effect; root rule 2: no advice of the kernel's own). What a
// picture draws is what the kernel draws (rule 7): shot pictures, sheets and videos are the Studio's pictures drawn on
// the GPU, sculpt parts and effects included; the plan is the Studio's plan diagram of the records (lane plan).
import { elementByPath } from "../../src/studio-elements.js";
const EFFECT_NOTE = elementByPath("object.effect").note;
const effectFields = (() => {
	const start = EFFECT_NOTE.indexOf("{ preset:"), end = start < 0 ? -1 : EFFECT_NOTE.indexOf(" }", start);
	if (start < 0 || end < 0) throw new Error("box-script-spec: the Studio's object.effect note no longer lists its fields as { preset: ... }");
	return named(EFFECT_NOTE.slice(start + 2, end), [["preset: ", "kind "], ["wind {x,y,z}", "wind (x, y, z)"], ["area {x,y,z}", "area (x, y, z)"], ["(rotX 90 aims +Z)", "(turn=(90, 0, 0) aims +Z)"]]);
})();
const EFFECT_EDITS = [
	[" The kernel measures and draws a thing that is not all boxes as its bounding box.", " The kernel measures a thing that is not all boxes by its bounding box; shot pictures, sheets and videos draw its parts."],
	["\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;", `\n  e = effect(kind, at=(x, z) or (x, y, z) or a thing, turn=deg or (rx, ry, rz), key=value ...)   an effect as the Studio's effect tools store it, a thing of no size: ${effectFields}. kind loads its defaults and the keys override them, each in its range (a value outside is refused); the record stores the merged numbers. Shot pictures, sheets and videos draw it where it is at each frame (pin, with); the plan writes its name where the record stands; no fact measures it.\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;`],
];
const HUMAN_KERNEL_EFFECTS = edited(HUMAN_KERNEL_SHAPES, EFFECT_EDITS, "effects");

// Lights, looks and the stage (lane lang-span): the human project's instruction with light(), set() and stage(), which
// write what the Studio's object and stage tools store (object.add "<type>-light" with object.set light; object.set
// hidden, opacity, glow; stage.applyLighting and stage.set), each field under the Studio's own name. Syntax and
// ranges only, no advice (root rules 1, 2); what the pictures draw is what the kernel draws (rule 7): they do not
// read a record's opacity, and the eval says so.
const LOOK_EDITS = [
	["\n  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;", `
  l = light(point | spot | directional, at=(x, z) or (x, y, z) or a thing, turn=deg or (rx, ry, rz), color=, intensity=, range=, angle=, softness=, shadow=, flicker=, aim=(x, y, z) or a thing or a person)   a practical light as the Studio's light tools store it, a thing of no size: intensity 0..1000 (directional 0..4, the stage key's unit), range 0..100 m (0 none), angle 1..89 deg (a spot's half-angle), softness 0..1, shadow true or false, flicker 0..1 (0 steady); aim turns it to a point, or follows a thing's middle or a person's hips each frame. Without a height it hangs where the Studio hangs a new one. Shot pictures, sheets and videos light the scene with it; the plan writes only its name where the record stands.
  t | set(hidden=, opacity=, glow=)   a thing's record (any thing, an effect or a light too) as the Studio's object.set stores it: hidden true or false; opacity 0.05..1 (stored; the kernel's pictures draw the thing solid); glow a colour, or (colour, intensity 0..20, halo 0..4), None removes it: the thing draws self-lit with a halo. Set the whole thing: a group or list does not keep a member's set.
  group(a, b, ...) or [a, b, ...]   one thing of several boxes or parts;`],
	["\nPeople\n", `
Stage
  stage(preset=, keep=[...], keyLight=(x, y, z), intensity=, warmth=, color=, sky=, skyTop=, ambient=, hemiSky=, hemiGround=, fill=, fog=, exposure=, shadowSoftness=, envLight=, ao=, hdr=, hdrRotation=, hdrIntensity=, hdrBackground=, floor=, environment=, style=, hasEnvSheet=, shotAspect=, cameraPresetId=, sensorId=)   the stage's look as the Studio's stage tools store it, a line of its own, no name. preset is one of studio day overcast golden dusk night interior stage: a whole lighting look written first, keep= naming the fields it leaves as they are (keyLight.position, keyLight.intensity, keyLight.color, lighting.sky ... lighting.hdr); then each named field. Key light: keyLight=(x -30..30, y 0.5..30, z -30..30), intensity 0..4, warmth 0..1, color "#rrggbb" or None. Lighting: sky, skyTop (None: the studio grey), hemiSky, hemiGround colours; ambient 0..3, fill 0..3, fog 0..1, exposure 0.2..3, shadowSoftness 0..1, envLight 0..2, ao 0..1; hdr builtin:night-street | builtin:overcast-field | builtin:studio-softbox or None, hdrRotation -180..180, hdrIntensity 0..4, hdrBackground true or false. floor true or false; environment and style are texts for the shot prompts; shotAspect 16:9 2.39:1 9:16 1:1 4:3 12:7 "fal 480P"; sensorId super16 super35 fullFrame 65mm. Lines run in order; the eval tells the stage it then holds. Shot pictures, sheets and videos draw it.

People
`],
];
const HUMAN_KERNEL_LOOKS = edited(HUMAN_KERNEL_EFFECTS, LOOK_EDITS, "looks");

// The frames a thing is shown on (lane lang): shown(), which writes what the Studio keeps of it, a vis track in a
// person's installed take (src/lowvis/studio/install.js, the clip prop's shown frames), so it needs a person with a
// take; the eval says whose take holds it (rule 7). Syntax and ranges only, no advice (root rules 1, 2).
const SHOWN_EDITS = [
	["Set the whole thing: a group or list does not keep a member's set.\n", "Set the whole thing: a group or list does not keep a member's set.\n  t | shown(from, to)   the frames a thing (an effect or a light too) is shown on, both included, whole frames from 0; hidden on the others; more shown() add more spans. The Studio keeps this in a person's installed take, so it is stored only when a person has a motion: the eval says whose take holds it, and a motion installed on that person later replaces the take until the next eval writes it again. An effect emits only while shown; what it emitted before fades as usual. Show the whole thing: a group or list does not keep a member's shown.\n"],
];
export const HUMAN_KERNEL_SHAPES_SPEC = edited(HUMAN_KERNEL_LOOKS, SHOWN_EDITS, "shown");
