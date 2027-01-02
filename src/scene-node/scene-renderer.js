import { ACESFilmicToneMapping, BasicShadowMap, Color, NoToneMapping, PCFShadowMap, SRGBColorSpace, Vector2, Vector4, VSMShadowMap, WebGLCoordinateSystem } from "three";

/** The editor's own renderer and the stage it draws, while a canvas is there (SceneStage.jsx). */
export const stageGl = { gl: null, scene: null };
const live = () => stageGl.gl && !stageGl.gl.getContext().isContextLost() ? stageGl.gl : null;

/** What a page is taken to measure: a 16:9 window of one pixel per CSS pixel. */
export const PAGE = { width: 1280, height: 720 };
const LIMITS = { isWebGL2: true, precision: "highp", maxTextures: 16, maxTextureSize: 16384, maxCubemapSize: 16384, maxSamples: 4, maxAttributes: 16,
	maxVertexTextures: 16, maxVaryings: 30, maxVertexUniforms: 1024, maxFragmentUniforms: 1024, logarithmicDepthBuffer: false, reversedDepthBuffer: false,
	getMaxAnisotropy: () => 16, getMaxPrecision: asked => asked, textureFormatReadable: () => true, textureTypeReadable: () => true };
const FLAGS = ["autoClear", "autoClearColor", "autoClearDepth", "autoClearStencil"];
const kept = new Color();

// Reads through to the real thing while there is one. Otherwise every name is a call without effect.
const through = (name, rest = {}) => new Proxy(rest, { get: (own, key) => own[key] ?? live()?.[name]?.[key] ?? (typeof key === "string" ? through("", () => undefined) : undefined) });

/**
 * The `renderer` of a scene. The editor owns the page, the canvas and the moment a picture is drawn, so what would
 * draw on the screen only tells which scene and camera are meant (`notes.seen`). All that draws into a texture, such
 * as a PMREM environment or a cube camera, is done by the editor's renderer, whose own state stays as it was.
 */
