//! The real types the seam traits of the v3 port are implemented for. The JS passes three kinds of thing across those
//! seams: the compile result (compile.js compileMotion's `out`, with `out.ctx`), the skeleton (`out.ctx.sk`) and the
//! functions of the other motion3 modules (imported by name). In Rust they are:
//!
//! - `Compiled`: one finished compile (`compiler::compile::Out`, the real result) and the views of it the readers'
//!   ports hold in their own shapes (cc_doc values, cc-pose's skeleton and states, the qa halves' frames), each made
//!   once on first read. Every "what a module reads of `out`" trait is implemented for it: edit_lanes `CompiledOut`,
//!   qa/host `Out`, qa/seam_b `Out`, object_pose `PoseOut`, load `LoadOut`.
//! - The skeleton: `compiler::skeleton::Skeleton`; the readers that hold another shape get it from `conv`
//!   (`conv::pose_skeleton`, `conv::qa_skeleton`, `conv::fix_sk`). qa/seam_b `Sk` is implemented for qa/host's
//!   skeleton (`small.rs`), the one qa/explain's context and `Compiled` hand out.
//! - `Ports`: the functions of the motion3 modules, by JS name. Every "the other modules' functions" trait is
//!   implemented for it: edit_lanes `Lanes` (with `type Out = Compiled`), compiler/seam `Env` (installed per thread with
//!   `seam::install(Rc::new(Ports::default()))`), skills/host `Host`, bricks/host `Host`.
//!
//! The traits whose real type is a per-compile view the compiler makes while it runs (before a `Compiled` exists) are
//! implemented for the view types their group names: compiler/seam `HoldHook` (object_keys::HoldHook over a KeysHost on
//! the running `compiler::compile::Out`), fix/ext `Host` (a fix engine over `compiler::compile::Engine` and the fix take
//! `fix::take::Out`). compiler `Engine` and compiler/pose `PoseHooks` are already real: `CompileEngine` and `Hooks` in
//! compiler/compile.rs.
pub mod conv;
mod small;
// group seam-lanes
mod compiled_out;
mod lanes;
pub use lanes::set_clock;
mod load_out;
mod pose_out;
// group seam-qa
pub mod fix_host;
mod qa_out;
// group seam-qb
mod explain;
mod qb_out;
// group seam-env
pub mod bricks_host;
mod env;
pub mod hold;
pub mod keys;
mod skills_host;
// group m3-held: a raw take's compile result (literal.js rawOut, rawCompile) and the held framing's merged out
// (shot-held.js compiledSubjects)
pub mod raw_out;
pub mod subjects;
// group raw-lanes: edit_lanes `Lanes` over a raw take's out, for the views, beats and trace of its visual
pub mod raw_lanes;

use std::cell::OnceCell;
use std::ops::Deref;
use std::rc::Rc;

use cc_doc::Value;
use cc_pose::m::motion3_compiler_skeleton as ps;

use super::compiler::compile::Out as CompileOut;
use super::compiler::skeleton::Skeleton;
use super::free_motion::FreeCache;
use super::object_pose::PoseCache;
use super::qa::explain::Ctx as ExplainCtx;
use super::qa::host as qh;
use super::qa::seam_b as qb;

/// The motion3 modules' functions (see the module head). It holds nothing: the modules keep their own caches (body.rs
/// per model) or take them from the `Compiled` they are called on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ports;

/// One compile and its views. The views are read from `out` once, on first use: a compile that solves again (a repair,
/// a recompile, a fix pass between its solves) is read through a new `Compiled`. `O` is how the compile is held: a
/// finished one is owned (`Rc`, the default); one still running (the fixes' QA, the hold hook) is borrowed
/// (`Compiled<&Out>`), so every view trait is implemented for both.
pub struct Compiled<O: Deref<Target = CompileOut> = Rc<CompileOut>> {
	pub out: O,
	pub ports: Ports,
	/// object-pose's caches for this compile result (PoseOut::pose_cache).
	pub pose_cache: PoseCache,
	/// free-motion's caches for this spec and scene (PoseOut::free_cache).
	pub free_cache: FreeCache,
	spec: OnceCell<Value>,
	scene: OnceCell<Value>,
	keys: OnceCell<Vec<Value>>,
	pose_sk: OnceCell<ps::Skeleton>,
	pose_states: OnceCell<Vec<Option<ps::State>>>,
	qa_sk: OnceCell<qh::Skeleton>,
	qa_frames: OnceCell<Vec<qh::Frame>>,
	b_frames: OnceCell<Vec<qb::Frame>>,
	/// qa/host Out's reads of out.baked and out.fixed (qa_out.rs).
	qa: qa_out::QaCache,
	pub(crate) qb: qb_out::QbCells,
}

