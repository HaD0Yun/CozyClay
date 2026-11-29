// A lens change reaches the shot's own camera (shot-lens.js): its camera keys and its rail carry a lens of their own
// that wins over the stage's lens when the frame is sampled, so the Shot Camera card's mm control has to set them.
import { shotWithLens } from "../src/shot-lens.js";

let failed = 0;
const expect = (name, ok) => { console.log(`${ok ? "PASS" : "FAIL"} ${name}`); if (!ok) failed += 1; };
const key = (frame, fovDeg = 45) => ({ id: `k${frame}`, frame, framing: { pos: { x: 0, y: 1.6, z: 3 }, yaw: 0, pitch: 0, fovDeg } });

const one = shotWithLens({ id: "a", startFrame: 0, endFrame: 39, cameraKeys: [key(0)], camera: { mode: "keys", cameraRail: null } }, 12, 20, 66);
expect("a shot with one key plays the new lens", one.cameraKeys[0].framing.fovDeg === 20);
const two = shotWithLens({ id: "b", startFrame: 0, endFrame: 99, cameraKeys: [key(0), key(60, 30)], camera: { mode: "keys", cameraRail: null } }, 12, 20, 66);
expect("off any key, every key takes the lens", two.cameraKeys.every((entry) => entry.framing.fovDeg === 20));
const onKey = shotWithLens({ id: "c", startFrame: 0, endFrame: 99, cameraKeys: [key(0), key(60, 30)], camera: { mode: "keys", cameraRail: null } }, 60, 20, 66);
expect("on a key, that key alone takes it (a lens animated between keys stays one)", onKey.cameraKeys[0].framing.fovDeg === 45 && onKey.cameraKeys[1].framing.fovDeg === 20);
const railed = shotWithLens({ id: "d", startFrame: 0, endFrame: 99, cameraKeys: [], camera: { mode: "rail", cameraRail: [{ x: 0, z: 0 }, { x: 3, z: 0 }] } }, 10, 20, 66);
expect("a rail shot carries the lens as its rail's focal length", railed.camera.focalMm === 66);
const plain = { id: "e", startFrame: 0, endFrame: 9, cameraKeys: [key(0)], camera: { mode: "keys", cameraRail: null } };
shotWithLens(plain, 0, 20, 66);
expect("the shot given is left as it was", plain.cameraKeys[0].framing.fovDeg === 45);

if (failed) { console.error(`${failed} failed`); process.exit(1); }
