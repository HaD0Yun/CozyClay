import * as THREE from "three";

const sameMotionIntent = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const emptyMotionLayer = id => ({ id, take: null, fullTake: null, ikKeys: [], ikPins: [], ikPinResiduals: [], committedIkEdits: [], takeRecipe: null, takeVersions: [] });
const keyVector = p => ({ x: p.x, y: p.y, z: p.z });
const keyQuaternion = q => ({ ...keyVector(q), w: q.w });
function encodeMotionKeys(keys) {
	return [...keys].sort(([a], [b]) => a - b).map(([frame, tracks]) => ({ frame, tracks: Object.fromEntries([...tracks].map(([track, key]) => [track, {
		...(key.q ? { q: key.q.map(keyQuaternion) } : {}), ...(key.p ? { p: keyVector(key.p) } : {}),
		...(key.baseQ ? { baseQ: key.baseQ.map(keyQuaternion) } : {}), ...(key.basePos ? { basePos: keyVector(key.basePos) } : {}),
		...(key.chainP ? { chainP: key.chainP.map(keyVector) } : {}), ...(key.keepTranslations ? { keepTranslations: true } : {}),
		...(key.correctionRange ? { correctionRange: { start: key.correctionRange.start, end: key.correctionRange.end } } : {}),
		...(key.blend != null ? { blend: key.blend } : {}),
		...(key.pin ? { pin: key.pin } : {}),
		...(key.fix ? { fix: { ...key.fix } } : {}),
	}])) }));
}
// A saved key, pin or residual the Studio cannot read (written by another tool, or a hand edit) is left out when the
// layer is read (decoded, or a saved row encoded again), as scenes.js normalizeIkEdits leaves out a row of the wrong
// kind; a row the Studio can read comes out as before.
const finite = (value, names) => value !== null && typeof value === "object" && names.every(name => Number.isFinite(value[name]));
function decodeMotionKeys(rows) {
	const q = value => (finite(value, ["x", "y", "z", "w"]) ? new THREE.Quaternion(value.x, value.y, value.z, value.w).normalize() : null);
	const p = value => (finite(value, ["x", "y", "z"]) ? new THREE.Vector3(value.x, value.y, value.z) : null);
	const all = (list, read) => { const out = Array.isArray(list) ? list.map(read) : null; return out && !out.includes(null) ? out : null; };
	const readable = row => row !== null && typeof row === "object" && Number.isFinite(row.frame) && row.tracks !== null && typeof row.tracks === "object";
	return new Map((rows ?? []).filter(readable).map(row => [row.frame, new Map(Object.entries(row.tracks).filter(([, key]) => key !== null && typeof key === "object").map(([track, key]) => [track, {
		q: key.q ? all(key.q, q) : null, p: key.p ? p(key.p) : null,
		...(key.baseQ && all(key.baseQ, q) ? { baseQ: all(key.baseQ, q) } : {}), ...(key.basePos && p(key.basePos) ? { basePos: p(key.basePos) } : {}),
		...(key.chainP && all(key.chainP, p) ? { chainP: all(key.chainP, p) } : {}), ...(key.keepTranslations ? { keepTranslations: true } : {}),
		...(key.correctionRange ? { correctionRange: { start: key.correctionRange.start, end: key.correctionRange.end } } : {}),
		...(key.blend != null ? { blend: key.blend } : {}),
		...(key.pin ? { pin: key.pin } : {}),
		...(key.fix ? { fix: { ...key.fix } } : {}),
	}]))]));
}
function cloneRangePin(pin) {
	return {
		...pin,
		target: pin.target.space === "world"
			? { space: "world", position: [...pin.target.position] }
			: { space: "object", objectId: pin.target.objectId, local: [...pin.target.local] },
	};
}
const numbers = (list, count) => Array.isArray(list) && list.length === count && list.every(Number.isFinite);
const readablePin = pin => pin !== null && typeof pin === "object" && typeof pin.id === "string" && pin.target !== null && typeof pin.target === "object"
	&& (pin.target.space === "world" ? numbers(pin.target.position, 3) : typeof pin.target.objectId === "string" && numbers(pin.target.local, 3));
const readableResidual = row => Array.isArray(row) && typeof row[0] === "string" && (row[1] == null || (Array.isArray(row[1]) && row[1].every(entry => entry !== null && typeof entry === "object")));
const listOf = values => (values instanceof Map ? [...values.values()] : Array.isArray(values) ? values : []);
const entriesOf = values => (values instanceof Map ? [...values.entries()] : Array.isArray(values) ? values : []);
function encodeRangePins(pins) {
	return listOf(pins).filter(readablePin).map(cloneRangePin);
}
function decodeRangePins(rows) {
	return new Map(listOf(rows).filter(readablePin).map((pin) => [pin.id, cloneRangePin(pin)]));
}
function encodeRangePinResiduals(values) {
	return entriesOf(values).filter(readableResidual).map(([id, entries]) => [id, (entries ?? []).map((entry) => ({ ...entry }))]);
}
function decodeRangePinResiduals(rows) {
	return new Map(entriesOf(rows).filter(readableResidual).map(([id, entries]) => [id, (entries ?? []).map((entry) => ({ ...entry }))]));
}

export { sameMotionIntent, emptyMotionLayer, encodeMotionKeys, decodeMotionKeys, cloneRangePin, encodeRangePins, decodeRangePins, encodeRangePinResiduals, decodeRangePinResiduals };
