//! Pose and IK editing ported one to one from the Studio's JS (PORT-pose.md): the IK solver and its keys
//! (src/motion/ik*.js, range pins, fingers, contact and collision fixes), the motion domain's edits that a project
//! saves (src/domains/motion.js and its parts, the motion commands), the pose handles' logic (posestudio.jsx,
//! pose-gizmo.js, finger handles, key ghosts), and the parts of the old solver src/motion3 those reach. The JS is the
//! specification; `trace` checks each module on the calls recorded from the JS (tools/oracle/pose).
pub mod trace;
pub mod types;
pub mod m;
pub mod bind;
// a scene's shot document of version 7, read as the Studio reads it (page-pose)
pub mod shot_document;
// Auto Pose's input to its network and the handle state, ported from src/poser (lane rest)
pub mod poser;
// the poses of a made card in the frame of its root, and back (src/made-pose.js; lane camera-rest)
pub mod made_pose;
