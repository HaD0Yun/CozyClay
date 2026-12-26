import {
	Color, Data3DTexture, LinearFilter, LinearMipmapLinearFilter, MeshStandardMaterial, RedFormat, RepeatWrapping, Vector3,
} from "three";

// One tile per scene, allocated only on first use. Mesh-local coordinates
// keep the grain still on moving parts, even on geometry without UVs.
function noiseVolume() {
	const size = 32, data = new Uint8Array(size ** 3);
	let seed = 1;
	for (let i = 0; i < data.length; i++) {
		seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
		data[i] = seed >>> 24;
	}
	const map = new Data3DTexture(data, size, size, size);
	map.format = RedFormat;
	map.wrapS = map.wrapT = map.wrapR = RepeatWrapping;
	map.magFilter = LinearFilter;
	map.minFilter = LinearMipmapLinearFilter;
	map.generateMipmaps = true;
	map.needsUpdate = true;
	return map;
}

class DetailMaterial extends MeshStandardMaterial {
	copy(other) {
		super.copy(other);
		this.grainMap = other.grainMap;
		this.grain = other.grain;
		this.grainScale = other.grainScale?.clone?.() ?? other.grainScale;
		this.mottle = other.mottle?.clone();
		this.soft = other.soft;
		return this;
	}

	customProgramCacheKey() {
		return "scene-detail:" + Boolean(this.grainMap) + ":" + Boolean(this.mottle) + ":" + this.soft;
	}

	onBeforeCompile(shader) {
		if (this.grainMap) {
			if (this.mottle) shader.uniforms.mottle = { value: this.mottle };
			shader.uniforms.grainMap = { value: this.grainMap };
			shader.uniforms.grain = { value: this.grain };
			shader.uniforms.grainScale = { value: this.grainScale?.isVector3 ? this.grainScale : new Vector3().setScalar(this.grainScale) };
			shader.vertexShader = "varying vec3 grainP;\n" + shader.vertexShader.replace(
				"#include <begin_vertex>", "#include <begin_vertex>\ngrainP = position;");
			shader.fragmentShader = `varying vec3 grainP;
				uniform highp sampler3D grainMap;
				uniform float grain;
				uniform vec3 grainScale;
				${this.mottle ? "uniform vec3 mottle;" : ""}
			` + shader.fragmentShader.replace("#include <color_fragment>", `#include <color_fragment>
				vec3 p = grainP * (grainScale / 32.);
				float detail = grain * (dot(vec3(
					texture(grainMap, p * 5.).r,
					texture(grainMap, p * 24.).r,
					texture(grainMap, p * 77.).r
				), vec3(.42, .38, .2)) - .5);
				diffuseColor.rgb *= 1. + detail;
				${this.mottle ? `
					float layer = texture(grainMap, p * 2.).r * .65 + texture(grainMap, p * 6.).r * .35;
					float pigment = smoothstep(.23, .77, layer + .12 * detail);
					diffuseColor.rgb = mix(diffuseColor.rgb, mottle * (1. + detail), pigment);
				` : ""}
			`).replace("#include <normal_fragment_maps>", `#include <normal_fragment_maps>
				normal = normalize(normal + .6 * vec3(dFdx(detail), dFdy(detail), 0.));
			`);
		}
		if (this.soft) {
			shader.fragmentShader = shader.fragmentShader.replace("#include <opaque_fragment>", `
				diffuseColor.a *= smoothstep(.04, .97, abs(dot(normal, normalize(vViewPosition))));
				#include <opaque_fragment>
			`);
		}
	}
}

export function sceneMaterials() {
	let volume;
	return function material(color, { grain = 0, grainScale = 1, mottle, soft = false, ...options } = {}) {
		const scales = Array.isArray(grainScale) ? grainScale : [grainScale, grainScale, grainScale];
		if (!Number.isFinite(grain) || grain < 0 || grain > 1 || scales.length !== 3 ||
			!Array.from(scales).every(x => Number.isFinite(x) && x > 0)) {
			throw new RangeError("material needs grain between 0 and 1 and a positive grainScale");
		}
		// Only soft: true opts a solid into alpha blending. A numeric edge
		// hint must not disable depth writes when neighbouring blocks cross
		// in sort order. Preserve older particles with explicit transparency.
		const particle = options.transparent === true || (Number.isFinite(options.opacity) && options.opacity < 1);
		const fade = options.transparent !== false && (soft === true || (particle && Number.isFinite(soft) && soft > 0));
		if (!grain && !fade && mottle == null) return new MeshStandardMaterial({ color, ...options });
		const defaults = fade ? { transparent: true, depthWrite: false } : {};
		const result = new DetailMaterial({ color, ...defaults, ...options });
		if (grain || mottle != null) {
			volume ??= noiseVolume();
			result.grainMap = volume;
			if (mottle != null) result.mottle = new Color(mottle);
		}
		return Object.assign(result, { grain, grainScale: Array.isArray(grainScale) ? new Vector3(...scales) : grainScale, soft: fade });
	};
}
