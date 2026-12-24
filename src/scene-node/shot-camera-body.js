import { BoxGeometry, BufferAttribute, CircleGeometry, Color, CylinderGeometry, SRGBColorSpace, Vector3 } from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";

// The light the shades are drawn from, in the camera's own space: over its right shoulder.
const LIGHT = new Vector3(0.42, 0.84, 0.34).normalize();
const SHELL = 0.86, PANEL = 0.7, GRIP = 0.46, DARK = 0.36, GLASS = 0.16;

const box = (w, h, d, x, y, z, r = 0) => (r ? new RoundedBoxGeometry(w, h, d, 3, r) : new BoxGeometry(w, h, d)).translate(x, y, z);
/** A round part along the sight, `length` deep around `z`. */
const barrel = (radius, length, z, x = 0, y = 0) => new CylinderGeometry(radius, radius, length, 28).rotateX(Math.PI / 2).translate(x, y, z);
/** The open hood before the lens: wider at the front, in the shape of a picture. */
const hood = () => new CylinderGeometry(0.082, 0.128, 0.075, 4, 1, true).rotateY(Math.PI / 4).rotateX(-Math.PI / 2).scale(1.12, 0.8, 1).translate(0, 0, -0.127);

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

/** The shot camera's body in metres: it looks down -Z and its eye, the origin, is inside the lens. */
export function shotCameraBody() {
	const parts = [
		painted(box(0.13, 0.17, 0.23, 0, 0, 0.135, 0.014), SHELL),
		painted(box(0.012, 0.1, 0.14, 0.066, 0.008, 0.14, 0.005), PANEL),
		painted(box(0.1, 0.13, 0.06, 0, -0.005, 0.272, 0.01), DARK), // battery
		painted(barrel(0.066, 0.022, 0.012), GRIP), // mount
		painted(barrel(0.052, 0.1, -0.045), DARK),
		painted(barrel(0.058, 0.024, -0.028), GRIP), // focus ring
		painted(barrel(0.058, 0.014, -0.066), GRIP),
		painted(new CircleGeometry(0.044, 28).rotateY(Math.PI).translate(0, 0, -0.0965), GLASS),
		painted(hood(), DARK),
		painted(box(0.026, 0.05, 0.024, 0, 0.108, 0.07), GRIP), // handle
		painted(box(0.026, 0.05, 0.024, 0, 0.108, 0.2), GRIP),
		painted(box(0.032, 0.024, 0.19, 0, 0.142, 0.13, 0.01), SHELL),
		painted(box(0.046, 0.046, 0.12, -0.094, 0.062, 0.14, 0.01), DARK), // viewfinder
		painted(barrel(0.027, 0.05, 0.222, -0.094, 0.062), GRIP),
	];
	const body = mergeGeometries(parts);
	for (const part of parts) part.dispose();
	return body;
}