export function createSceneRenderer(notes = {}) {
	let target = null, face = 0, mip = 0, width = PAGE.width, height = PAGE.height, ratio = 1, alpha = 1, canvas, film = null, scissorTest = false;
	const clear = new Color(0), view = new Vector4(0, 0, width, height), scissor = view.clone();
	const asked = {}; // what the scene set of the picture; the rest is as the editor has it
	function onGl(run) {
		if (notes.hold) { notes.held = true; return undefined; }
		const gl = live();
		if (!gl) { notes.blind = true; return undefined; }
		notes.used = gl;
		const before = { target: gl.getRenderTarget(), face: gl.getActiveCubeFace(), mip: gl.getActiveMipmapLevel(), alpha: gl.getClearAlpha(), flags: FLAGS.map(name => gl[name]), shadows: gl.shadowMap.autoUpdate };
		const color = gl.getClearColor(kept).getHex();
		try {
			gl.setClearColor(clear, alpha);
			for (const name of FLAGS) gl[name] = renderer[name];
			gl.shadowMap.autoUpdate = true;
			gl.setRenderTarget(target ?? film?.output ?? null, face, mip);
			return run(gl);
		} finally {
			gl.setRenderTarget(before.target, before.face, before.mip);
			gl.setClearColor(color, before.alpha);
			FLAGS.forEach((name, i) => { gl[name] = before.flags[i]; });
			gl.shadowMap.autoUpdate = before.shadows;
		}
	}
	// Which scene through which camera is the picture. What a full-screen step draws is not, and neither is a small view in a texture
	// unless the scene is only ever drawn there, by a camera of its own, for the steps after it.
	function see(scene, camera) {
		const whole = !!scene?.isScene && !!camera?.isPerspectiveCamera, rank = whole ? target ? 2 : 3 : scene?.isScene && camera?.isCamera && !target ? 1 : 0;
		if (rank === 2 && !notes.cameras?.includes(camera)) return;
		if (!target && notes.seen && (notes.seen.scene !== scene || notes.seen.camera !== camera) || !rank) notes.passes ||= !target;
		if (rank > (notes.seen?.rank ?? 0)) notes.seen = { scene, camera, rank };
	}
	const toTexture = run => target || film ? onGl(run) : undefined;
	const real = name => (...args) => onGl(gl => gl[name](...args));
	const renderer = {
		isWebGLRenderer: true, coordinateSystem: WebGLCoordinateSystem, autoClear: true, autoClearColor: true, autoClearDepth: true, autoClearStencil: true, sortObjects: true,
		clippingPlanes: [], localClippingEnabled: false, transmissionResolutionScale: 1, outputColorSpace: SRGBColorSpace, debug: { checkShaderErrors: true, onShaderError: null },
		shadowMap: { enabled: true, autoUpdate: true, needsUpdate: false, type: PCFShadowMap }, xr: Object.assign(new EventTarget(), { enabled: false, isPresenting: false }),
		info: { autoReset: true, memory: { geometries: 0, textures: 0 }, render: { frame: 0, calls: 0, triangles: 0, points: 0, lines: 0 }, programs: [], reset() {} },
		capabilities: new Proxy(LIMITS, { get: (own, key) => live()?.capabilities[key] ?? own[key] }), extensions: through("extensions"), properties: through("properties"),
		state: { buffers: { depth: through("", { getReversed: () => live()?.state.buffers.depth.getReversed() ?? false }), stencil: through(""), color: through("") }, viewport() {}, scissor() {}, reset() {} },
		get toneMapping() { return asked.toneMapping ?? ACESFilmicToneMapping; }, set toneMapping(value) { asked.toneMapping = value; },
		get toneMappingExposure() { return asked.toneMappingExposure ?? 1; }, set toneMappingExposure(value) { asked.toneMappingExposure = value; },
		get domElement() { return canvas ??= pageCanvas(width * ratio, height * ratio); },
		getContext: () => live()?.getContext() ?? null, getContextAttributes: () => live()?.getContextAttributes() ?? null,
		getSize: (to = new Vector2()) => to.set(width, height), getDrawingBufferSize: (to = new Vector2()) => to.set(width * ratio, height * ratio).floor(), getPixelRatio: () => ratio,
		setPixelRatio(value) { ratio = value > 0 ? value : 1; renderer.setSize(width, height); },
		setSize(w, h) { width = w; height = h; view.set(0, 0, w, h); if (canvas) { canvas.width = Math.floor(w * ratio); canvas.height = Math.floor(h * ratio); } },
		setDrawingBufferSize(w, h, value = 1) { ratio = value; renderer.setSize(w, h); },
		getViewport: (to = new Vector4()) => to.copy(view), getCurrentViewport: (to = new Vector4()) => to.copy(target?.viewport ?? view), setViewport: (...at) => { at[0]?.isVector4 ? view.copy(at[0]) : view.set(...at); },
		getScissor: (to = new Vector4()) => to.copy(scissor), setScissor: (...at) => { at[0]?.isVector4 ? scissor.copy(at[0]) : scissor.set(...at); }, getScissorTest: () => scissorTest, setScissorTest(value) { scissorTest = value; },
		getClearColor: (to = new Color()) => to.copy(clear), setClearColor(color, a = 1) { clear.set(color); alpha = a; asked.clear = true; }, getClearAlpha: () => alpha, setClearAlpha(value) { alpha = value; },
		getRenderTarget: () => target, getActiveCubeFace: () => face, getActiveMipmapLevel: () => mip,
		setRenderTarget(to, onFace = 0, onMip = 0) { target = to ?? null; face = onFace; mip = onMip; if (to) notes.targets?.add(to); },
		render(scene, camera) {
			if (!film) see(scene, camera);
			if (!target && !film) return;
			// A full-screen step is one mesh that gets another material for every step.
			if (scene?.isScene) notes.drawn?.add(scene);
			else for (const part of [scene?.geometry, scene?.material].flat()) if (part) notes.surfaces?.add(part);
			onGl(gl => {
				// The editor has moved the named things of the scene onto its own stage.
				const own = scene === notes.scene && notes.sync ? stageGl.scene : scene;
				if (own !== scene) notes.sync(own);
				const placed = gl.getRenderTarget() ? notes.pixels?.inTexture() : undefined;
				try { gl.render(own, film && camera === notes.camera ? film.camera : camera); } finally { placed?.(); }
			});
		},
		clear: (...parts) => { toTexture(gl => gl.clear(...parts)); }, clearColor: () => { toTexture(gl => gl.clearColor()); }, clearDepth: () => { toTexture(gl => gl.clearDepth()); }, clearStencil: () => { toTexture(gl => gl.clearStencil()); },
		compile: () => new Set(), compileAsync: scene => Promise.resolve(scene), initTexture: real("initTexture"), initRenderTarget: real("initRenderTarget"), copyTextureToTexture: real("copyTextureToTexture"),
		readRenderTargetPixels: real("readRenderTargetPixels"), readRenderTargetPixelsAsync: async (from, x, y, w, h, buffer, ...rest) => { renderer.readRenderTargetPixels(from, x, y, w, h, buffer, ...rest); return buffer; },
		copyFramebufferToTexture() {}, setAnimationLoop(run) { notes.loop = run; }, setOpaqueSort() {}, setTransparentSort() {}, setEffects() {}, resetState() {}, dispose() {}, forceContextLoss() {}, forceContextRestore() {},
		/** An EffectComposer asks before it draws (scene/three-addons.js). In frame() the editor takes it for every picture it draws; true means there is nothing to do now. */
		passes(composer) { if (film) return false; notes.composer = composer; return true; },
	};
	/** What the scene set of the picture, put on the editor's renderer. */
	function look(gl, base) {
		gl.toneMapping = asked.toneMapping ?? base.toneMapping;
		gl.toneMappingExposure = asked.toneMappingExposure ?? base.toneMappingExposure;
	}
	return { renderer, look,
		/** `new THREE.WebGLRenderer()` in a scene: the same renderer, as three starts one. */
		fresh() {
			renderer.shadowMap.enabled = false;
			asked.toneMapping = NoToneMapping;
			asked.clear = true;
			return renderer;
		},
		/** The backdrop of a scene that has none of its own, if it asked for one. */
		backdrop: () => asked.clear && alpha > 0 ? clear : null,
		put(gl) {
			const { shadowMap } = gl, kind = renderer.shadowMap.type;
			const before = { toneMapping: gl.toneMapping, toneMappingExposure: gl.toneMappingExposure, clippingPlanes: gl.clippingPlanes, localClippingEnabled: gl.localClippingEnabled, sortObjects: gl.sortObjects, transmissionResolutionScale: gl.transmissionResolutionScale };
			const { enabled, type } = shadowMap;
			for (const name of ["clippingPlanes", "localClippingEnabled", "sortObjects", "transmissionResolutionScale"]) gl[name] = renderer[name];
			look(gl, before);
			shadowMap.enabled = enabled && renderer.shadowMap.enabled;
			// The editor's filter is the soft one already (soft-shadows.js), so only the kinds that look different change it.
			if (kind === BasicShadowMap || kind === VSMShadowMap) shadowMap.type = kind;
			if (shadowMap.type !== type || shadowMap.enabled !== enabled) shadowMap.needsUpdate = true;
			return { before, back() { Object.assign(gl, before); Object.assign(shadowMap, { enabled, type, needsUpdate: true }); } };
		},
		/** The scene as its frame() draws it, step by step, for the shot's own view. Answers false for any other: the steps count on that camera. */
		repeat(camera, output) {
			const { view: own, redraw } = notes;
			if (!redraw || !own || camera.position.distanceTo(own.position) > 1e-3 || Math.abs(camera.quaternion.dot(own.quaternion)) < 1 - 1e-6) return false;
			film = { camera, output };
			target = null;
			try { redraw(); } finally { film = target = null; }
			return true;
		},
		/** The scene through its own passes, drawn for one camera into `output`, or into the open view of the canvas. */
		compose(composer, camera, output, w, h) {
			const swapped = composer.passes.filter(pass => pass.camera && pass.camera === notes.camera);
			film = { camera, output };
			target = null;
			try {
				if (composer._pixelRatio !== 1 || composer._width !== w || composer._height !== h) { composer._pixelRatio = 1; composer.setSize(w, h); }
				for (const pass of swapped) pass.camera = camera;
				composer.render(1 / 24);
			} finally {
				for (const pass of swapped) pass.camera = notes.camera;
				film = target = null;
			}
			return true;
		} };
}

function pageCanvas(width, height) {
	const canvas = globalThis.document?.createElement("canvas") ?? Object.assign(new EventTarget(), { style: {}, remove() {} });
	Object.assign(canvas, { width, height });
	for (const [name, at] of [["clientWidth", "width"], ["clientHeight", "height"]]) Object.defineProperty(canvas, name, { get: () => PAGE[at] });
	return Object.assign(canvas, { getBoundingClientRect: () => ({ x: 0, y: 0, left: 0, top: 0, right: PAGE.width, bottom: PAGE.height, ...PAGE }) });
}
