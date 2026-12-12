//! cc-pose bound into the kernel (PORT-pose.md, pose-bind): the IK core in the value form the other modules call
//! it in (`tv`), and the pose session the kernel's `pose` method runs (`session`).
pub mod tv;
pub mod timing;
pub mod session;
pub mod lanes;
pub mod rigs;
pub mod playback;
// a pose drag's solves, clamp and bakes on the live rig (page-pose)
pub mod drag;
// the motion domain's remaining page operations: fingers, Auto Pose's write, the range pin panel, key moves (pose-rest)
pub mod rest;
// the Full-Body lane's + key and key delete (md-timeline)
pub mod md_timeline;
// the object range pins' rebuild the page asks after a take change (md-pick)
pub mod md_pick;
// the fix rows (move, copy, remove, rest key, merge) and the key bar's Fill hand-over (tr-ik)
pub mod fix_rows;
