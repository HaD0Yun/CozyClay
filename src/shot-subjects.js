import { isEffectivelyHidden } from './scene-objects.js';

/** Named subjects, characters or objects, never silently become another one, even when hidden or removed. */
export function shotSubjects(shot, characters, activeId, objects = []) {
  const visible = characters.filter(entry => !isEffectivelyHidden(entry, objects, characters));
  const ids = shot?.subjectIds?.length ? shot.subjectIds : activeId ? [activeId] : [];
  return [...new Set(ids)].map(id => visible.find(entry => entry.id === id)
    ?? objects.find(entry => entry.id === id && !isEffectivelyHidden(entry, objects, characters))).filter(Boolean);
}

export function subjectsCenter(subjects) {
  if (!subjects.length) return null;
  const mean = axis => subjects.reduce((sum, entry) => sum + (entry[axis] ?? 0), 0) / subjects.length;
  // Characters are aimed at a set height; an object among them has a height of its own (camera-direction.js).
  const heights = subjects.filter(entry => entry.aimY !== undefined);
  return { x: mean('x'), y: mean('y'), z: mean('z'), rot: subjects[0].rot ?? 0,
    ...(heights.length === subjects.length ? { aimY: heights.reduce((sum, entry) => sum + entry.aimY, 0) / heights.length } : {}) };
}
