// Three.js as it is usually written, for a page of its own, runs as a scene body: a renderer, a window, a loop, a camera
// moved in frame(). What a scene does to the page is over when the next one is built, and a loop that never ends stops.
import assert from "node:assert/strict";
import * as THREE from "three";
import { wholeModule } from "../bin/scene/scene-body.mjs";
import { allow, counted, timed, writtenAt } from "../src/scene-node/endless.js";
import { importedThree } from "../src/scene-node/loose-three.js";
import { pagePixels } from "../src/scene-node/page-pixels.js";
import { drawnElsewhere, syncStage, takeStage, wake } from "../src/scene-node/scene-page.js";
import { createSceneRenderer, PAGE, stageGl } from "../src/scene-node/scene-renderer.js";
import { createSource } from "../src/scene-node/source.js";

// The little of a page the stand-ins are made from.
globalThis.document = { createElement: () => Object.assign(new EventTarget(), { style: {}, appendChild() {}, remove() {} }) };
const load = async text => (await import("data:text/javascript," + encodeURIComponent(text))).default;
const build = async body => createSource(await load(wholeModule(body)));
const shotsOf = source => source.createDocument().scenes[0].shotDocument.shots;
const BOX = `scene.add(new THREE.Mesh(new T.BoxGeometry(),new T.MeshStandardMaterial()));`;

// A renderer that keeps what is asked of it, as WebGLRenderer does.
function fakeGl() {
	const state = { target: null, face: 0, mip: 0, color: new THREE.Color(0x123456), alpha: 0.5 }, drawn = [];
	return { drawn, state, autoClear: false, autoClearColor: true, autoClearDepth: true, autoClearStencil: true, toneMapping: THREE.ACESFilmicToneMapping, toneMappingExposure: 1, clippingPlanes: [], localClippingEnabled: false, sortObjects: true, transmissionResolutionScale: 1,
		shadowMap: { enabled: true, type: THREE.PCFShadowMap, autoUpdate: false, needsUpdate: false }, capabilities: { getMaxAnisotropy: () => 8 },
		getContext: () => ({ isContextLost: () => false }), getRenderTarget: () => state.target, getActiveCubeFace: () => state.face, getActiveMipmapLevel: () => state.mip, getPixelRatio: () => 1, getSize: to => to.set(800, 600),
		setRenderTarget(to, face = 0, mip = 0) { Object.assign(state, { target: to, face, mip }); }, getClearColor: to => to.copy(state.color), setClearColor(color, alpha = 1) { state.color.set(color); state.alpha = alpha; }, getClearAlpha: () => state.alpha,
		render(scene, camera) { drawn.push({ scene, camera, target: state.target, autoClear: this.autoClear, clear: state.color.getHex() }); } };
}
const SETUP = `renderer.shadowMap.enabled=true;renderer.shadowMap.type=T.PCFSoftShadowMap;renderer.setPixelRatio(Math.min(devicePixelRatio,2));renderer.setSize(innerWidth,innerHeight);
renderer.outputColorSpace=T.SRGBColorSpace;renderer.toneMapping=T.NeutralToneMapping;renderer.toneMappingExposure=1.3;renderer.setClearColor("#223344");`;

