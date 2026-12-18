// A lowvis clip as Studio scene content (prototype): its new props become Studio objects (a box: a sculpt of that one
// box, which object.sculpt can re-sculpt in place; a sphere or a box under 0.05 m tall: a sphere or a cube), its
// characters X Bot cast members whose take is the clip's motion (take.js), and a prop that moves rides a track of
// the take of the character that handles it (ownerOf), as any object a Studio take moves, so a timing edit of that
// take moves it with that character. Everything goes through editor actions, so the Studio's undo, save, selection,
// cameras and export see ordinary scene content.
// A clip character's tint (clip.js) is the cast member's own tint field, and its scale (the size the engine built, a
// share of the rig's own body) is the cast member's scale times the body of the look it is drawn in (figure.js): set
// when it is added, or with character.update when the Studio holds other values; its take is of that size (take.js).
// The motion writer's scene and spec a clip was compiled from (source) go with each take it installs (motion.v4.install
// lowvis), so the motion that plays is the one a follow-up starts from, after a new chat, a reload or an undo too.
// A prop that is a Studio object with no box of its own (scene.js kinds: an effect, a light, a group's Empty) is that
// object: a track moves the object itself, its place the prop's centre, its own turn kept against the prop's box, so an
// effect emits from where the prop is on every frame and keeps its kind.
// A prop one bone of one body carries over the whole clip (attach.js: read from the clip's `by` and poses) gets no
// track: it is attached to that Studio bone at its place in the bone's frame (object.attach { local }), so it follows
// the drawn body under timing edits, scale changes and another look. Any other moving prop keeps its track.
// installClip(clip, run, options) is the same for the Studio page (run = its own action runner) and for the agent
// sidecar (run = the turn's run_action). Every answer is the kernel's (crate cc-viewport lowvis_studio.rs over cc-told's
// port of this module, studio/install.rs; src/kernel/lowvis-studio.js): this file keeps the names and runs the actions.
import { drive, studio } from "../../kernel/lowvis-studio.js";

/** Ids of the cast members a clip made: "lowvis-<clip character id>". */
export const LOWVIS_ID = /^lowvis-/;

/** The stand-in of a clip prop at frame 0: { kind: "sculpt" | "sphere" | "cube", size: [w, h, d], placement, upright }. */
export const standInOf = prop => studio("lowvis.standInOf", { prop });

/**
 * Adds the stand-in of one clip prop, named by its id: a box is a sculpt of that one box at scale 1, so object.sculpt
 * { id, recipe } can give it a look in place; a sphere or a box under 0.05 m tall is a sphere or a cube scaled to it.
 * -> its Studio id, or null when the Studio refused a step.
 */
export const addStandIn = (prop, run, motion = null) => drive("lowvis.addStandIn", { prop, motion }, run);

/** True when the place and turn on its bone of an attached object (known: a studioScene ids.props entry) were set after
 *  the install that put it there, or no install put it there (it rides a character none of whose takes lists it, and
 *  that take, when there is one, does list what it attached); before: motion-kept.mjs attachedBefore, or none (a caller
 *  that does not know what installs put there: false). */
export const placeSetLater = (before, id, known) => studio("lowvis.placeSetLater", { before, id, known });

/**
 * installClip(clip, run, { label, remove, existing, drafted }) -> { characterIds, objectIds, switched, placed, ok, bodies?,
 * moved?, moving?, attached? }: what it made, the Studio ids of the cast members whose model it changed and placed:
 * { <clip prop id>: <Studio object id> } for every prop, made, known or drafted; ok false when the Studio refused a step.
 * bodies (only when there is one): [{ id, scale?, tint? }], the cast members whose scale or tint it set, with the fields
 * it set. moved: the listed objects it moved or turned; moving: the objects a track moves; attached: [{ id, characterId,
 * bone, joint, drift }] the objects it attached to a bone instead (attach.js; each only when there is one). A listed
 * object attached to a body (existing.props[id].attach: its numbers are in that bone's frame, quat its turn there) is
 * attached again at its new place when one bone carries it throughout; when this clip does not attach it, it is detached
 * (object.detach) and set to the prop's place and turn in the world. An object others are grouped under
 * (existing.props[id].group) is never attached. One that rides the same bone again keeps the place and turn it has
 * there when the user or the agent set them after an install (keepsPlace: existing.attachedBefore, what the installs of
 * the playing takes put on a bone): no step is made for it and attached says kept: true. Each take keeps what this
 * install puts on its bones (source attached: [{ id, bone, at, quat }], the clip's own place).
 * drafted: { <clip prop id>: { id, untouched, size, place? } }, the stand-in an earlier compile of the same motion added
 * for that prop (addStandIn, of the kind this prop's stand-in has): it is set to the prop's place and turn, and to its
 * size when untouched (its record is still what the draft made); place { x, y, z, rot }: where it stands now (no step
 * when that is the prop's and the size stays).
 * run(action, args) -> the action's receipt ({ affectedIds }) or a falsy value when it was refused; it may be async.
 * remove: { characterIds, objectIds } of an earlier install, taken out first.
 * existing: the `ids` of scene.js studioScene, when the clip was written over the Studio's own scene: a clip prop or
 * character with a listed id IS that Studio object or cast member, so it is moved or animated, not made again. Such a
 * cast member loses its root path before its take goes in (the take holds the whole motion), and one listed in
 * existing.switch is changed to the clip's rig first. Characters the clip does not animate keep everything.
 * A listed object with point: true (scene.js kinds) stands at the prop's centre and keeps its own turn (quat) against the
 * prop's box: a track moves it when the prop moves.
 * existing.bodies: { <Studio id>: { scale, tint } } as the Studio holds them (1 and none when it is not listed).
 * body: the look's body (src/lowvis/studio/figure.js lookBody; 1): a clip character's scale over it is the cast member's.
 * source: { name, scene, spec }, the writer's run, scene and spec the clip was compiled from, kept with every take.
 * turn: the clip was written over studioScene(describe, { turn: true }), so a listed object's box stands turned as the
 * object does and the clip's rotation already holds that turn (it is not added again; a turn the model changed is set).
 */
export const installClip = (clip, run, options = {}) => drive("lowvis.install", { clip, options: options ?? {} }, run);
