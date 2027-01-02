import { Vector2, Vector3 } from "three";
import { PAGE } from "./scene-renderer.js";

// A page counts in pixels of its one window: how large a point is, where on the screen a shader stands. The editor
// draws a scene in views and pictures of every size. While one is drawn, its pixels are counted as if it were as high
// as the page a scene is told it has, so all of them show the same.
const POINT = /}\s*$/, HERE = /\bgl_FragCoord\b/g;
const VERTEX = "uniform vec3 pagePixel;\n";
const FRAGMENT = "uniform vec3 pagePixel;\n#define pageFragCoord vec4( ( gl_FragCoord.xy - pagePixel.xy ) * pagePixel.z, gl_FragCoord.zw )\n";

/** Everything of a scene whose look depends on the size of the picture. `roots` hold it all. */
export function pagePixels(roots) {
	const pixel = { value: new Vector3(0, 0, 1) }, points = new Set(), shaders = new Set(), size = new Vector2();
	for (const root of roots) root.traverse(node => {
		for (const surface of [node.material ?? []].flat()) {
			if (surface.isPointsMaterial) points.add(surface);
			else if (surface.isShaderMaterial && !surface.uniforms.pagePixel) {
				const sized = node.isPoints && POINT.test(surface.vertexShader), placed = !surface.isRawShaderMaterial && HERE.test(surface.fragmentShader);
				HERE.lastIndex = 0;
				if (!sized && !placed) continue;
				surface.uniforms.pagePixel = pixel;
				if (sized) surface.vertexShader = (surface.isRawShaderMaterial ? surface.vertexShader.replace(/(void\s+main\b)/, VERTEX + "$1") : VERTEX + surface.vertexShader).replace(POINT, "gl_PointSize /= pagePixel.z;\n}");
				if (placed) surface.fragmentShader = FRAGMENT + surface.fragmentShader.replace(HERE, "pageFragCoord");
				surface.needsUpdate = true;
				shaders.add(surface);
			}
		}
	});
	if (!points.size && !shaders.size) return null;
	/** A picture of this height in pixels, its lower left corner at x, y, is about to be drawn. Answers what ends it. */
	const fit = (gl, height, x = 0, y = 0) => {
		const before = pixel.value.clone(), ratio = gl.getPixelRatio(), canvas = gl.getSize(size).y * ratio, sizes = [...points].map(surface => [surface, surface.size]);
		pixel.value.set(x, y, PAGE.height / height);
		// three sizes points by the height of its canvas, whatever it draws into.
		for (const [surface, own] of sizes) surface.size = own * (surface.sizeAttenuation ? height / canvas : height / PAGE.height / ratio);
		return () => {
			pixel.value.copy(before);
			for (const [surface, own] of sizes) surface.size = own;
		};
	};
	/** A step into a texture is about to be drawn: that has its corner at 0, 0, wherever the picture stands on the canvas. */
	fit.inTexture = () => {
		const { x, y } = pixel.value;
		pixel.value.x = pixel.value.y = 0;
		return () => { pixel.value.x = x; pixel.value.y = y; };
	};
	return fit;
}