// The camera that frame() moves is the shot, frame by frame. One that stands still is two keys.
{
	const moved = await build(SETUP + BOX + `camera.fov=30;camera.near=.05;return{frames:48,frame(f){camera.position.set(f/10,1,5);camera.lookAt(0,0,0);camera.far=900}}`);
	const [shot] = shotsOf(moved);
	assert.deepEqual(shot.cameraKeys.map(key => key.frame), Array.from({ length: 48 }, (_, i) => i));
	assert.ok(Math.abs(shot.cameraKeys[20].framing.pos.x - 2) < 1e-9 && shot.cameraKeys[20].framing.fovDeg === 30);
	assert.deepEqual([moved.world.cameraFar, moved.world.cameraNear], [900, 0.05], "the editor sees as near and as far as the scene's camera");
	const still = await build(BOX + `camera.position.set(1,2,3);camera.lookAt(0,0,0);let n=0;return{frames:48,frame(){n++}}`);
	assert.equal(shotsOf(still)[0].cameraKeys.length, 2);
	const cuts = await build(BOX + `return{frames:48,cuts:[0,{start:24,name:"Near"}],frame(f){camera.position.set(0,1,f<24?9:3)}}`);
	assert.deepEqual(shotsOf(cuts).map(row => [row.startFrame, row.endFrame, row.cameraKeys[0].framing.pos.z]), [[0, 23, 9], [24, 47, 3]]);
	const own = await build(BOX + `const camera=new T.PerspectiveCamera(50,innerWidth/innerHeight,.1,100);camera.position.set(0,1,4);return{frames:48}`);
	assert.equal(own.camera.fov, 50, "a camera the scene made and did not return");
	await assert.rejects(async () => shotsOf(await build(BOX + "return{frames:48}")), /Nothing says where the camera is/);
	const riding = await build(BOX + `const rig=group("Rig");rig.add(camera);camera.position.set(0,1,5);return{frames:48,frame(f){rig.position.x=f;rig.rotation.y=PI/2}}`), [ride] = shotsOf(riding), { pos, yaw } = ride.cameraKeys.at(-1).framing;
	assert.ok(Math.hypot(pos.x - 52, pos.y - 1, pos.z) < 1e-9 && Math.abs(yaw - Math.PI / 2) < 1e-9, "a camera on something that moves");
	const flat = await build(BOX + `const camera=new T.OrthographicCamera(-4,4,2.25,-2.25,.1,50);camera.position.set(0,0,10);return{scene,camera,frames:48}`), [long] = shotsOf(flat), far = long.cameraKeys[0].framing;
	assert.ok(Math.abs(far.pos.z * Math.tan(far.fovDeg * Math.PI / 360) - 2.25) < 1e-6, "one without perspective: a long lens that shows as much");
	const shot8 = await build(BOX + "return{frames:48,shot:()=>[1,2,3,0,0,0]}");
	assert.equal(shot8.world.cameraNear, undefined, "shot() keeps the editor's own near plane");
}

// A whole page: its own renderer, scene and camera, the canvas put on the page, a loop, a clock.
{
	const page = `const renderer=new THREE.WebGLRenderer({antialias:true});document.body.appendChild(renderer.domElement);renderer.setSize(window.innerWidth,window.innerHeight);window.addEventListener("resize",()=>{});window.seek=1;
const scene=new THREE.Scene(),camera=new THREE.PerspectiveCamera(45,window.innerWidth/window.innerHeight,.1,100),cube=new THREE.Mesh(new THREE.BoxGeometry(),new THREE.MeshStandardMaterial());cube.name="Cube";scene.add(cube);
const clock=new THREE.Clock();function animate(t){requestAnimationFrame(animate);cube.position.y=t/1000;cube.position.x=clock.getElapsedTime();camera.position.set(0,0,5+cube.position.x);renderer.render(scene,camera)}requestAnimationFrame(animate);`;
	for (const body of [page, page.replace("requestAnimationFrame(animate);cube", "cube").replace(/requestAnimationFrame\(animate\);$/, "renderer.setAnimationLoop(animate);")]) {
		const source = await build(body), document = source.createDocument().scenes[0], cube = source.instances.roots()[0].children[0];
		assert.deepEqual(document.objects.map(row => row.name), ["Cube"]);
		assert.equal(document.shotDocument.frameCount, 240);
		source.seek(36);
		assert.ok(Math.abs(cube.position.x - 1.5) < 1e-9 && Math.abs(cube.position.y - 1.5) < 1e-4, "time is the frame that is shown");
		source.seek(12);
		assert.equal(cube.position.x, 0.5, "also when frames are shown in another order");
		assert.equal(source.page.renderer.renderer.shadowMap.enabled, false, "a renderer of its own starts as three starts one");
		assert.equal(globalThis.seek, undefined, "what a scene sets on its window stays there");
	}
}

