// Shot geometry the Studio agent reads as facts instead of judging from a picture:
// where the cast stands, which side of the line between the two leading
// characters each shot camera sits on (the 180-degree rule), and which props
// stand between a camera and its subject. The measures are the kernel's (crate cc-measure page_facts.rs, the ports
// of this file's functions and of sightline.js); this file gathers what the other modules give (the subjects a shot
// names, each record as drawn on the frame and its world box, the posed points of the bounds port) and hands it over.
import { entityWorldBounds } from './studio-agent-commands.js';
import { isEffectivelyHidden } from './object-hidden.js';
import { shotAtFrame } from './kernel/camera-kernel.js';
import { drawnOf } from './solid-contact.js';
import { aimOf, boxOf, factCall, withSessionCamera } from './kernel/facts-call.js';
import { focalMmToFov } from './shot.js';
import { shotSubjects } from './shot-subjects.js';

export const GEOMETRY_FACTS_LIMITS = Object.freeze({ shots: 8, subjects: 24, pairs: 24, occluders: 8 });
const visibleCharacters = state => state.characters.filter(c => !isEffectivelyHidden(c, state.objects, state.characters));
const spot = e => ({ id: e.id, x: e.x, z: e.z });
const place = p => ({ x: p.x, y: p.y, z: p.z });

/** Does the segment p0->p1 pass through the box {min, max}? Slab test over t in [0, 1]. */
export const segmentIntersectsAabb = (p0, p1, box) => factCall('measure.segmentAabb', { p0: place(p0), p1: place(p1), box: boxOf(box) });

/** Which side of the horizontal line a->b the point p stands on, seen from above (+Y up) looking along a->b: "left",
 * "right", within 5 cm "on-axis"; null when a and b share a spot. */
export const sideOfAxis = (a, b, p) => factCall('measure.sideOfAxis', { a: spot(a), b: spot(b), p: spot(p) });

/** All named visible subjects, or the visible cast for an unnamed geometry observation. */
function primarySubjects(ids, cameraPosition, state) {
  const subjects = ids.length ? shotSubjects({ subjectIds: ids }, state.characters, null, state.objects) : visibleCharacters(state);
  return subjects.slice(0, GEOMETRY_FACTS_LIMITS.subjects).sort((p, q) => p.id < q.id ? -1 : p.id > q.id ? 1 : 0);
}

/** A consistently oriented axis pair, separate from the complete subject list: the named subjects (else the cast nearest
 * the camera), then the rest of the cast nearest the camera, the first two by id. */
export function axisSubjects(ids, cameraPosition, state) {
  const subjects = primarySubjects(ids, cameraPosition, state);
  const rest = visibleCharacters(state).filter(entry => !subjects.includes(entry)), all = [...subjects, ...rest];
  const order = factCall('measure.axisOrder', { subjects: subjects.map(spot), rest: rest.map(spot), named: ids.length > 0, camera: place(cameraPosition) });
  return order.map(id => all.find(entry => entry.id === id));
}

/** The stage's records as the sight line reads them: whom each rides, whether it is hidden, the record as the viewport
 * draws it on the frame (solid-contact.js drawnOf) and, for an attached or routed one, its world box. */
export function sightProps(state, ports) {
  return state.objects.map(o => {
    if (isEffectivelyHidden(o, state.objects, state.characters)) return { id: o.id, hidden: true };
    const record = drawnOf(o, state);
    return { id: o.id, attachTo: o.attach?.characterId ?? null, record, world: record.attach || record.path ? boxOf(entityWorldBounds(o, state, ports)) : null };
  });
}

/** A subject as the sight line reads it: its world box (null: not measured), the posed points its bounds carry (else the
 * bounds port's, for a character), and its drawn radii with the points they go round. */
export function sightSubject(subject, state, ports, bounds = entityWorldBounds(subject, state, ports)) {
  if (!bounds) return { id: subject.id, bounds: null };
  let posed = bounds.points;
  if (!posed && !subject.renderer && ports?.bounds) try { posed = ports.bounds({ entity: subject, frame: state.frame, state })?.points; } catch { posed = null; }
  return { id: subject.id, bounds: boxOf(bounds), posed: posed ?? [], points: bounds.points ?? [], radii: bounds.radii ?? null };
}

/** How much the props hide the subject from the camera: { share (0..1 of its points hidden), hidden (share >= 0.5),
 * by: [{ id, share }] in scene order }. The one answer the framing check (occludersOf) and the Relations rows
 * (studio-relations.js) both give: several points of the posed body, each counted for the prop nearest the camera on its
 * sight line, a prop's drawn solid where it has one, else its box. The subject itself, props attached to it, hidden
 * props and a box the camera stands inside (a room set) never count. */
function occlusionOf(subject, cameraPosition, state, ports, subjectBounds = entityWorldBounds(subject, state, ports)) {
  if (!subjectBounds) return { share: 0, hidden: false, by: [] };
  return factCall('measure.occlusion', { subject: sightSubject(subject, state, ports, subjectBounds), eye: place(cameraPosition), props: sightProps(state, ports) });
}

/** The failure codes of one framing check, in a fixed order. */
export const framingCodes = checks => [checks.clipped ? 'CLIPPED' : null, checks.behindCamera ? 'BEHIND_CAMERA' : null, checks.occluded ? 'OCCLUDED' : null].filter(Boolean);

