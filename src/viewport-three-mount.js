// The three.js picture rig: the stage drawn off screen for the page paths the kernel does not draw yet. They are the
// synchronous callers of App.jsx renderFrameBuffer (verify_result's lighting check, which also reads the drawn lights
// through stage-scene-probe.jsx; the closeup, which stages the drawn scene; the contact sheets and their ghost views)
// and Pose mode's image (capturePoseImage, read synchronously by PoseImagePanel). Every other still, capture, pass and
// export is drawn, and every measure taken, by the kernel. The viewport is the kernel's (src/kernel/view-shadow.js);
// App.jsx loads this module after its first render and mounts the rig hidden, with no editor furniture and no pointer
// input.
export { Canvas } from "@react-three/fiber";
export { PerspectiveCamera } from "@react-three/drei";
export { Room, StageLights, StageAtmosphere } from "./room.jsx";
export { default as StageSceneProbe } from "./stage-scene-probe.jsx";
export { LowvisSkin } from "./lowvis/studio/skin.jsx";
