// The frame an object is placed in by arrange_objects space "parent": its parent, or the bone it rides.
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { factCall } from "./kernel/facts-call.js";

const fail = (code, message) => { throw new StudioProtocolError(code, message); };
const normalizedName = name => name.normalize("NFC").trim();
// Parent-relative (local) space. Object rows are flat world-space; `parent` only groups. A parent's frame is its stored
// pivot (base, y = bottom) and Euler XYZ degrees; parent SCALE is deliberately not part of the frame. The turn arithmetic
// is the kernel's (crate cc-measure page_facts.rs local_to_world, world_to_local, local_readback): XYZ Euler angles come
// in two equal-orientation spellings, and the one with the least pitch and roll is reported.
const frameOf = e => e && { x: e.x, y: e.y, z: e.z, rotX: e.rotX, rot: e.rot, rotZ: e.rotZ, attach: Boolean(e.attach), path: Boolean(e.path) };
/** world = parentPivot + R_parent * local; orientation = R_parent * R_local. */
export const localToWorld = (parent, local) => factCall("measure.localToWorld", { parent: frameOf(parent), local: { position: local.position ?? null, rotationDeg: local.rotationDeg ?? null } });
/** Inverse of localToWorld for an object row under its parent row. */
export const worldToLocal = (parent, object) => factCall("measure.worldToLocal", { parent: frameOf(parent), object: frameOf(object) });
/** Compact readback: the object's transform in the frame that carries it, or null
 * for a root, a missing parent, a routed child or a child of an attached record.
 * An attached record's stored channels ARE its place and turn in the bone frame;
 * a parent that travels (a route or a take) carries its children rigidly from its
 * authored pose (object-travel.js), so the local pose against that pose holds on every frame. */
export function localTransformReadback(object, objects) {
  const parent = object.parent ? objects.find(o => o.id === object.parent) : null;
  return factCall("measure.localReadback", { object: frameOf(object), parent: frameOf(parent) ?? null });
}
// An attached record's frame is the bone it rides: its channels are written as given.
export function attachedFrameOp(op, entity) {
  const frame = `${entity.attach.characterId}'s ${entity.attach.bone ?? 'root'}`;
  if (op.space !== 'parent' && (op.position || op.rotationDeg || op.facing)) fail('INVALID_ARGUMENT', `${entity.id} rides ${frame}: its position and rotation are stored in that frame. Give space "parent" to set them there (metres and degrees, the bone's unscaled frame), or object.detach it first.`);
  if (op.space !== 'parent') return op;
  if (op.position && !op.position.world) fail('INVALID_ARGUMENT', `space "parent" takes position {world:{x,y,z}} as metres in ${frame} frame; relativeTo, between and onObject resolve in world space.`);
  if (op.facing && !('yawDeg' in op.facing)) fail('INVALID_ARGUMENT', 'space "parent" takes facing {yawDeg} only (local yaw); towardId, awayFromId and sameAsId are world-space.');
  if (!op.position && !op.rotationDeg && !op.facing && !op.scale) fail('INVALID_ARGUMENT', 'space "parent" applies to position, rotationDeg, facing or scale; none was given.');
  const { space, facing, ...rest } = op;
  return { ...rest, ...(facing && !op.rotationDeg ? { rotationDeg: { x: entity.rotX ?? 0, y: facing.yawDeg, z: entity.rotZ ?? 0 } } : {}) };
}
// A bone-frame place is not bound by the world's limits (the deck at y 0, the room): a hand's own frame puts what it
// carries below or behind its origin, so the place is written past them, as an attach writes it (kernel/attach-kernel.js placeSceneObject).
export const attachedPlace = (entity, op) => (op.position ? { ...entity, ...op.position.world } : entity);
export function writeAttached(rows, id, patch, update) {
  const { x, y, z, ...rest } = patch, place = Object.fromEntries(Object.entries({ x, y, z }).filter(([, value]) => value !== undefined));
  return update(rows, id, rest).map(row => (row.id === id ? { ...row, ...place } : row));
}
const resolveParentRef = (ref, rows, createdByName) => rows.some(e => e.id === ref) ? ref : createdByName.get(normalizedName(ref));
/** Rewrites an op given in the parent's local frame into the equivalent world op. */
export function parentFrameOp(op, entity, rows, createdByName) {
  const create = op.op === 'create';
  if (create && op.parent === undefined) fail('INVALID_ARGUMENT', 'space "parent" needs `parent` on a create: an existing object id, or the name of an object created earlier in this batch.');
  if (!create && !entity.parent) fail('INVALID_ARGUMENT', 'space "parent" needs an object that already has a parent; group it under one first, or omit space for world coordinates.');
  const parentId = create ? resolveParentRef(op.parent, rows, createdByName) : entity.parent;
  const parent = rows.find(e => e.id === parentId);
  if (!parent) fail('AMBIGUOUS_TARGET', 'space "parent": the parent is neither an existing object id nor an object created earlier in this batch.');
  // A routed or take-moved parent carries its children from its authored pose (object-travel.js); one that rides a character carries none.
  if (parent.attach) fail('CAPABILITY_MISSING', `space "parent": ${parent.id} rides ${parent.attach.characterId}'s ${parent.attach.bone ?? 'root'}, and a record grouped under it does not follow it; put the object on that frame with object.attach { local }.`);
  if (!op.position && !op.rotationDeg && !op.facing) fail('INVALID_ARGUMENT', 'space "parent" applies to position, rotationDeg or facing; none was given.');
  if (op.position && !op.position.world) fail('INVALID_ARGUMENT', 'space "parent" takes position {world:{x,y,z}} as local metres from the parent pivot; relativeTo, between and onObject resolve in world space, so omit space for them.');
  if (op.facing && !('yawDeg' in op.facing)) fail('INVALID_ARGUMENT', 'space "parent" takes facing {yawDeg} only (local yaw); towardId, awayFromId and sameAsId are world-space.');
  const current = create ? { position: { x: 0, y: 0, z: 0 }, rotationDeg: { x: 0, y: 0, z: 0 } } : worldToLocal(parent, entity);
  // Local rotation: rotationDeg, else the current local one with its yaw set by
  // facing; a new child with neither takes the parent's orientation (local zero).
  const rotation = op.rotationDeg ?? (op.facing ? { ...current.rotationDeg, y: op.facing.yawDeg } : create ? current.rotationDeg : null);
  const world = localToWorld(parent, { position: op.position ? op.position.world : current.position, rotationDeg: rotation ?? current.rotationDeg });
  const { space, facing, ...rest } = op;
  return { ...rest, ...(op.position ? { position: { world: world.position } } : {}), ...(rotation ? { rotationDeg: world.rotationDeg } : {}) };
}
