// boolean_stage_progress.rs — NOT A C++ PORT. The exact boolean's optional
// stage sink, a Rust extension mirrored 1:1 from manifold-sharp's
// BooleanStageProgress.cs: a
// `StageSink` that `boolean3::boolean_with_token_and_stage`,
// `Boolean3::new_with_token_and_stage` and
// `boolean_result::boolean_result_with_token_and_stage` take, and invoke with
// the cumulative marks below at the cancel gates that close each heavy stage.
// Its one caller is convex_dilation.rs's union tree.
//
// A side channel only: the sink is invoked between stages, reads nothing and is
// handed nothing but a constant, so every computed value is the one the
// variants without it produce. `None` is the pre-existing code.
//
// The marks are one boolean's own completed fraction, from stage times
// measured on two warm unions (the edge-face intersection passes 32-54%,
// simplify_topology 22-33%, triangulation 7-16%, the closing sort 2-21%,
// winding and edge assembly the rest). They are estimates, not a contract; a
// mark only has to be monotone and at most 1. The last is reported after
// simplify_topology, so a caller never hears 1.0 before the boolean returns.

/// A boolean's stage sink: hears this boolean's own completed fraction.
pub type StageSink<'a> = Option<&'a (dyn Fn(f64) + Sync)>;

/// After `intersect12` P→Q.
pub const AFTER_INTERSECT_PQ: f64 = 0.22;
/// After `intersect12` Q→P.
pub const AFTER_INTERSECT_QP: f64 = 0.44;
/// After `winding03` on P.
pub const AFTER_WINDING_P: f64 = 0.46;
/// After `winding03` on Q.
pub const AFTER_WINDING_Q: f64 = 0.48;
/// After the edge assembly (`append_whole_edges`).
pub const AFTER_ASSEMBLY: f64 = 0.53;
/// After `face2tri` and `reorder_halfedges`.
pub const AFTER_TRIANGULATION: f64 = 0.63;
/// After `create_properties` and `update_reference`.
pub const AFTER_REFERENCE: f64 = 0.64;
/// After `simplify_topology`; only the closing sort remains.
pub const AFTER_SIMPLIFY: f64 = 0.90;

/// Invoke `stage` with `mark` when a sink is present.
#[inline]
pub(crate) fn report(stage: StageSink<'_>, mark: f64) {
    if let Some(s) = stage {
        s(mark);
    }
}
