import { BufferAttribute, Color, CylinderGeometry, SRGBColorSpace, Vector3 } from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";

// The light the shades are drawn from, in the camera's own space: over its right shoulder.
const LIGHT = new Vector3(0.42, 0.84, 0.34).normalize();
const SHELL = 0.86, DARK = 0.46;

/** The lens along the sight, `length` deep around `z`, a little wider at its front. */
const lens = (front, back, length, z) => new CylinderGeometry(back, front, length, 40).rotateX(Math.PI / 2).translate(0, 0, z);
/** One part with its tone and its shade written into the vertices: the marker looks the same under every light. */
function painted(shape, tone) {
	const part = shape.index ? shape.toNonIndexed() : shape;
	if (part !== shape) shape.dispose();
	part.deleteAttribute("uv");
	part.computeVertexNormals();
	const { normal } = part.attributes, n = new Vector3(), shade = new Color();
	const colors = new Float32Array(normal.count * 3);
	for (let i = 0; i < normal.count; i++) {
		const v = tone * (0.76 + 0.24 * n.fromBufferAttribute(normal, i).dot(LIGHT));
		shade.setRGB(v, v, v, SRGBColorSpace).toArray(colors, i * 3);
	}
	part.setAttribute("color", new BufferAttribute(colors, 3));
	return part;
}

/**
 * The shot camera's body in metres: a box and its lens. No more than that: it is some forty
 * pixels wide on the screen. It looks down -Z and its eye, the origin, is inside the lens.
 */
export function shotCameraBody() {
	const parts = [
		painted(new RoundedBoxGeometry(0.15, 0.17, 0.24, 3, 0.012).translate(0, 0, 0.12), SHELL),
		painted(lens(0.075, 0.06, 0.13, -0.06), DARK),
	];
	const body = mergeGeometries(parts);
	for (const part of parts) part.dispose();
	return body;
}
