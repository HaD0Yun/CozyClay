import {
	Data3DTexture, LinearFilter, LinearMipmapLinearFilter, MeshStandardMaterial, RedFormat, RepeatWrapping,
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
		this.grainScale = other.grainScale;
		this.soft = other.soft;
		return this;
	}

	customProgramCacheKey() {
		return "scene-detail:" + Boolean(this.grainMap) + ":" + this.soft;
	}

	onBeforeCompile(shader) {
		if (this.grainMap) {
			shader.uniforms.grainMap = { value: this.grainMap };
			shader.uniforms.grain = { value: this.grain };
			shader.uniforms.grainScale = { value: this.grainScale };
			shader.vertexShader = "varying vec3 grainP;\n" + shader.vertexShader.replace(
				"#include <begin_vertex>", "#include <begin_vertex>\ngrainP = position;");
			shader.fragmentShader = `varying vec3 grainP;
				uniform highp sampler3D grainMap;
				uniform float grain, grainScale;
			` + shader.fragmentShader.replace("#include <color_fragment>", `#include <color_fragment>
				vec3 p = grainP * (grainScale / 32.);
				float detail = grain * (dot(vec3(
					texture(grainMap, p * 5.).r,
					texture(grainMap, p * 24.).r,
					texture(grainMap, p * 77.).r
				), vec3(.42, .38, .2)) - .5);
				diffuseColor.rgb *= 1. + detail;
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
	return function material(color, { grain = 0, grainScale = 1, soft = false, ...options } = {}) {
		if (!Number.isFinite(grain) || grain < 0 || grain > 1 || !Number.isFinite(grainScale) || grainScale <= 0) {
			throw new RangeError("material needs grain between 0 and 1 and a positive grainScale");
		}
		if (!grain && !soft) return new MeshStandardMaterial({ color, ...options });
		const defaults = soft ? { transparent: true, depthWrite: false } : {};
		const result = new DetailMaterial({ color, ...defaults, ...options });
		if (grain) {
			volume ??= noiseVolume();
			result.grainMap = volume;
		}
		return Object.assign(result, { grain, grainScale, soft: Boolean(soft) });
	};
}
