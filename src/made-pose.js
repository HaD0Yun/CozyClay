// The poses of a made card (made-card-file.js): every record of a group in the frame of its root, and back.
// Scene records are flat: each one's x, y, z and XYZ Euler degrees (rotX, rot, rotZ) are its own world pose, its
// parent only moves it along (scene-objects.js). The card frame stands on the root's floor point (x, z) and turns
// with the root's yaw, so a card keeps the root's height, tilt and every child's pose relative to it, and a place
// at { x, y?, z, rot } puts it back anywhere. Pure: no three.js (its Euler order is the renderer's, XYZ).

const DEG = Math.PI / 180;
const ROUND = 1e6;
const round = value => { const out = Math.round(value * ROUND) / ROUND; return out === 0 ? 0 : out; };
const wrap = deg => { const out = ((((deg + 180) % 360) + 360) % 360) - 180; return round(out); };
const num = value => (Number.isFinite(Number(value)) ? Number(value) : 0);

// quaternions are [x, y, z, w]
function fromEuler(rotX, rot, rotZ) {
	const [c1, c2, c3] = [rotX, rot, rotZ].map(deg => Math.cos((deg * DEG) / 2));
	const [s1, s2, s3] = [rotX, rot, rotZ].map(deg => Math.sin((deg * DEG) / 2));
	return [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3];
}
const multiply = ([ax, ay, az, aw], [bx, by, bz, bw]) => [
	ax * bw + aw * bx + ay * bz - az * by,
	ay * bw + aw * by + az * bx - ax * bz,
	az * bw + aw * bz + ax * by - ay * bx,
	aw * bw - ax * bx - ay * by - az * bz,
];
const yawQuat = deg => [0, Math.sin((deg * DEG) / 2), 0, Math.cos((deg * DEG) / 2)];

// The XYZ Euler triple of q nearest `near` (every orientation has two: (x, y, z) and (x+180, 180-y, z+180)), so a
// plain yaw of 170 stays a yaw and does not read as "rotX 180, rot 10, rotZ 180".
function toEuler([x, y, z, w], near) {
	const m11 = 1 - 2 * (y * y + z * z), m12 = 2 * (x * y - z * w), m13 = 2 * (x * z + y * w);
	const m22 = 1 - 2 * (x * x + z * z), m23 = 2 * (y * z - x * w), m32 = 2 * (y * z + x * w), m33 = 1 - 2 * (x * x + y * y);
	const ry = Math.asin(Math.max(-1, Math.min(1, m13)));
	const [rx, rz] = Math.abs(m13) < 0.9999999 ? [Math.atan2(-m23, m33), Math.atan2(-m12, m11)] : [Math.atan2(m32, m22), 0];
	const a = [rx / DEG, ry / DEG, rz / DEG].map(wrap), b = [a[0] + 180, 180 - a[1], a[2] + 180].map(wrap);
	const distance = triple => triple.reduce((sum, value, i) => sum + Math.abs(wrap(value - near[i])), 0);
	const [rotX, rot, rotZ] = distance(b) < distance(a) ? b : a;
	return { rotX, rot, rotZ };
}

/** The yaw (degrees) of a record's orientation: its turn about the vertical (swing-twist about +Y). */
function yawOf(record) {
	const [, qy, , qw] = fromEuler(num(record.rotX), num(record.rot), num(record.rotZ));
	return wrap((2 * Math.atan2(qy, qw)) / DEG);
}

/** One record's pose moved by the frame change: from world (fx, fz, yaw) to (tx, ty offset, tz, yaw'). */
function carry(record, from, to) {
	const dx = num(record.x) - from.x, dz = num(record.z) - from.z, turn = (to.yaw - from.yaw) * DEG;
	const cos = Math.cos(turn), sin = Math.sin(turn);
	const q = multiply(yawQuat(to.yaw - from.yaw), fromEuler(num(record.rotX), num(record.rot), num(record.rotZ)));
	const near = [num(record.rotX), num(record.rot) + to.yaw - from.yaw, num(record.rotZ)];
	return { ...record, x: round(to.x + cos * dx + sin * dz), y: round(num(record.y) + to.dy), z: round(to.z - sin * dx + cos * dz), ...toEuler(q, near) };
}

/** The records (the root first) in the root's frame: the root on x = z = 0 facing yaw 0, its height and tilt kept. */
export function toRootFrame(records) {
	const root = records[0];
	const from = { x: num(root.x), z: num(root.z), yaw: yawOf(root) };
	return records.map(record => carry(record, from, { x: 0, z: 0, dy: 0, yaw: 0 }));
}

/** Root-frame records put at { x, y?, z, rot }: the root's floor point and yaw; y, when given, is the root's height. */
export function fromRootFrame(records, position = {}) {
	const root = records[0], y = Number(position.y);
	const to = { x: num(position.x), z: num(position.z), yaw: num(position.rot), dy: Number.isFinite(y) ? y - num(root.y) : 0 };
	return records.map(record => carry(record, { x: 0, z: 0, yaw: 0 }, to));
}
