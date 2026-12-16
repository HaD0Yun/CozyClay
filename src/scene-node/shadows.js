import {
	Box3, DynamicDrawUsage, InstancedBufferAttribute, InstancedMesh, Matrix4, Object3D,
	PlaneGeometry, ShaderMaterial, UniformsLib, UniformsUtils, Vector3,
} from "three";
import { followSet } from "../stage-shadow-fit.js";

// Directional shadows are opt-in. Reuse the editor's moving, texel-snapped
// shadow camera so the author does not have to fit a fixed box by hand.
export function shadows(sun, casters, receivers = []) {
	if (!sun?.isDirectionalLight) throw new TypeError("shadows needs a THREE.DirectionalLight");
	sun.castShadow = true;
	if (!Object.hasOwn(sun.shadow, "updateMatrices")) followSet(sun);
	function enable(roots, cast) {
		for (const root of [roots].flat()) root.traverse(node => {
			if (!node.isMesh || node.userData.beautyOnly) return;
			node.receiveShadow = true;
			const transparent = Array.isArray(node.material) ? node.material.every(m => m.transparent) : node.material?.transparent;
			if (cast && !transparent) node.castShadow = true;
		});
	}
	enable(casters, true);
	enable(receivers, false);
	return sun;
}

function shadowMaterial() {
	return new ShaderMaterial({
		transparent: true, depthWrite: false, fog: true,
		uniforms: { ...UniformsUtils.clone(UniformsLib.fog), cozySketch: { value: false } },
		vertexShader: `
			#include <fog_pars_vertex>
			attribute float strength;
			varying vec3 footprint;
			void main() {
				footprint = vec3(uv * 2. - 1., strength);
				vec4 mvPosition = modelViewMatrix * instanceMatrix * vec4(position, 1.);
				gl_Position = projectionMatrix * mvPosition;
				#include <fog_vertex>
			}
		`,
		fragmentShader: `
			#include <fog_pars_fragment>
			uniform bool cozySketch;
			varying vec3 footprint;
			void main() {
				if (cozySketch) discard;
				float alpha = footprint.z * (1. - smoothstep(.18, 1., length(footprint.xy)));
				gl_FragColor = vec4(.012, .01, .024, alpha);
				#include <tonemapping_fragment>
				#include <colorspace_fragment>
				#include <fog_fragment>
			}
		`,
	});
}

// A single transparent draw per parent, including animated shadows. Parent
// transforms and editor duplicates move the batch without rebuilding it.
function batch(parent, handles, material) {
	const plane = new PlaneGeometry(2, 2).rotateX(-Math.PI / 2);
	const strength = new InstancedBufferAttribute(new Float32Array(handles.length), 1);
	plane.setAttribute("strength", strength.setUsage(DynamicDrawUsage));
	const mesh = new InstancedMesh(plane, material, handles.length);
	mesh.instanceMatrix.setUsage(DynamicDrawUsage);
	mesh.userData.beautyOnly = true;
	mesh.frustumCulled = false;
	mesh.renderOrder = -1;
	// Helpers must not intercept a pick or expand the editor's selection box.
	mesh.raycast = () => {};
	mesh.boundingBox = new Box3();
	parent.add(mesh);
	const transform = new Matrix4();
	return () => {
		let count = 0;
		for (const { handle, size } of handles) {
			if (!handle.visible || handle.opacity <= 0 || !handle.scale.x || !handle.scale.z) continue;
			handle.updateMatrix();
			mesh.setMatrixAt(count, transform.copy(handle.matrix).scale(size));
			strength.setX(count++, handle.opacity);
		}
		mesh.count = count;
		mesh.visible = count > 0;
		if (count) {
			mesh.instanceMatrix.needsUpdate = true;
			strength.needsUpdate = true;
		}
	};
}

export function contactShadows() {
	const groups = new Map();
	let updates;
	function contactShadow(parent, radiusX = 1, radiusZ = radiusX, opacity = .5) {
		if (updates) throw new Error("Create contact shadows in build and animate their transforms in frame");
		if (!parent?.isObject3D) throw new TypeError("contactShadow needs a THREE.Object3D parent");
		if (![radiusX, radiusZ, opacity].every(Number.isFinite) || radiusX <= 0 || radiusZ <= 0 || opacity < 0 || opacity > 1) {
			throw new RangeError("contactShadow needs positive radii and opacity between 0 and 1");
		}
		const handle = new Object3D();
		handle.position.y = .01;
		handle.opacity = opacity;
		if (!groups.has(parent)) groups.set(parent, []);
		groups.get(parent).push({ handle, size: new Vector3(radiusX, 1, radiusZ) });
		return handle;
	}
	function finish() {
		updates = [];
		if (!groups.size) return;
		const material = shadowMaterial();
		for (const [parent, handles] of groups) updates.push(batch(parent, handles, material));
		groups.clear();
		return () => { for (const update of updates) update(); };
	}
	return { contactShadow, finish };
}
