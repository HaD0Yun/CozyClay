// par.rs — determinism-preserving parallel execution helpers
//
// Mirrors the C++ `autoPolicy` pattern (parallel.h): each site opts into
// parallelism above a size threshold, staying sequential for small inputs.
// Unlike upstream MANIFOLD_PAR (which allows nondeterministic vertex order in
// some phases), only sites whose output is provably identical to the
// sequential build are parallelized — per-index maps with indexed writes, and
// collect-then-sort pipelines whose final sort is a total order. This keeps
// the `parallel` feature bit-exact with the sequential reference.
//
// The sites, with the size at which each goes parallel (manifold-sharp's
// Par.cs mirrors this list; keep it current):
//   face_op.rs            `calculate_vert_normals`, per-vertex map    10,000 verts
//   face_op_triangulate.rs `face2tri_ct` triangulation, map_ct       512 faces
//                         `face2tri` writes, runs of 4,096 faces into
//                         disjoint `split_at_mut` slices             2 runs
//   boolean3_kernels.rs   `intersect12` query map_ct; result stable
//                         sort and gathers                           10,000
//                         `winding03` unbroken-edge search, chunks of
//                         1,024 halfedges (unions stay sequential)   10 chunks
//                         `winding03` per-vert winding query map_ct  1,000 verts
//   boolean_result.rs     `EdgeGroups::new` stable sort of the
//                         AddNewEdgeVerts edge lists                 10,000 entries
//   sort.rs               `sort_geometry`: Morton codes, stable sorts,
//                         vertex/face/halfedge/tangent gathers        100,000
//                         (PAR_THRESHOLD; per-call n is verts, tris
//                         or 3 * tris)
//   edge_op_flag_passes.rs edge-flag scans of `collapse_short_edges`,
//                         `collapse_colinear_edges`, `swap_degenerates`
//                         (filter; collapses/swaps stay sequential)  100,001 halfedges
//                                                                    (FLAG_PAR_THRESHOLD)
//   edge_op_orbits.rs     `orbit_owners` for `split_pinched_verts` and
//                         `dedupe_edges` (walks capped at 64 steps,
//                         then one sequential pass)                  100,001 halfedges
//                                                                    (ORBIT_PAR_THRESHOLD)
//                         `dedupe_edges` per-owner orbit map         12,500 owners
//   sdf.rs                level-set voxel evaluation                 10,000 voxels
//   minkowski.rs          per-face hull maps                         8
//   robust/intersection_graph.rs (via progress.rs) map_ct stages     64 / 16
//   robust/soup.rs        `compute_self_intersections` rows, any_ct 1,000 triangles
//
// One site is an existential "any" rather than a map: `maybe_par_any_ct`, the
// Auto engine's self-intersection pre-check
// (robust/soup.rs `compute_self_intersections`, rows of 1,000+ triangles).
// It returns no array but a boolean identical to the sequential loop's,
// because "some index hits" does not depend on which index is found first or
// how many ran (see its doc). Shared with manifold-sharp's
// `Par.MaybeParAnyCt` (its commit 1d9162c).

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_map<T, F>(n: usize, _threshold: usize, f: F) -> Vec<T>
where
    F: Fn(usize) -> T,
{
    (0..n).map(f).collect()
}

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_filter<F>(n: usize, _threshold: usize, pred: F) -> Vec<usize>
where
    F: Fn(usize) -> bool,
{
    (0..n).filter(|&i| pred(i)).collect()
}

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_sort_by_key<T, K, F>(v: &mut [T], _threshold: usize, key: F)
where
    K: Ord,
    F: Fn(&T) -> K,
{
    v.sort_by_key(key);
}

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_for_each<T, F>(items: Vec<T>, _threshold: usize, f: F)
where
    F: Fn(T),
{
    items.into_iter().for_each(f);
}

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_for_each_mut<T, F>(v: &mut [T], _threshold: usize, f: F)
where
    F: Fn(&mut T),
{
    v.iter_mut().for_each(f);
}

/// Sequential fallback: identical output to the parallel version.
pub fn maybe_par_map_ct<T, F>(
    n: usize,
    threshold: usize,
    token: Option<&crate::solid::cancel::CancelToken>,
    f: F,
) -> Option<Vec<T>>
where
    F: Fn(usize) -> T,
{
    let Some(token) = token else {
        return Some(maybe_par_map(n, threshold, f));
    };
    (0..n)
        .map(|i| {
            if token.is_cancelled() {
                None
            } else {
                Some(f(i))
            }
        })
        .collect()
}

/// Sequential fallback: identical verdict to the parallel version.
pub fn maybe_par_any_ct<L, I, F>(
    n: usize,
    _threshold: usize,
    token: Option<&crate::solid::cancel::CancelToken>,
    local_init: I,
    predicate: F,
) -> Option<bool>
where
    I: Fn() -> L,
    F: Fn(usize, &mut L) -> bool,
{
    seq_any_ct(n, token, local_init, predicate)
}

/// The sequential loop both builds' [`maybe_par_any_ct`] reduce to.
fn seq_any_ct<L, I, F>(
    n: usize,
    token: Option<&crate::solid::cancel::CancelToken>,
    local_init: I,
    predicate: F,
) -> Option<bool>
where
    I: Fn() -> L,
    F: Fn(usize, &mut L) -> bool,
{
    let mut local = local_init();
    for i in 0..n {
        if token.is_some_and(|t| t.is_cancelled()) {
            return None;
        }
        if predicate(i, &mut local) {
            return Some(true);
        }
    }
    Some(false)
}

