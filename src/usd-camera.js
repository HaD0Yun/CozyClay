// One shot's camera as a USDA layer: a single animated UsdGeomCamera sampled
// once per frame. USDA is plain text, so no USD library is needed to write it.
// The output is byte-compared with test/snapshots/arrival-camera.usda; any
// change to spacing or order here is a change to that file.

import { shotMetadata } from "./otio.js";
import { sampleAt } from "./sample-at.js";
import { DEFAULT_ASPECT_RATIO, DEFAULT_SENSOR_FORMAT, SENSOR_FORMATS } from "./shot.js";

const ATTRIBUTE_INDENT = "    ";
const SAMPLE_INDENT = "        ";
// UsdGeomCamera optical lengths are tenths of a stage unit; the stage unit is a metre.
const MM_PER_SCHEMA_UNIT = 100;

/** A number as USDA text: 15 significant digits, no trailing zeros, no -0. */
function usdNumber(value) {
	if (!Number.isFinite(value)) throw new TypeError(`USD value ${value} must be finite`);
	if (Math.abs(value) < 1e-12) return "0";
	return String(Number(value.toPrecision(15)));
}

const usdTuple = (values) => `(${values.map(usdNumber).join(", ")})`;

/** Unit quaternion (w, x, y, z) of an Euler with order YXZ: yaw on Y, pitch on X, roll on Z. */
function orientQuaternion(yaw, pitch, roll) {
	const cx = Math.cos(pitch / 2), sx = Math.sin(pitch / 2);
	const cy = Math.cos(yaw / 2), sy = Math.sin(yaw / 2);
	const cz = Math.cos(roll / 2), sz = Math.sin(roll / 2);
	return [
		cx * cy * cz + sx * sy * sz,
		sx * cy * cz + cx * sy * sz,
		cx * sy * cz - sx * cy * sz,
		cx * cy * sz - sx * sy * cz,
	];
}

function requireFinite(value, field, frame) {
	if (!Number.isFinite(value)) throw new TypeError(`Camera ${field} at frame ${frame} must be finite`);
	return value;
}

/** The camera of every frame of the shot, each one read from its own frame. */
function cameraFrames(scene, shot, startFrame, endFrame) {
	const frames = [];
	for (let frame = startFrame; frame <= endFrame; frame += 1) {
		const sample = sampleAt(scene, shot, frame);
		// The sampler clamps past the scene's end; repeating its last frame would
		// export a camera that silently freezes.
		if (sample.frame !== frame) throw new RangeError(`Camera frame ${frame} is outside the scene range`);
		const camera = sample.camera;
		if (!camera?.pos) throw new Error(`Shot has no camera at frame ${frame}`);
		const position = ["x", "y", "z"].map((axis) => requireFinite(camera.pos[axis], `pos.${axis}`, frame));
		const yaw = requireFinite(camera.yaw, "yaw", frame);
		const pitch = requireFinite(camera.pitch, "pitch", frame);
		const focalMm = requireFinite(camera.focalMm, "focalMm", frame);
		const roll = Number.isFinite(camera.rollDeg) ? (camera.rollDeg * Math.PI) / 180 : 0;
		frames.push({ frame, position, focalMm, orient: orientQuaternion(yaw, pitch, roll) });
	}
	return frames;
}

/** A default value from the first frame, then one time sample per frame. */
function animatedAttribute(declaration, frames, valueOf) {
	const lines = [`${ATTRIBUTE_INDENT}${declaration} = ${valueOf(frames[0])}`, `${ATTRIBUTE_INDENT}${declaration}.timeSamples = {`];
	for (const entry of frames) lines.push(`${SAMPLE_INDENT}${entry.frame}: ${valueOf(entry)},`);
	lines.push(`${ATTRIBUTE_INDENT}}`);
	return lines;
}

function apertures(scene, lens) {
	const vertical = lens.verticalApertureMm;
	if (!Number.isFinite(vertical)) throw new TypeError("Camera vertical aperture must be finite");
	const sensor = SENSOR_FORMATS[Object.hasOwn(SENSOR_FORMATS, lens.sensorId) ? lens.sensorId : DEFAULT_SENSOR_FORMAT];
	const ratio = scene.filmback?.aspectRatio;
	const aspect = Number.isFinite(ratio) && ratio > 0 ? ratio : DEFAULT_ASPECT_RATIO;
	return { vertical, horizontal: Math.min(sensor.widthMm, vertical * aspect) };
}

export function serializeUsdCamera(scene, shot) {
	const source = scene && typeof scene === "object" ? scene : {};
	const { lens, range } = shotMetadata(source, shot);
	const frames = cameraFrames(source, shot, range.startFrame, range.endFrame);
	const aperture = apertures(source, lens);
	const schemaLength = (mm) => usdNumber(mm / MM_PER_SCHEMA_UNIT);
	const attribute = (line) => `${ATTRIBUTE_INDENT}${line}`;
	const lines = [
		"#usda 1.0",
		"(",
		attribute('defaultPrim = "Camera"'),
		attribute("metersPerUnit = 1"),
		attribute('upAxis = "Y"'),
		attribute(`timeCodesPerSecond = ${usdNumber(range.fps)}`),
		attribute(`startTimeCode = ${usdNumber(range.startFrame)}`),
		attribute(`endTimeCode = ${usdNumber(range.endFrame)}`),
		")",
		"",
		"# UsdGeomCamera optical lengths are tenths of a stage unit. On this metre",
		"# stage the schema values are millimetres / 100; cozyclay:*Mm records the",
		"# authored millimetres explicitly.",
		'def Camera "Camera"',
		"{",
		...animatedAttribute("custom float cozyclay:focalLengthMm", frames, (entry) => usdNumber(entry.focalMm)),
		attribute(`custom float cozyclay:horizontalApertureMm = ${usdNumber(aperture.horizontal)}`),
		attribute(`custom string cozyclay:sensorId = ${JSON.stringify(String(lens.sensorId))}`),
		attribute(`custom float cozyclay:verticalApertureMm = ${usdNumber(aperture.vertical)}`),
		...animatedAttribute("float focalLength", frames, (entry) => schemaLength(entry.focalMm)),
		attribute(`float horizontalAperture = ${schemaLength(aperture.horizontal)}`),
		attribute('token projection = "perspective"'),
		attribute(`float verticalAperture = ${schemaLength(aperture.vertical)}`),
		...animatedAttribute("quatf xformOp:orient", frames, (entry) => usdTuple(entry.orient)),
		...animatedAttribute("double3 xformOp:translate", frames, (entry) => usdTuple(entry.position)),
		attribute('uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:orient"]'),
		"}",
	];
	return `${lines.join("\n")}\n`;
}
