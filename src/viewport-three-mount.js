// The three.js picture rig: the stage drawn off screen for the paths the kernel does not draw or measure in the page
// yet (the shot stills and their exports, the live captures, the render passes, the lighting check, the drawn-shape
// measures and the rig character bounds). The viewport is the kernel's (src/kernel/view-shadow.js); App.jsx loads this
// module after its first render and mounts the rig hidden, with no editor furniture and no pointer input.
export { Canvas } from "@react-three/fiber";
export { PerspectiveCamera } from "@react-three/drei";
export { Room, StageLights, StageAtmosphere } from "./room.jsx";
export { default as StageSceneProbe } from "./stage-scene-probe.jsx";
export { LowvisSkin } from "./lowvis/studio/skin.jsx";