// A scene that fails takes nothing from the one that stays: its clock goes on with its own film. A module from before keeps the clock of the wall.
{
	const stays = await build(`const cube=new T.Mesh();cube.name="Cube";scene.add(cube);const clock=new T.Clock(),timer=new T.Timer();camera.position.z=5;return{frames:48,frame(){timer.update();cube.position.set(clock.getElapsedTime(),timer.getElapsed(),0)}}`);
	const cube = stays.instances.roots()[0].children[0];
	await assert.rejects(build("const clock=new T.Clock();throw new Error('no')"), /no/);
	stays.seek(36);
	assert.deepEqual([cube.position.x, cube.position.y], [1.5, 1.5], "after a save that was refused");
	const old = createSource(await load("export default ({T})=>{globalThis.wall=[new T.Clock(),new T.Timer()];return{scene:new T.Scene(),frames:48}}"));
	assert.ok(globalThis.wall[0] instanceof THREE.Clock && globalThis.wall[1] instanceof THREE.Timer);
	old.dispose();
	stays.seek(12);
	assert.equal(cube.position.x, 0.5);
}

// What a scene sets reaches the editor's renderer while it is on the stage, and no longer.
{
	const source = await build(SETUP + "renderer.localClippingEnabled=true;scene.fog=new T.Fog(0,5,9);" + BOX + "camera.position.z=5;return{frames:48,frame(f){renderer.toneMappingExposure=f}}"), gl = fakeGl(), stage = new THREE.Scene();
	source.createDocument();
	assert.equal(source.page.renderer.renderer.domElement.width, PAGE.width);
	const back = takeStage(gl, stage, source);
	source.seek(7);
	syncStage(stage, source);
	assert.deepEqual([gl.toneMapping, gl.toneMappingExposure, gl.localClippingEnabled, gl.shadowMap.enabled], [THREE.NeutralToneMapping, 7, true, true]);
	assert.equal(stage.background.getHexString(), "223344", "the clear colour is the backdrop of a scene without one");
	assert.deepEqual(stage.userData.stageCapture, { fog: { near: 5, far: 9 } });
	assert.equal(source.page.renderer.renderer.capabilities.getMaxAnisotropy(), 8);
	back();
	assert.deepEqual([gl.toneMapping, gl.toneMappingExposure, gl.localClippingEnabled, stage.background, stage.fog, Object.keys(stage.userData).length], [THREE.ACESFilmicToneMapping, 1, false, null, null, 0]);
	const flat = await build("renderer.shadowMap.enabled=false;renderer.shadowMap.type=T.BasicShadowMap;" + BOX + "camera.position.z=5;return{}"), undo = takeStage(gl, stage, flat);
	assert.deepEqual([gl.shadowMap.enabled, gl.shadowMap.type], [false, THREE.BasicShadowMap]);
	undo();
	assert.deepEqual([gl.shadowMap.enabled, gl.shadowMap.type], [true, THREE.PCFShadowMap]);
}

