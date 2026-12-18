// Box previs: the form people and objects take in a scene (design: box-previs plan, 2026-12-04).
// A project has a form, picked when it is made: "box" (people drawn as one cuboid each, objects as rough box
// compositions) or "human" (the launch look). The form is only the default for new cast; each character carries its
// own look, so a scene can mix both and a character can be raised (slab -> launch look) or lowered (-> slab).
// A box person is an ordinary rig character: the motion tool solves its whole body; only its drawing differs.
// No three.js here: the Studio's commands, the scene document and the agent sidecar import it.

export const SCENE_FORMS = Object.freeze(["human", "box"]);
export const DEFAULT_SCENE_FORM = "human";

/** The only look a character may carry of its own; null (absent) draws the launch look. */
export const SLAB_LOOK = "slab";
export const CHARACTER_LOOKS = Object.freeze([SLAB_LOOK]);

/** A project form: absent or unknown reads as DEFAULT_SCENE_FORM. */
export const normalizeSceneForm = value => (SCENE_FORMS.includes(value) ? value : DEFAULT_SCENE_FORM);

/** A character's own look: "slab", or null for the launch look. */
export const normalizeCharacterLook = value => (CHARACTER_LOOKS.includes(value) ? value : null);

/** Whether a cast entry is drawn as a box person. */
export const isSlab = character => normalizeCharacterLook(character?.look) === SLAB_LOOK;

/** The look a new character takes in a project of this form. */
export const lookForForm = form => (normalizeSceneForm(form) === "box" ? SLAB_LOOK : null);