/** Posed points, each with a drawn radius (radii[i] > 0, a capsule figure) replaced by the four points of its outline
 * across the camera's view (right and up of the camera, through the point): what a viewer sees of it at the frame edge. */
export const outlinePoints = (points, radii, camera) => factCall('measure.outlinePoints', { points: points.map(place), radii: radii ?? null, camera: aimOf(camera) });

/** How much of the subject the shot camera shows: { inFrame, hidden } (0..1 of its body points). */
function subjectView(subject, state, ports, bounds = entityWorldBounds(subject, state, ports)) {
  if (!bounds || !state.camera) return { inFrame: 0, hidden: 0 };
  const { sensorId, aspectRatio } = state.filmback;
  return factCall('measure.subjectView', { subject: sightSubject(subject, state, ports, bounds), camera: aimOf(state.camera), fov: focalMmToFov(state.camera.focalMm, sensorId, aspectRatio), aspect: aspectRatio, props: sightProps(state, ports) });
}

/** For a sampled frame whose framing failed: each subject that fails on its own ({ id, codes, inFrame, hidden }), checked
 * alone by check (framingChecks). A failure of the cast as a whole does not say whose it is, nor whether that one is seen. */
export function subjectIssues(ids, state, ports, check) {
  return ids.slice(0, GEOMETRY_FACTS_LIMITS.subjects).flatMap(id => {
    const subject = [...state.characters, ...state.objects].find(e => e.id === id), codes = subject ? framingCodes(check([id], state, ports)) : [];
    return codes.length ? [{ id, codes, ...subjectView(subject, state, ports) }] : [];
  });
}

/** Props that hide the subject from the camera (occlusionOf): the props it names when the subject counts as hidden, else none. */
export function occludersOf(subject, cameraPosition, state, ports, subjectBounds = entityWorldBounds(subject, state, ports)) {
  const { hidden, by } = occlusionOf(subject, cameraPosition, state, ports, subjectBounds);
  return hidden ? by.map(({ id }) => ({ subjectId: subject.id, byObjectId: id })) : [];
}

/** A shot's camera as position + aim: the live camera for the shot under the
 * playhead, else the shot's first camera key; null when it has neither. */
function shotCamera(shot, state) {
  if (state.camera && shotAtFrame(state.shotDocument.shots, state.frame)?.id === shot.id) return { position: state.camera.position, lookAt: state.camera.lookAt };
  const framing = shot.cameraKeys?.[0]?.framing;
  return framing ? factCall('measure.shotCamera', { framing: { pos: framing.pos, yaw: framing.yaw, pitch: framing.pitch } }) : null;
}

/** Facts for the given shots, bounded by GEOMETRY_FACTS_LIMITS. Without shotIds:
 * the shots named in `first` (other ids are skipped), then the rest of the cut, so
 * axisConsistent compares the named shots with the others. Each shot: its subjects, the camera, its side of the line
 * between the leading pair, the props that hide a subject, and where each subject stands on its screen. */
export function shotGeometryFacts(state, { shotIds, first = [], ports } = {}) {
  state = withSessionCamera(state); // the kernel view mounts no shot camera: the session's (src/kernel/facts-call.js)
  const cast = visibleCharacters(state), all = state.shotDocument.shots, { sensorId, aspectRatio } = state.filmback ?? {};
  const named = all.filter(s => first.includes(s.id)).sort((p, q) => first.indexOf(p.id) - first.indexOf(q.id));
  const wanted = (shotIds ? shotIds.map(id => all.find(s => s.id === id)) : [...named, ...all.filter(s => !named.includes(s))]).filter(Boolean).slice(0, GEOMETRY_FACTS_LIMITS.shots);
  const liveId = state.camera ? shotAtFrame(all, state.frame)?.id : undefined;
  // A cut away from the playhead uses its first camera key. Measure the
  // bodies and moving props at that key as well, keeping static props shared.
  const movingProps = state.objects.some(o => o.path || o.attach);
  const shots = wanted.map(shot => {
    const live = state.camera && liveId === shot.id ? { position: state.camera.position, lookAt: state.camera.lookAt } : null, framing = shot.cameraKeys?.[0]?.framing ?? null;
    const frame = live ? state.frame : shot.cameraKeys?.[0]?.frame ?? shot.startFrame;
    const at = frame === state.frame ? state : { ...state, frame, view: { ...state.view, frame } };
    const subjects = live || framing ? primarySubjects(shot.subjectIds ?? [], null, at) : [];
    return { id: shot.id, frame, ...(movingProps && { props: sightProps(at, ports) }), live, framing: framing && { pos: framing.pos, yaw: framing.yaw, pitch: framing.pitch }, fovDeg: framing?.fovDeg ?? null,
      vfov: live && state.camera.focalMm ? focalMmToFov(state.camera.focalMm, sensorId, aspectRatio) : null, named: (shot.subjectIds ?? []).length > 0,
      subjects: subjects.map(s => ({ ...sightSubject(s, at, ports), x: s.x, y: s.y, z: s.z })) };
  });
  return factCall('measure.shotGeometry', { cast: cast.map(c => ({ id: c.id, x: c.x, y: c.y, z: c.z, rot: c.rot })), visible: cast.map(spot), props: movingProps ? [] : sightProps(state, ports), aspect: aspectRatio, shots });
}