// Drawing into a texture: before there is a canvas it is put off, and the scene says so. With one, the editor's renderer does it and keeps its state.
{
	const body = BOX + `const room=new T.Scene(),rt=new T.WebGLRenderTarget(8,8);globalThis.rt=rt;globalThis.room=room;renderer.setRenderTarget(rt);renderer.render(room,camera);renderer.setRenderTarget(null);camera.position.z=5;return{frames:48,frame(f){renderer.setRenderTarget(rt);renderer.render(scene,camera);renderer.setRenderTarget(null);renderer.render(scene,camera)}}`;
	stageGl.gl = null;
	const early = await build(body);
	assert.ok(drawnElsewhere(early), "built again once there is a canvas");
	const gl = fakeGl(), stage = new THREE.Scene(), release = takeStage(gl, stage, early), source = await build(body);
	assert.deepEqual(gl.drawn.map(row => [row.scene === globalThis.room, row.target === globalThis.rt, row.autoClear]), [[true, true, true]]);
	assert.deepEqual([gl.state.target, gl.state.color.getHex(), gl.state.alpha, gl.autoClear, gl.shadowMap.autoUpdate], [null, 0x123456, 0.5, false, false]);
	source.createDocument();
	assert.equal(gl.drawn.length, 1, "looking for the camera draws nothing");
	release();
	const free = takeStage(gl, stage, source);
	wake(source);
	source.seek(0);
	assert.deepEqual(gl.drawn.slice(1).map(row => [row.scene === stage, row.target === globalThis.rt]), [[true, true]], "the scene stands on the editor's stage by now");
	assert.equal(drawnElsewhere(source), false);
	free();
}

// What a scene drew with beside its own scene goes with it: the textures it drew into, a scene of its own, the material of every full-screen step.
{
	const gone = [], watch = (name, thing) => { thing.addEventListener("dispose", () => gone.push(name)); return thing; };
	Object.assign(globalThis, { watch });
	const body = BOX + `const room=new T.Scene(),wall=watch("wall",new T.MeshBasicMaterial()),rt=watch("rt",new T.WebGLRenderTarget(8,8)),quad=new T.Mesh(watch("plane",new T.PlaneGeometry()),watch("first",new T.MeshBasicMaterial())),second=watch("second",new T.MeshBasicMaterial()),flat=new T.OrthographicCamera();
room.add(new T.Mesh(new T.BoxGeometry(),wall));room.environment=watch("map",new T.Texture());camera.position.z=5;
return{frames:48,frame(){renderer.setRenderTarget(rt);renderer.render(room,camera);renderer.render(quad,flat);quad.material=second;renderer.render(quad,flat);renderer.setRenderTarget(null);renderer.render(scene,camera)}}`;
	const gl = fakeGl(), stage = new THREE.Scene(), source = await build(body);
	source.createDocument();
	const release = takeStage(gl, stage, source);
	wake(source);
	source.seek(1);
	release();
	assert.deepEqual(gone, []);
	source.dispose();
	assert.deepEqual(gone.sort(), ["first", "map", "plane", "rt", "second", "wall"]);
	assert.equal(source.page.notes.targets.size + source.page.notes.drawn.size + source.page.notes.surfaces.size, 0);
	// One that fails after it drew lets go of it at once.
	gone.length = 0;
	takeStage(gl, stage, await build(BOX + "camera.position.z=5;return{}"));
	await assert.rejects(build(`const rt=watch("early",new T.WebGLRenderTarget(8,8));renderer.setRenderTarget(rt);renderer.render(new T.Scene(),camera);throw new Error("no")`), /no/);
	assert.deepEqual(gone, ["early"]);
}

