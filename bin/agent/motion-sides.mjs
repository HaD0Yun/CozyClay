// Facts of a motion the Studio model would otherwise work out by thought (rule 4), computed from the clip:
//   sidesOf(clip, prop, rows)  per contact row of one prop (src/lowvis/studio/contacts.js contactsOf), the world side of
//                              the prop the body part meets (top, under, or the face toward +x, -x, +z or -z of the
//                              world) and where that body's hips are from the prop's middle (world direction and metres),
//                              read on every frame of the row: a side or direction that changes over the row is listed in
//                              the order it first shows, the distance as its least and most. The side is the face of the
//                              prop's box nearest the row's place (the place `contacts` tells), as that face looks in the
//                              world on each frame
//   sideLine(label, sides)     one line of them for the agent, at most ROWS rows
//   travelsOf(clip)            the floor region each body crosses: [{ id, x: [min, max], z: [min, max] }] (metres)
// Only geometry and ids: no object kinds or names. Every answer is the kernel's (cc-kernel told.rs told.sidesOf, sideLine,
// travelsOf over cc-told agent/motion_sides.rs), one synchronous call of the kernel module each.
import { kernelResult, loadKernelWasm } from "../../src/kernel/kernel-wasm.js";
import { fromKernel, toKernel } from "../../src/kernel/lowvis-studio.js";

// loaded with this file; where it does not load, every call throws that reason (no JS answer in its place)
let kernel = null, reason = null;
try { kernel = await loadKernelWasm(); } catch (error) { reason = `the kernel module did not load: ${error?.message ?? error}`; }
const call = request => { if (!kernel) throw new Error(reason); return kernel.call(request); };
const told = (method, params) => fromKernel(kernelResult(call({ method, params: toKernel(params) })));

export const sidesOf = (clip, prop, rows) => told("told.sidesOf", { clip, prop, rows }).sides;

/** One line: per row the body part, the world side of the object it meets, and where the body's hips are from its middle. */
export const sideLine = (label, sides) => told("told.sideLine", { label, sides }).line;

export const travelsOf = clip => told("told.travelsOf", { clip: clip ?? null }).travels;
