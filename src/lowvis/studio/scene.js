// The Studio scene as a lowvis scene (prototype): the objects and rig characters the Studio already has, written
// as the props and characters a lowvis request may use, so a motion can sit on the bench or lift the box that a
// build step (or the user) put there. install.js reads `ids` to move those instead of making them again.
// A lowvis prop is a box: with the turn flag it is the object's own box turned as the object is about Y, without it the
// box square to the axes around its footprint; a tilted object and anything flat as a floor are left out, unless a take
// already moves it: a solid with a box that a take moves is always offered, so a motion moves it again instead of making it again.
// With the kinds flag an object with no box of its own (footprint and height 0: an effect, a light, a group's Empty) is a
// prop too: a POINT box centred on its place, hollow, with kind naming what it is, so a motion can move it as any prop
// (a hand holds it, ride puts it on a joint or a prop) and install.js moves the object itself, keeping its kind.
// Every answer is the kernel's (crate cc-viewport lowvis_studio.rs over cc-told's port of this module, studio/scene.rs;
// src/kernel/lowvis-studio.js).
import { studio } from "../../kernel/lowvis-studio.js";

/** The side of the box a point object is drawn as in the motion writer's sheets, in metres: a marker the size of a
 *  fingertip, small enough to sit at a mouth, a wrist or the tip of a held prop. */
export const POINT = studio("lowvis.studioTables").point;

/**
 * studioScene(describe, { turn, tops, body, kinds }) -> { scene: { characters: [{ id, at, heading, scale?, tint? }], props: [{ id, size, at, turn?, shape?, parts?, kind?, hollow? }], others: [{ id, why }] }, ids }
 * describe: the editor's describe answer ({ characters, objects }). ids: { characters: { <lowvis id>: <Studio id> },
 * props: { <lowvis id>: { id: <Studio id>, x, y, z, rot } }, switch: [<Studio id>] } with each object's base pivot
 * and turn about Y as the Studio holds them. switch: the listed characters whose model the install changes to the
 * clip's rig before it animates them. others: visible characters the clip cannot animate (Studio id and why).
 * turn: a prop is the object's own box [w, h, d] with turn = the object's turn about Y (degrees; left out at 0).
 * tops: describe was asked with { parts: true } (tops.js objectParts): a prop whose object's drawn shape is not its box
 * gets parts: [{ name, at, size, turn? }] (parts.js propParts), its drawn shape in the prop's own frame from
 * its box centre, and ids.shapes: { <prop id>: { h: the box's height, parts: the same parts from its base } }
 * (bin/agent/motion-run.mjs gives them to the motion tool, which sets them on a prop of that id at the height the
 * writer gives it: the install stands the object on the base of that box); ids.unmeasured: the props of which describe
 * measured nothing (their shape is not known: neither parts nor "its box").
 * body: a character at any scale is offered, with its scale (left out at 1) and its tint (left out when it has none), the
 * character's own fields; ids.bodies: { <Studio id>: { scale, tint } } as the Studio holds them. Without it a
 * character at another scale than 1 is one of the others, as before.
 * kinds: a visible, unattached object with no box of its own that is grouped under no other object (an effect, a light,
 * a group's Empty: its parts ride it) is a prop { id, size: [POINT, POINT, POINT], at: its place, kind, hollow: true },
 * and an object small in every side (under 0.03 m) is an ordinary prop instead of being left out as flat: 40
 * of these two, beside 40 solids at least 0.03 m tall, which are the ones offered without it. Its ids.props
 * entry has point: true, kind, and quat: the object's own turn, which it keeps against the prop's box (install.js).
 * Without it neither is offered, as before.
 * A count that the Studio's objects fit in gives them all, as before. Past it (cc-told studio/scene_pick.rs choose) some are given
 * whatever the count: what a take moves, what the scene of a motion that plays holds, the Studio ids of given, and what
 * want (texts: the user's words, the Studio agent's note) names by its Studio id, by the id it has here or by its name;
 * the count is then filled with what stands nearest to a character, then the oldest. The rest is told by id:
 * scene.left [<id>], ids.left [{ id, studio }]. Every object that may be offered has its id by describe's order, whatever
 * the choice: an id told for an object left out names that object in the next request too.
 * An object attached to a bone of an offered character (object.attach; a motion's install attaches a prop one bone
 * carries throughout, install.js) is no prop: scene.attached lists it { id, on: <character id>, bone, size | kind } (its
 * own box, or what it is when it has none) and ids.props has it with attach and quat (its turn in that bone's frame;
 * point and kind when it has no box), so a clip prop of that id is that object (re-attached, or detached and moved by a
 * track). group: true in ids.props marks an object other objects are grouped under: they go with it when a track moves
 * it and stay behind when it is attached to a bone, so the install keeps it on a track.
 * An object an installed take moves (an object track of a character's raw take, read from describe's open scene)
 * is offered whatever the counts, however small (a side under 1 mm is given as 1 mm) and, upright about its centre
 * (with its parts as in its own frame), when it stands tilted; what is offered without the take keeps its id and its place in the counts.
 * A take's source ties (install.js: { <prop id>: <Studio id> }) name the object a prop was installed as: it keeps that id
 * while it keeps the prop's name or size, whatever another object is named.
 * scene.studioIds: { <prop or attached id>: <Studio id> } of these and the attached ones, left out when there is none;
 * scene.tilted: the ids of the props given upright that stand tilted in the Studio, left out when there is none.
 */
export function studioScene(describe, { turn = false, tops = false, body = false, kinds = false, want = null, given = null } = {}) {
	return studio("lowvis.studioScene", { describe, options: { turn, tops, body, kinds, want, given: given ? [...given] : null } });
}