// Passes: a composer asks first, steps of the scene's own are repeated for the shot's view, and no other.
{
	const gl = fakeGl(), stage = new THREE.Scene();
	const own = await build(BOX + `const quad=new T.Mesh(),flat=new T.OrthographicCamera(),rt=new T.WebGLRenderTarget(8,8);camera.position.z=5;return{frames:48,frame(){renderer.setRenderTarget(rt);renderer.render(scene,camera);renderer.setRenderTarget(null);renderer.render(quad,flat)}}`);
	own.createDocument();
	const release = takeStage(gl, stage, own);
	wake(own);
	own.seek(3);
	syncStage(stage, own);
	const view = own.camera.clone(), output = new THREE.WebGLRenderTarget(4, 4);
	gl.drawn.length = 0;
	assert.equal(stage.userData.passes(view, output, 4, 4), true);
	assert.deepEqual(gl.drawn.map(row => [row.scene === stage, row.camera === view, row.target === output]), [[true, true, false], [false, false, true]]);
	view.position.x = 1;
	assert.equal(stage.userData.passes(view, output, 4, 4), false);
	release();
	const { renderer } = own.page.renderer, sizes = [], { camera } = own.page.notes, pass = { camera }, composer = { passes: [pass], _pixelRatio: 2, setSize: (...size) => sizes.push(size), render() { if (renderer.passes(composer)) return; assert.equal(pass.camera, view); renderer.render(new THREE.Mesh(), new THREE.OrthographicCamera()); } };
	composer.render();
	assert.equal(own.page.notes.composer, composer);
	const again = takeStage(gl, stage, own);
	wake(own);
	syncStage(stage, own);
	gl.drawn.length = 0;
	stage.userData.passes(view, output, 4, 4);
	assert.deepEqual([sizes, gl.drawn.map(row => row.target === output), pass.camera === camera], [[[4, 4]], [true], true]);
	again();
}

// Pixels are counted as on the page, however large the picture is.
{
	const dots = new THREE.Points(new THREE.BufferGeometry(), new THREE.PointsMaterial({ size: 2 })), fixed = new THREE.Points(dots.geometry, new THREE.PointsMaterial({ size: 3, sizeAttenuation: false }));
	const shader = new THREE.Points(dots.geometry, new THREE.ShaderMaterial({ vertexShader: "void main(){gl_PointSize=9.;}", fragmentShader: "void main(){gl_FragColor=vec4(gl_FragCoord.xy,0.,1.);}" }));
	const fit = pagePixels([new THREE.Group().add(dots, fixed, shader)]), undo = fit(fakeGl(), 360, 10, 20);
	assert.deepEqual([dots.material.size, fixed.material.size, shader.material.uniforms.pagePixel.value.toArray()], [2 * 360 / 600, 1.5, [10, 20, 2]]);
	assert.match(shader.material.vertexShader, /gl_PointSize \/= pagePixel\.z;\n}$/);
	assert.match(shader.material.fragmentShader, /vec4\(pageFragCoord\.xy/);
	// A step into a texture has its corner at 0, 0.
	const { renderer } = createSceneRenderer({ pixels: fit }), seen = [], gl = Object.assign(fakeGl(), { render: () => seen.push(shader.material.uniforms.pagePixel.value.toArray()) });
	Object.assign(stageGl, { gl, scene: null });
	renderer.setRenderTarget(new THREE.WebGLRenderTarget(4, 4));
	renderer.render(new THREE.Mesh(), new THREE.PerspectiveCamera());
	assert.deepEqual([seen, shader.material.uniforms.pagePixel.value.toArray()], [[[0, 0, 2]], [10, 20, 2]]);
	Object.assign(stageGl, { gl: null, scene: null });
	undo();
	assert.deepEqual([dots.material.size, fixed.material.size, shader.material.uniforms.pagePixel.value.toArray()], [2, 3, [0, 0, 1]]);
	assert.equal(pagePixels([new THREE.Group().add(new THREE.Mesh(dots.geometry, new THREE.ShaderMaterial()))]), null);
}

// What a scene writes into three's shader texts is gone for the next one, also when it failed.
{
	const { fog_fragment } = THREE.ShaderChunk, foggy = `T.ShaderChunk.fog_fragment+="// mine";T.ShaderChunk.mine="x";` + BOX + "camera.position.z=5;", material = new THREE.MeshBasicMaterial(), key = material.customProgramCacheKey();
	const mine = await build(foggy + "return{}"), gl = fakeGl(), stage = new THREE.Scene(), release = takeStage(gl, stage, mine);
	assert.ok(THREE.ShaderChunk.fog_fragment.endsWith("// mine"));
	assert.notEqual(material.customProgramCacheKey(), key, "a shader built from other text is another shader");
	await assert.rejects(build("T.ShaderChunk.fog_fragment='broken';throw new Error('no')"), /no/);
	assert.ok(THREE.ShaderChunk.fog_fragment.endsWith("// mine"), "the scene that stays keeps its own");
	release();
	const next = await build(BOX + "camera.position.z=5;return{}");
	takeStage(gl, stage, next)();
	assert.deepEqual([THREE.ShaderChunk.fog_fragment, "mine" in THREE.ShaderChunk, material.customProgramCacheKey()], [fog_fragment, false, key]);
}