impl Compiled {
	pub fn new(out: CompileOut) -> Compiled {
		Compiled::of(Rc::new(out))
	}
}

impl<O: Deref<Target = CompileOut>> Compiled<O> {
	pub fn of(out: O) -> Compiled<O> {
		Compiled {
			out,
			ports: Ports,
			pose_cache: PoseCache::default(),
			free_cache: FreeCache::default(),
			spec: OnceCell::new(),
			scene: OnceCell::new(),
			keys: OnceCell::new(),
			pose_sk: OnceCell::new(),
			pose_states: OnceCell::new(),
			qa_sk: OnceCell::new(),
			qa_frames: OnceCell::new(),
			b_frames: OnceCell::new(),
			qa: qa_out::QaCache::default(),
			qb: qb_out::QbCells::default(),
		}
	}
	/// out.ctx.sk (the compiler's).
	pub fn sk(&self) -> &Skeleton {
		&self.out.ctx.sk
	}
	/// out.ctx.spec as JSON data.
	pub fn spec_value(&self) -> &Value {
		self.spec.get_or_init(|| conv::value_of(&self.out.ctx.spec))
	}
	/// out.ctx.scene as JSON data.
	pub fn scene_value(&self) -> &Value {
		self.scene.get_or_init(|| conv::value_of(&self.out.ctx.scene))
	}
	/// out.keys as JSON data.
	pub fn keys_value(&self) -> &[Value] {
		self.keys.get_or_init(|| self.out.keys.borrow().iter().map(|k| conv::value_of(&k.to_js())).collect())
	}
	/// out.ctx.sk as cc-pose holds it.
	pub fn pose_sk(&self) -> &ps::Skeleton {
		self.pose_sk.get_or_init(|| conv::pose_skeleton(self.sk()))
	}
	/// out.frames[i].s as cc-pose holds it (None: a frame not solved).
	pub fn pose_state(&self, i: usize) -> Option<&ps::State> {
		self.pose_states.get_or_init(|| self.out.frames.borrow().iter().map(|f| f.as_ref().map(|f| conv::pose_state(&f.s))).collect()).get(i)?.as_ref()
	}
	/// out.ctx.sk as the first half of qa reads it.
	pub fn qa_sk(&self) -> &qh::Skeleton {
		self.qa_sk.get_or_init(|| conv::qa_skeleton(self.sk()))
	}
	/// out.frames as the first half of qa reads them (a frame not solved: the empty frame).
	pub fn qa_frames(&self) -> &[qh::Frame] {
		self.qa_frames.get_or_init(|| self.out.frames.borrow().iter().map(|f| f.as_ref().map(|f| conv::qa_frame(f)).unwrap_or_default()).collect())
	}
	/// out.frames as the second half of qa reads them (a frame not solved: the empty frame).
	pub fn b_frames(&self) -> &[qb::Frame] {
		self.b_frames.get_or_init(|| self.out.frames.borrow().iter().map(|f| f.as_ref().map(|f| conv::b_frame(f)).unwrap_or_default()).collect())
	}
}

/// qa/explain.js's context X as both qa halves read it: the first half's context (qa/explain.rs Ctx) and the compile it
/// explains (the second half reads its frames in its own shape). qa/seam_b `Explain` is implemented for it.
pub struct Explained<'a, O: Deref<Target = CompileOut> = Rc<CompileOut>> {
	pub x: &'a ExplainCtx<'a>,
	pub c: &'a Compiled<O>,
}
