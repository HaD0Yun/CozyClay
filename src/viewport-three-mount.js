// The hidden three.js rig. It draws no picture any more: every still, capture, pass, export and measure is drawn by
// the kernel, the lighting check, closeups, contact sheets and Pose mode's image included (src/kernel/r-*.js). App.jsx
// loads this module after its first render and mounts the rig hidden, with no editor furniture and no pointer input,
// for the posed three.js rigs (PlaybackCharacter's onRig) and the shot camera object that the JS motion and cast
// domains, IK and the QA hooks still read.
export { Canvas } from "@react-three/fiber";
export { PerspectiveCamera } from "@react-three/drei";
export { Room, StageLights, StageAtmosphere } from "./room.jsx";
export { LowvisSkin } from "./lowvis/studio/skin.jsx";
