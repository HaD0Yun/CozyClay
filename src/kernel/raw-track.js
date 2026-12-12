// The raw track (cozyclay.raw-track.v1) and the raw take install, answered by the kernel: the viewport module's
// `motion.rawTrack.encode`, `motion.rawTrack.decode` and `motion.v4.install` (crate cc-viewport raw_track.rs, over
// cc-told's codec port, cc-motion v3/bound/raw_out.rs decodeRawTrack and cc-view's placedTake). One synchronous JSON
// call each; arrays cross as number lists and come back typed as the track store and the editor keep them.
// The encoded track: a RawTrack (a world-frame take v3) as JSON, its numbers as little-endian Float32 bytes in base64;
// the track store sends it to the editor (motion.v4.install) and the document keeps it at motionTake.spec.raw. scale
// (1 when left out): the track is of a body of that scale. An object track is { pos, quat } (Float32), with vis (one
// byte per frame, 1 shown, 0 hidden) when the take shows or hides the object, or { vis } alone.
import { loadViewWasm } from "./view-wasm.js";

let kernel = null;
let reason = null;

try {
	kernel = await loadViewWasm();
} catch (error) {
	// no JS answers in its place: every call below throws this reason
	reason = `the kernel's raw track did not load: ${error?.message ?? error}`;
}

function ask(method, params) {
	if (!kernel) throw new Error(reason ?? "the kernel's raw track did not load");
	return kernel.view(method, params);
}

const OBJECT_ARRAYS = { pos: Float32Array, quat: Float32Array, world: Uint8Array, vis: Uint8Array };
const plainArray = v => (ArrayBuffer.isView(v) ? Array.from(v) : v);
const plainObjects = objects => Object.fromEntries(Object.entries(objects ?? {}).map(([id, track]) => [id, Object.fromEntries(Object.entries(track ?? {}).map(([k, v]) => [k, plainArray(v)]))]));
const typedObjects = objects => Object.fromEntries(Object.entries(objects ?? {}).map(([id, track]) => [id, Object.fromEntries(Object.entries(track).map(([k, v]) => [k, OBJECT_ARRAYS[k] ? OBJECT_ARRAYS[k].from(v) : v]))]));
const typed = take => ({ ...take, rot: Float32Array.from(take.rot), hips: Float32Array.from(take.hips), objects: typedObjects(take.objects) });

/** codec.js encodeRawTrack: RawTrack -> EncodedRawTrack. */
export function encodeRawTrack(raw) {
	return ask("motion.rawTrack.encode", { raw: { ...raw, rot: plainArray(raw.rot), hips: plainArray(raw.hips), objects: plainObjects(raw.objects) } });
}

/** codec.js decodeRawTrack: EncodedRawTrack on skeleton sk -> RawTrack; throws RAW_TRACK_INVALID: <reason> when it does not fit sk. */
export function decodeRawTrack(encoded, sk) {
	return typed(ask("motion.rawTrack.decode", { encoded: encoded ?? null, model: sk.model }));
}

/**
 * install-action.js run(): the take v3 a raw track installs as on a character ({ model, x, y, z, rot }), named `name`,
 * standing `bodyScale` (figure.js bodyScale(character)) of a look whose body is `lookBody`, with scale `scale`:
 * { take } (the take with `frames`, arrays typed) or { refused: { code, message } }.
 */
export function installRawTake({ raw, character, name, bodyScale, lookBody, label, lowvis }) {
	const placement = { position: [character.x ?? 0, character.y ?? 0, character.z ?? 0], yaw: character.rot ?? 0 };
	const answer = ask("motion.v4.install", { raw: raw ?? null, model: character.model ?? null, name, placement, bodyScale, lookBody, scale: character.scale ?? 1, ...(label === undefined ? {} : { label }), ...(lowvis === undefined ? {} : { lowvis }) });
	return answer.take ? { take: typed(answer.take) } : answer;
}
