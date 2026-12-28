import * as THREE from "three";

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
function decodeMotionKeys(rows) {
	const q = value => new THREE.Quaternion(value.x, value.y, value.z, value.w).normalize();
	const p = value => new THREE.Vector3(value.x, value.y, value.z);
	return new Map(rows.map(row => [row.frame, new Map(Object.entries(row.tracks).map(([track, key]) => [track, {
		q: key.q?.map(q) ?? null, p: key.p ? p(key.p) : null,
		...(key.baseQ ? { baseQ: key.baseQ.map(q) } : {}), ...(key.basePos ? { basePos: p(key.basePos) } : {}),
		...(key.chainP ? { chainP: key.chainP.map(p) } : {}), ...(key.keepTranslations ? { keepTranslations: true } : {}),
		...(key.correctionRange ? { correctionRange: { start: key.correctionRange.start, end: key.correctionRange.end } } : {}),
		...(key.blend != null ? { blend: key.blend } : {}),
		...(key.pin ? { pin: key.pin } : {}),
		...(key.fix ? { fix: { ...key.fix } } : {}),
	}]))]));
}

export { encodeMotionKeys, decodeMotionKeys };
