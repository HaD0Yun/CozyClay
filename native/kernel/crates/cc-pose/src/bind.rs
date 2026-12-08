//! cc-pose bound into the kernel (PORT-pose.md, pose-bind): the IK core in the value form the other modules call
//! it in (`tv`), and the pose session the kernel's `pose` method runs (`session`).
pub mod tv;
pub mod timing;
pub mod session;
pub mod lanes;
pub mod rigs;
