import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import * as THREE from "three";
import { readStudioFunction } from "./bus/verify-domain-modules.mjs";
import { createShotSubjectSampler } from "../src/camera-direction.js";
import { createSceneObject } from "../src/scene-objects.js";
import { probeVisibility } from "../src/motion/playback-probe.js";
import { SUBJECT_HEIGHT_M } from "../src/shot.js";
import { bodyScale } from "../src/lowvis/studio/figure.js";
import { shotAtFrame } from "../src/cuts.js";
import { sampleAt } from "../src/sample-at.js";
import { advancePlaybackFrame, playbackFrame, setPlaybackFrame } from "../src/motion/playback-frame-store.js";

const app = await readFile(new URL("../src/App.jsx", import.meta.url), "utf8");
const playback = await readFile(new URL("../src/domains/playback.js", import.meta.url), "utf8");
const characters = await readFile(new URL("../src/stage-characters.jsx", import.meta.url), "utf8");
const rigs = await readFile(new URL("../src/stage-canvas-rigs.jsx", import.meta.url), "utf8");
const ghosts = await readFile(new URL("../src/view-ghosts.jsx", import.meta.url), "utf8");

assert.match(app, /<PlaybackCharacter/);
assert.match(app, /entry=\{view\.entry\}/);
assert.match(characters, /PlaybackCharacter/);
assert.doesNotMatch(app, /followTrack\?\.\[tlFrame\]/);
assert.match(playback, /shared\.propFrameRef\.current = frame/);
// A shot boundary re-renders App while tlFrame still holds the last seek.
// Neither the camera/prop clock nor the preview-end check may rewind to it.
const syncCameraFrame = new Function("propFrameRef", "tlFrame", "playbackFrame",
	app.match(/propFrameRef\.current = [^;]+;/)[0]);
assert.match(app, /tlFrameRef\.current = playbackFrame\(\)/);
assert.match(app, /timeline: \{ currentFrame: playbackFrame\(\)/);
assert.match(characters, /usePlaybackSnapshot\(playbackFrame\)/);
assert.match(characters, /placementAt\(entry, frame/);
assert.match(ghosts, /usePlaybackSnapshot\(playbackFrame\)/);

const cast = [0, 1, 2].map((x, index) => ({ id: `cast-${index}`, x, z: 0, rot: 0, ...(index === 2 ? { parent: "carrier" } : {}) }));
const shot = { id: "named", startFrame: 0, endFrame: 1, subjectIds: cast.map(entry => entry.id) };
const carrier = { ...createSceneObject("cube"), id: "carrier", path: { points: [{ x: 0, y: 0, z: 0 }, { x: 40, y: 0, z: 0 }], faceTravel: false } };
const sample = createShotSubjectSampler({ characters: cast, objects: [carrier], shots: [shot], frameCount: 2, fps: 24, activeId: cast[0].id, clipOf: () => null });
const camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 1000);
camera.position.set(1, 1.6, 10); camera.lookAt(1, 1, 0); camera.updateMatrixWorld();
const frameRef = { current: 0 }, visibility = [];
let onFrame;
const scope = { THREE, SUBJECT_HEIGHT_M, probeVisibility, bodyScale,
	useRef: current => ({ current }), useEffect() {}, useFrame: callback => { onFrame = callback; } };
const ShotRig = new Function("scope", `with(scope){return (${readStudioFunction("ShotRig", rigs)});}`)(scope);
ShotRig({ subject: cast[0], subjectsAt: frame => sample(shot, frame), frameRef, camRef: { current: camera },
	onMetrics: (_position, visible) => visibility.push(visible) });
onFrame(); onFrame();
assert.deepEqual(visibility, [true], "an unchanged frame must not republish metrics");
frameRef.current = 1; onFrame();
assert.deepEqual(visibility, [true, false], "the frame-local probe must see a moving non-active third member leave");

const MoveRig = new Function("scope", `with(scope){return (${readStudioFunction("MoveRig", rigs)});}`)({
	...scope, useThree: () => () => {}, shotAtFrame, sampleAt,
});
const shots = [0, 4].map(frame => ({
	startFrame: frame, endFrame: frame + 3,
	cameraKeys: [{ frame, framing: { pos: { x: frame, y: 2, z: 5 }, yaw: 0, pitch: 0, fovDeg: frame ? 45.0004 : 45 } }],
}));
const paused = 2;
setPlaybackFrame(paused);
MoveRig({ following: true, followFrame: paused, frameRef, shots, scene: { frameCount: 8 }, camRef: { current: camera }, look: { current: {} } });
frameRef.current = advancePlaybackFrame(8, 2);
syncCameraFrame(frameRef, paused, playbackFrame);
onFrame();
assert.equal(camera.position.x, 4, "the first draw after a cut must use the new shot even before React commits the playhead");
assert.equal(camera.fov, 45.0004, "a sub-millidegree change must land on the same FOV as a seek");

console.log("playback render isolation: App-level frame consumers stay out of playback ticks");
