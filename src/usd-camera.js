// USD camera export. USDA is plain text, so this module has no USD
// dependency: it writes one animated UsdGeomCamera for a single shot.

import { shotMetadata } from "./otio.js";
import { sampleAt } from "./sample-at.js";
import { DEFAULT_ASPECT_RATIO, DEFAULT_SENSOR_FORMAT, SENSOR_FORMATS } from "./shot.js";

const ATTRIBUTE_INDENT = "    ";
const SAMPLE_INDENT = "        ";
// UsdGeomCamera optical lengths are tenths of a stage unit; the stage is in metres.
const MM_TO_SCHEMA = 1 / 100;

function usdNumber(value) {
	if (!Number.isFinite(value)) throw new TypeError("USD number must be finite");
	if (Math.abs(value) < 1e-12) return "0";
	const rounded = Number(value.toPrecision(15));
	return String(Object.is(rounded, -0) ? 0 : rounded);
}

function usdTuple(values) {
	return `(${values.map(usdNumber).join(", ")})`;
}

function requireFinite(value, field, frame) {
	if (!Number.isFinite(value)) {
		throw new TypeError(`Camera ${field} at frame ${frame} must be finite`);
	}
	return value;
}

// Same rotation as Three's Euler(pitch, yaw, roll, "YXZ"): qY(yaw) * qX(pitch) * qZ(roll),
// returned real part first.
function orientQuaternion(yaw, pitch, roll) {
	const cy = Math.cos(yaw / 2), sy = Math.sin(yaw / 2);
	const cp = Math.cos(pitch / 2), sp = Math.sin(pitch / 2);
	const cr = Math.cos(roll / 2), sr = Math.sin(roll / 2);
	// qY * qX
	const w1 = cy * cp;
	const x1 = cy * sp;
	const y1 = sy * cp;
	const z1 = -sy * sp;
	// (qY * qX) * qZ
	return [
		w1 * cr - z1 * sr,
		x1 * cr + y1 * sr,
		y1 * cr - x1 * sr,
		w1 * sr + z1 * cr,
	];
}

function cameraSamples(scene, shot, startFrame, endFrame) {
	const samples = [];
	for (let frame = startFrame; frame <= endFrame; frame += 1) {
		const sample = sampleAt(scene, shot, frame);
		if (sample?.frame !== frame) {
			throw new RangeError(`Camera frame ${frame} is outside the scene range`);
		}
		const camera = sample.camera;
		if (!camera || !camera.pos) {
			throw new Error(`Shot has no camera at frame ${frame}`);
		}
		const x = requireFinite(camera.pos.x, "pos.x", frame);
		const y = requireFinite(camera.pos.y, "pos.y", frame);
		const z = requireFinite(camera.pos.z, "pos.z", frame);
		const yaw = requireFinite(camera.yaw, "yaw", frame);
		const pitch = requireFinite(camera.pitch, "pitch", frame);
		const focalMm = requireFinite(camera.focalMm, "focalMm", frame);
		const rollDeg = Number.isFinite(camera.rollDeg) ? camera.rollDeg : 0;
		samples.push({
			frame,
			translate: [x, y, z],
			orient: orientQuaternion(yaw, pitch, rollDeg * Math.PI / 180),
			focalMm,
		});
	}
	return samples;
}

function apertures(scene, lens) {
	const aspect = Number.isFinite(scene.filmback?.aspectRatio) && scene.filmback.aspectRatio > 0
		? scene.filmback.aspectRatio
		: DEFAULT_ASPECT_RATIO;
	const sensor = SENSOR_FORMATS[lens.sensorId] ?? SENSOR_FORMATS[DEFAULT_SENSOR_FORMAT];
	const verticalMm = lens.verticalApertureMm;
	if (!Number.isFinite(verticalMm)) throw new TypeError("verticalApertureMm must be finite");
	const horizontalMm = Math.min(sensor.widthMm, verticalMm * aspect);
	return { horizontalMm, verticalMm };
}

function animatedAttribute(lines, declaration, samples, format) {
	lines.push(`${ATTRIBUTE_INDENT}${declaration} = ${format(samples[0])}`);
	lines.push(`${ATTRIBUTE_INDENT}${declaration}.timeSamples = {`);
	for (const sample of samples) {
		lines.push(`${SAMPLE_INDENT}${sample.frame}: ${format(sample)},`);
	}
	lines.push(`${ATTRIBUTE_INDENT}}`);
}

export function serializeUsdCamera(scene, shot) {
	const source = scene && typeof scene === "object" ? scene : {};
	const { lens, range } = shotMetadata(source, shot);
	const { startFrame, endFrame, fps } = range;
	const samples = cameraSamples(source, shot, startFrame, endFrame);
	const { horizontalMm, verticalMm } = apertures(source, lens);

	const lines = [
		"#usda 1.0",
		"(",
		`${ATTRIBUTE_INDENT}defaultPrim = "Camera"`,
		`${ATTRIBUTE_INDENT}metersPerUnit = 1`,
		`${ATTRIBUTE_INDENT}upAxis = "Y"`,
		`${ATTRIBUTE_INDENT}timeCodesPerSecond = ${usdNumber(fps)}`,
		`${ATTRIBUTE_INDENT}startTimeCode = ${usdNumber(startFrame)}`,
		`${ATTRIBUTE_INDENT}endTimeCode = ${usdNumber(endFrame)}`,
		")",
		"",
		"# UsdGeomCamera optical lengths are tenths of a stage unit. On this metre",
		"# stage the schema values are millimetres / 100; cozyclay:*Mm records the",
		"# authored millimetres explicitly.",
		'def Camera "Camera"',
		"{",
	];
	animatedAttribute(lines, "custom float cozyclay:focalLengthMm", samples, (sample) => usdNumber(sample.focalMm));
	lines.push(`${ATTRIBUTE_INDENT}custom float cozyclay:horizontalApertureMm = ${usdNumber(horizontalMm)}`);
	lines.push(`${ATTRIBUTE_INDENT}custom string cozyclay:sensorId = ${JSON.stringify(String(lens.sensorId))}`);
	lines.push(`${ATTRIBUTE_INDENT}custom float cozyclay:verticalApertureMm = ${usdNumber(verticalMm)}`);
	animatedAttribute(lines, "float focalLength", samples, (sample) => usdNumber(sample.focalMm * MM_TO_SCHEMA));
	lines.push(`${ATTRIBUTE_INDENT}float horizontalAperture = ${usdNumber(horizontalMm * MM_TO_SCHEMA)}`);
	lines.push(`${ATTRIBUTE_INDENT}token projection = "perspective"`);
	lines.push(`${ATTRIBUTE_INDENT}float verticalAperture = ${usdNumber(verticalMm * MM_TO_SCHEMA)}`);
	animatedAttribute(lines, "quatf xformOp:orient", samples, (sample) => usdTuple(sample.orient));
	animatedAttribute(lines, "double3 xformOp:translate", samples, (sample) => usdTuple(sample.translate));
	lines.push(`${ATTRIBUTE_INDENT}uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:orient"]`);
	lines.push("}");
	return `${lines.join("\n")}\n`;
}