// Loops are counted where they stand, and nothing else of the text is touched.
{
	const tricky = "const a=/while(x)/.test('for(;;)'),b=`while(${(()=>{for(let i=0;i<2;i++);return 1})()})`;let n=0,m=8/2/1;// while(1)\ndo{n++}while(n<3);for(;;){if(n++>5)break}for(const x of[1])n+=x;for(const k in{q:1})n++;while(n<9)n++;const o={while:x=>x};n+=o.while(1)/2;export default ()=>[a,b,n,m]";
	const text = counted(tricky, "r");
	// One look stands in the head of the module, for what a for-of goes through.
	assert.equal(text.split("__cozyclayTurns()").length - 1, 5);
	assert.ok(text.includes("for(const x of $turnsOf([1]))n+=x;for(const k in{q:1})"), text);
	assert.deepEqual((await load(text))(), (await load(tricky))());
	// After the head of an if a regular expression may stand, and what follows it is still text.
	const quoted = `let n=0;if(n==0)/"/.test("");const said="while(x) for(;;)";while(n<2)n++;export default ()=>[said,n]`, look = counted(quoted, "q");
	assert.equal(look.split("__cozyclayTurns()").length - 1, 2);
	const through = "let n='';const of=[3,4];for(const [k,v] of new Map([[1,2]]))n+=k+v;for(const of of [1,2]){if(of>1)break;n+=of}for(const c of 'ab'/* ) */)for(const d of of)n+=c+d;export default ()=>n";
	assert.equal((await load(counted(through, "o")))(), (await load(through))());
	assert.deepEqual((await load(look))(), ["while(x) for(;;)", 2]);
	const second = text.split("\n")[1];
	assert.deepEqual(writtenAt("r", [2, second.indexOf("n<9)n++") + 1]), [2, tricky.split("\n")[1].indexOf("n<9)n++") + 1]);
	assert.deepEqual(writtenAt("other", [2, 7]), [2, 7]);
	const clock = performance.now;
	try {
		let now = 0;
		performance.now = () => now += 200;
		allow(true);
		for (const body of ["()=>{for(;;);}", "()=>{let k=0;while(k<5)k%=3}", "()=>{do{}while(true)}", "()=>{const all=[1];for(const one of all)all.push(one)}", "()=>{for(const one of{[Symbol.iterator]:()=>({next:()=>({value:1})})});}"]) {
			const endless = await load(counted("export default " + body, "e"));
			assert.throws(() => timed(endless), /did not finish within 7\.5 s: a loop does not end/);
		}
		// A scene that took five seconds to build may be changed: what replaces it gets three times as long.
		allow(true, 5000);
		assert.throws(() => timed(() => { for (;;) globalThis.__cozyclayTurns(); }), /did not finish within 15 s/);
		allow(true, 1e6);
		assert.throws(() => timed(() => { for (;;) globalThis.__cozyclayTurns(); }), /did not finish within 40 s/);
		allow(false);
		assert.throws(() => timed(() => { for (;;) globalThis.__cozyclayTurns(); }), /did not finish within 60 s/);
		allow(true);
	} finally { performance.now = clock; }
}
assert.deepEqual(Object.keys(importedThree).sort(), Object.keys(THREE).sort());
assert.equal(wholeModule("// a note\n" + BOX).startsWith("export default"), true);
console.log("PASS three.js as it is usually written runs as a scene");
process.exit();
