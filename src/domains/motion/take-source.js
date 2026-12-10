// What a saved take v3 is: the motion spec, the character placement and the scene as the
// compiler saw it (motionScene boxes), never the baked Float32 arrays. Compiling is
// deterministic, so compiling the source again rebuilds the same bones: this follows the
// motion.compile install path step for step (pipeline compileSpec, then bakeTake). Searched
// open parameters are already resolved in the stored spec, so no search runs again.
// A take compiled for a body of another size than its rig's own (commands/motion3-scale.js) keeps that size in its
// source (scale), and compiles back on the rig at that size: the same bones, places and object tracks. A raw track
// keeps its size in spec.raw (motion-v4/track/codec.js).
// The kernel checks a saved source and writes what a scene saves (src/kernel/motion-kernel.js normalizeTakeSource,
// savedTakeSource) and compiles a raw track (compileRawTakeSource); what stays here needs the compiler of src/motion3:
// a source's scene boxes (motionScene) and a spec's compile.
import { compileSpec } from "../../motion3/pipeline.js";
import { bakeTake } from "../../motion3/take.js";
import { motionScene } from "../../kernel/motion-v3.js";
import { skeletonAt, ownSize, unitTake } from "../../motion3/rigs/posted.js";
import { compileRawTakeSource } from "../../kernel/motion-kernel.js";
export { renderTakeEdit } from "../../kernel/rig-kernel.js";

const TAKE_SCHEMA = "cozyclay.take.v3";
const TIMELINE_FPS = 24;
const isTakeV3 = motion => motion?.schema === TAKE_SCHEMA;
const plain = value => Boolean(value) && typeof value === "object" && !Array.isArray(value);
/** { scale } of a source whose compiled take was made for another size than its rig's own, else {}. */
const sizeOf = ({ scale, spec }) => (!spec?.raw && Number.isFinite(scale) && !ownSize(scale) ? { scale } : {});

/** The JSON source of an installed take v3 (null for any other motion). Skills, anchors and
 * hinges may read any scene object, so the whole compile scene is kept. */
export function takeSource(take, sceneObjects = []) {
	if (!isTakeV3(take) || !plain(take.spec)) return null;
	return structuredClone({ schema: TAKE_SCHEMA, rig: take.rig, spec: take.spec, ...sizeOf(take),
		placement: { position: take.placement?.position ?? [0, 0, 0], yaw: take.placement?.yaw ?? 0 }, scene: { ...motionScene(sceneObjects), ...(plain(take.people) ? { people: take.people } : {}) } });
}

/** Compile a source back into the installed take (with `frames`, as motion.compile installs it).
 * Leniently: a field a later, stricter validator does not know never blocks loading a saved take. */
export function compileTakeSource(source) {
	if (source?.spec?.raw) return compileRawTakeSource(source) ?? null;
	const size = sizeOf(source ?? {}).scale ?? 1, sk = skeletonAt(source?.rig, size);
	if (!sk || !plain(source.spec)) return null;
	const { out } = compileSpec({ fps: TIMELINE_FPS, ...source.spec }, { sk, scene: source.scene ?? { objects: {} } }, { lenient: true });
	const take = unitTake(bakeTake(sk, out, source.placement, { spec: source.spec, prompt: source.spec.label ?? "" }), source.rig, size);
	return { ...take, frames: take.frameCount };
}
