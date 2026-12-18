// Copyright 2026 Lars Brubaker
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

// Phase 11: Boolean Operations (Core)
//
// C++ sources: src/boolean3.cpp (531 lines), src/boolean_result.cpp (889 lines)
//
// This module implements the edge-face intersection detection algorithm from
// boolean3.cpp. The result is consumed by boolean_result.rs to assemble the
// output mesh.
//
// Key notation (from the C++ source):
// - P and Q are the two input manifolds, R is the output
// - Dimensions: vert=0, edge=1, face=2, solid=3
// - X = winding-number quantity, S = "shadow" subset of X
// - p1q2 = edges of P intersecting faces of Q
// - x12 = winding contribution at each intersection
// - v12 = 3D position of each intersection vertex

use crate::solid::boolean_stage_progress::{self as stage_marks, report as report_stage, StageSink};
use crate::solid::cancel::{is_cancelled, CancelToken};
use crate::solid::impl_mesh::ManifoldImpl;
use crate::solid::linalg::{dot, IVec3, Vec3};
use crate::solid::types::{Box as BBox, Error, Halfedge, OpType, RayHit, TriRef};

// The floating-point kernels (shadow01, kernel11/02/12) and the broadphase
// drivers (intersect12, winding03) live in boolean3_kernels.rs.
#[path = "boolean3_kernels.rs"]
mod boolean3_kernels;
use boolean3_kernels::{intersect12, kernel12, winding03};

// ---------------------------------------------------------------------------
// Intersections — sparse intersection data between two meshes
// ---------------------------------------------------------------------------

/// Stores the intersections of edges of one mesh with faces of the other.
/// In forward mode: edges of P with faces of Q.
/// In reverse mode: edges of Q with faces of P.
#[derive(Clone, Default)]
pub struct Intersections {
    /// Pairs [edge_idx, face_idx] — in forward mode [p1, q2], reverse [q1, p2]
    pub p1q2: Vec<[i32; 2]>,
    /// Winding number contribution at each intersection
    pub x12: Vec<i32>,
    /// 3D position of each intersection vertex
    pub v12: Vec<Vec3>,
}

// ---------------------------------------------------------------------------
// Boolean3 — the core intersection computation
// ---------------------------------------------------------------------------

/// Computes all edge-face intersections and winding numbers between two meshes.
pub struct Boolean3 {
    pub xv12: Intersections,
    pub xv21: Intersections,
    pub w03: Vec<i32>,
    pub w30: Vec<i32>,
    pub expand_p: bool,
    pub valid: bool,
}

// ---------------------------------------------------------------------------
// Boolean3 constructor
// ---------------------------------------------------------------------------

impl Boolean3 {
    /// Compute all intersections between meshes inP and inQ for the given op.
    pub fn new(in_p: &ManifoldImpl, in_q: &ManifoldImpl, op: OpType) -> Self {
        match Self::new_with_token(in_p, in_q, op, None) {
            Some(b3) => b3,
            // Unreachable: `is_cancelled(None)` is always false, so none of the
            // cancellation arms below can be taken. The debug assert makes a
            // future refactor that breaks that reasoning fail loudly in tests,
            // while release stays total — degrading to an invalid
            // (empty-result) Boolean3 rather than panicking in production.
            None => {
                debug_assert!(
                    false,
                    "Boolean3::new_with_token returned None for a None token; \
                     only a cancelled token can produce None"
                );
                Boolean3 {
                    xv12: Intersections::default(),
                    xv21: Intersections::default(),
                    w03: Vec::new(),
                    w30: Vec::new(),
                    expand_p: op == OpType::Add,
                    valid: false,
                }
            }
        }
    }

    /// [`Boolean3::new`] with cooperative cancellation. `None` means `token`
    /// was cancelled; no usable intersection data was produced.
    ///
    /// The check placement mirrors C++ `Boolean3::Boolean3`
    /// (boolean3.cpp:497-560): one phase-boundary check before launching each
    /// of the four heavy stages, plus the intra-stage checks that
    /// [`intersect12`] and [`winding03`] carry.
    pub fn new_with_token(
        in_p: &ManifoldImpl,
        in_q: &ManifoldImpl,
        op: OpType,
        token: Option<&CancelToken>,
    ) -> Option<Self> {
        Self::new_with_token_and_stage(in_p, in_q, op, token, None)
    }

    /// [`Boolean3::new_with_token`] with an optional stage sink
    /// ([`crate::solid::boolean_stage_progress`]), a side channel that changes no
    /// computed value. Mirrors manifold-sharp's `Boolean3.NewWithToken`
    /// overload.
    pub fn new_with_token_and_stage(
        in_p: &ManifoldImpl,
        in_q: &ManifoldImpl,
        op: OpType,
        token: Option<&CancelToken>,
        stage: StageSink<'_>,
    ) -> Option<Self> {
        let expand_p = op == OpType::Add;

        if in_p.is_empty() || in_q.is_empty() || !in_p.bbox.does_overlap_box(&in_q.bbox) {
            return Some(Boolean3 {
                xv12: Intersections::default(),
                xv21: Intersections::default(),
                w03: vec![0; in_p.num_vert()],
                w30: vec![0; in_q.num_vert()],
                expand_p,
                valid: true,
            });
        }

        // Level 3: find all edge-face intersections in both directions
        let t_total = crate::solid::timing::start();
        let t = crate::solid::timing::start();
        // Phase-boundary fast-path: skip launching the next stage if cancel
        // fired between stages (C++ boolean3.cpp:530/536/552/558).
        if is_cancelled(token) {
            return None;
        }
        let xv12 = intersect12(in_p, in_q, expand_p, true, token)?;
        crate::solid::timing::print("  Intersect12 P->Q", t);
        report_stage(stage, stage_marks::AFTER_INTERSECT_PQ);
        let t = crate::solid::timing::start();
        if is_cancelled(token) {
            return None;
        }
        let xv21 = intersect12(in_p, in_q, expand_p, false, token)?;
        crate::solid::timing::print("  Intersect12 Q->P", t);
        report_stage(stage, stage_marks::AFTER_INTERSECT_QP);

        if xv12.x12.len() > i32::MAX as usize || xv21.x12.len() > i32::MAX as usize {
            return Some(Boolean3 {
                xv12: Intersections::default(),
                xv21: Intersections::default(),
                w03: Vec::new(),
                w30: Vec::new(),
                expand_p,
                valid: false,
            });
        }

        // Compute winding numbers via flood fill
        let t = crate::solid::timing::start();
        if is_cancelled(token) {
            return None;
        }
        let w03 = winding03(in_p, in_q, &xv12.p1q2, expand_p, true, token)?;
        crate::solid::timing::print("  Winding03 P", t);
        report_stage(stage, stage_marks::AFTER_WINDING_P);
        let t = crate::solid::timing::start();
        if is_cancelled(token) {
            return None;
        }
        let w30 = winding03(in_p, in_q, &xv21.p1q2, expand_p, false, token)?;
        crate::solid::timing::print("  Winding03 Q", t);
        report_stage(stage, stage_marks::AFTER_WINDING_Q);
        crate::solid::timing::print("Intersections (total)", t_total);

        Some(Boolean3 {
            xv12,
            xv21,
            w03,
            w30,
            expand_p,
            valid: true,
        })
    }
}

// ---------------------------------------------------------------------------
// compose_meshes — concatenate disjoint meshes (C++ CsgLeafNode::Compose)
// ---------------------------------------------------------------------------

/// C++ `std::max(a, b)`: `b` when `a < b`, else `a` (a NaN `b` loses, a NaN `a` stays).
fn cpp_max(a: f64, b: f64) -> f64 {
    if a < b {
        b
    } else {
        a
    }
}

/// Concatenate disjoint meshes into one, as C++ `CsgLeafNode::Compose`
/// (csg_tree.cpp) does for the library's disjoint union: the halfedges, vertex
/// and face normals, tangents and properties are copied with their indices
/// offset, the epsilon and tolerance are the inputs' largest before the
/// clean-up, and the result goes through `RemoveDegenerates`, `SortGeometry`
/// and `IncrementMeshIDs`. The face normals stay the copied ones.
///
/// Parity: the taken-in port rebuilt the halfedges from triangles, cleaned up
/// at the combined box's own epsilon without the swap stage and recomputed the
/// face normals afterwards; the library the JS runs does not.
///
/// Mesh IDs: C++ shifts node `i`'s IDs by `i * meshIDCounter` before
/// `IncrementMeshIDs` hands out fresh IDs in sorted order; renumbering each
/// input's IDs to 1, 2, 3, ... in that same order gives the same ranks.
pub fn compose_meshes(meshes: &[ManifoldImpl]) -> ManifoldImpl {
    if meshes.is_empty() {
        return ManifoldImpl::new();
    }
    if meshes.len() == 1 {
        return meshes[0].clone();
    }
    let mut epsilon = -1.0f64;
    let mut tolerance = -1.0f64;
    let mut bbox = BBox::new();
    let (mut num_vert, mut num_edge, mut num_tri, mut num_prop_vert) = (0usize, 0usize, 0usize, 0usize);
    let mut vert_indices = Vec::with_capacity(meshes.len());
    let mut edge_indices = Vec::with_capacity(meshes.len());
    let mut tri_indices = Vec::with_capacity(meshes.len());
    let mut prop_vert_indices = Vec::with_capacity(meshes.len());
    let mut num_prop_out = 0usize;
    for mesh in meshes {
        if mesh.status != Error::NoError {
            let mut out = ManifoldImpl::new();
            out.status = mesh.status;
            return out;
        }
        // The inputs are materialized (identity transform): new scale = old scale.
        let scale = mesh.bbox.scale();
        let mut node_epsilon = mesh.epsilon;
        node_epsilon *= cpp_max(1.0, scale / scale);
        node_epsilon = cpp_max(node_epsilon, crate::solid::types::K_PRECISION * scale);
        if !node_epsilon.is_finite() {
            node_epsilon = -1.0;
        }
        epsilon = cpp_max(epsilon, node_epsilon);
        tolerance = cpp_max(tolerance, mesh.tolerance);
        bbox = bbox.union_box(&mesh.bbox);

        vert_indices.push(num_vert);
        edge_indices.push(num_edge * 2);
        tri_indices.push(num_tri);
        prop_vert_indices.push(num_prop_vert);
        num_vert += mesh.num_vert();
        num_edge += mesh.num_edge();
        num_tri += mesh.num_tri();
        num_prop_out = num_prop_out.max(mesh.num_prop);
        num_prop_vert += if mesh.num_prop == 0 { 1 } else { mesh.properties.len() / mesh.num_prop };
    }

    let mut out = ManifoldImpl::new();
    out.epsilon = epsilon;
    out.tolerance = tolerance;
    out.bbox = bbox;
    out.vert_pos = Vec::with_capacity(num_vert);
    out.vert_normal = Vec::with_capacity(num_vert);
    out.halfedge = Vec::with_capacity(2 * num_edge);
    out.face_normal = Vec::with_capacity(num_tri);
    out.halfedge_tangent = vec![crate::solid::linalg::Vec4::new(0.0, 0.0, 0.0, 0.0); 2 * num_edge];
    if num_prop_out > 0 {
        out.num_prop = num_prop_out;
        out.properties = vec![0.0; num_prop_out * num_prop_vert];
    }

    let mut tri_refs: Vec<TriRef> = Vec::with_capacity(num_tri);
    let mut merged_transforms = std::collections::BTreeMap::new();
    let mut next_local = 1i32;
    for (i, mesh) in meshes.iter().enumerate() {
        let tangent_at = edge_indices[i];
        out.halfedge_tangent[tangent_at..tangent_at + mesh.halfedge_tangent.len()]
            .copy_from_slice(&mesh.halfedge_tangent);
        let (next_vert, next_edge, next_prop) =
            (vert_indices[i] as i32, edge_indices[i] as i32, prop_vert_indices[i] as i32);
        let has_prop = mesh.num_prop > 0;
        for h in &mesh.halfedge {
            out.halfedge.push(Halfedge {
                start_vert: h.start_vert + next_vert,
                end_vert: h.end_vert + next_vert,
                paired_halfedge: h.paired_halfedge + next_edge,
                prop_vert: if has_prop { h.prop_vert + next_prop } else { next_prop },
            });
        }
        if has_prop {
            let num_prop = mesh.num_prop;
            for (row, chunk) in mesh.properties.chunks(num_prop).enumerate() {
                let at = num_prop_out * (prop_vert_indices[i] + row);
                out.properties[at..at + chunk.len()].copy_from_slice(chunk);
            }
        }
        out.vert_pos.extend_from_slice(&mesh.vert_pos);
        out.vert_normal.extend_from_slice(&mesh.vert_normal);
        out.face_normal.extend_from_slice(&mesh.face_normal);

        let mut local = std::collections::HashMap::new();
        for (id, rel) in &mesh.mesh_relation.mesh_id_transform {
            local.insert(*id, next_local);
            merged_transforms.insert(next_local, rel.clone());
            next_local += 1;
        }
        for tri_ref in &mesh.mesh_relation.tri_ref {
            tri_refs.push(TriRef {
                mesh_id: local.get(&tri_ref.mesh_id).copied().unwrap_or(tri_ref.mesh_id),
                ..*tri_ref
            });
        }
    }
    out.mesh_relation.tri_ref = tri_refs;
    out.mesh_relation.mesh_id_transform = merged_transforms;
    out.mesh_relation.original_id = -1;

    // required to remove parts that are smaller than the tolerance
    crate::solid::edge_op::remove_degenerates(&mut out, 0);
    out.sort_geometry();
    out.increment_mesh_ids();
    out
}

// ---------------------------------------------------------------------------
// boolean — public entry point
// ---------------------------------------------------------------------------

/// Perform a 3D boolean operation on two manifold meshes.
///
/// For overlapping meshes, uses the full Boolean3 intersection algorithm.
/// For disjoint meshes, uses fast-path shortcuts.
pub fn boolean(mesh_a: &ManifoldImpl, mesh_b: &ManifoldImpl, op: OpType) -> ManifoldImpl {
    boolean_with_token(mesh_a, mesh_b, op, None)
}

/// [`boolean`] with cooperative cancellation.
///
/// A cancelled operation yields an empty mesh whose `status` is
/// [`Error::Cancelled`], matching what C++ produces via `MakeEmpty(Cancelled)`
/// at every checkpoint (execution_impl.h:150-160, boolean_result.cpp:758-770).
pub fn boolean_with_token(
    mesh_a: &ManifoldImpl,
    mesh_b: &ManifoldImpl,
    op: OpType,
    token: Option<&CancelToken>,
) -> ManifoldImpl {
    boolean_with_token_and_stage(mesh_a, mesh_b, op, token, None)
}

/// [`boolean_with_token`] with an optional stage sink
/// ([`crate::solid::boolean_stage_progress`]), a side channel that changes no
/// computed value: the sink hears this one boolean's completed fraction at its
/// stage boundaries; the fast paths report nothing. Mirrors manifold-sharp's
/// `Boolean3Functions.BooleanWithToken` overload.
pub fn boolean_with_token_and_stage(
    mesh_a: &ManifoldImpl,
    mesh_b: &ManifoldImpl,
    op: OpType,
    token: Option<&CancelToken>,
    stage: StageSink<'_>,
) -> ManifoldImpl {
    // Entry gate: a token cancelled before the call wins over every fast path
    // below, including the empty-input ones. C++ does the same at its outermost
    // gates (csg_tree.cpp:172, execution_impl.cpp's static factories), so an
    // already-cancelled context never reports NoError.
    if is_cancelled(token) {
        return cancelled_impl();
    }
    // The exact engine's kernels assume complete halfedge pairing; soup
    // impls (robust import of non-manifold geometry) must use the robust
    // engine instead. Unreachable for all pre-existing callers: is_soup is
    // false everywhere outside the from_mesh_gl_robust path.
    if mesh_a.is_soup || mesh_b.is_soup {
        let mut out = ManifoldImpl::new();
        out.make_empty(Error::NotManifold);
        return out;
    }
    if mesh_a.is_empty() {
        return match op {
            OpType::Add => mesh_b.clone(),
            OpType::Intersect => ManifoldImpl::new(),
            OpType::Subtract => ManifoldImpl::new(),
        };
    }
    if mesh_b.is_empty() {
        return match op {
            OpType::Add | OpType::Subtract => mesh_a.clone(),
            OpType::Intersect => ManifoldImpl::new(),
        };
    }

    if !mesh_a.bbox.does_overlap_box(&mesh_b.bbox) {
        // Non-overlapping fast paths. For Subtract, we still run through the full
        // boolean_result to preserve both meshes' run metadata (C++ behavior).
        match op {
            OpType::Add => return compose_meshes(&[mesh_a.clone(), mesh_b.clone()]),
            OpType::Intersect => return ManifoldImpl::new(),
            OpType::Subtract => {} // fall through to full boolean
        }
    }

    // Full boolean — compute intersections
    let Some(bool3) = Boolean3::new_with_token_and_stage(mesh_a, mesh_b, op, token, stage) else {
        return cancelled_impl();
    };
    if !bool3.valid {
        // Parity: the library answers an overflowing boolean with status ResultTooLarge
        // (boolean_result.cpp Result).
        let mut out = ManifoldImpl::new();
        out.status = Error::ResultTooLarge;
        return out;
    }

    crate::solid::boolean_result::boolean_result_with_token_and_stage(
        mesh_a, mesh_b, op, &bool3, token, stage,
    )
}




/// The observable result of an interrupted operation: an empty mesh carrying
/// [`Error::Cancelled`]. Mirrors C++ `MakeEmpty(Manifold::Error::Cancelled)`.
pub(crate) fn cancelled_impl() -> ManifoldImpl {
    let mut out = ManifoldImpl::new();
    out.make_empty(Error::Cancelled);
    out
}

/// Cast a ray segment from `origin` to `endpoint` against `mesh`, returning
/// all triangle intersections sorted by parametric distance.
///
/// Mirrors C++ `Manifold::Impl::RayCast(vec3, vec3)` in boolean3.cpp.
/// Builds a degenerate single-edge Impl representing the ray, then uses
/// Kernel12 (edge-face intersection) with the mesh BVH to find hits.
pub fn ray_cast(mesh: &ManifoldImpl, origin: Vec3, endpoint: Vec3) -> Vec<RayHit> {
    if mesh.is_empty() {
        return vec![];
    }
    let dir = endpoint - origin;
    if dot(dir, dir) == 0.0 {
        return vec![];
    }

    // Build a minimal single-edge Impl representing the ray segment.
    // halfedge[0]: forward (0→1), halfedge[1]: backward (1→0).
    let mut ray_impl = ManifoldImpl::new();
    ray_impl.vert_pos = vec![origin, endpoint];
    ray_impl.vert_normal = vec![Vec3::splat(0.0), Vec3::splat(0.0)];
    ray_impl.halfedge = vec![
        Halfedge {
            start_vert: 0,
            end_vert: 1,
            paired_halfedge: 1,
            prop_vert: 0,
        },
        Halfedge {
            start_vert: 1,
            end_vert: 0,
            paired_halfedge: 0,
            prop_vert: 0,
        },
    ];
    ray_impl.face_normal = vec![Vec3::splat(0.0)];

    // Query the mesh's cached face BVH (C++ RayCast uses collider_).
    let collider = &mesh.collider;

    // Ray AABB for BVH query.
    let ray_box = BBox::from_points(
        Vec3::new(
            origin.x.min(endpoint.x),
            origin.y.min(endpoint.y),
            origin.z.min(endpoint.z),
        ),
        Vec3::new(
            origin.x.max(endpoint.x),
            origin.y.max(endpoint.y),
            origin.z.max(endpoint.z),
        ),
    );

    // Determine which component axis is largest for stable t computation.
    let abs_dir = Vec3::new(dir.x.abs(), dir.y.abs(), dir.z.abs());
    let t_axis = if abs_dir.x > abs_dir.y && abs_dir.x > abs_dir.z {
        0usize
    } else if abs_dir.y > abs_dir.z {
        1
    } else {
        2
    };

    let mut hits: Vec<RayHit> = Vec::new();

    // Query BVH with ray AABB and test each candidate triangle.
    collider.collisions_with_boxes(std::slice::from_ref(&ray_box), false, |_qi, tri| {
        // halfedge 0 (forward) vs triangle tri; expand_p=false, forward=true.
        let (s, v) = kernel12(0, tri, &ray_impl, mesh, &ray_impl, mesh, false, true);
        if s != 0 && v.x.is_finite() {
            // Compute parametric t along the ray.
            let origin_t = [origin.x, origin.y, origin.z][t_axis];
            let dir_t = [dir.x, dir.y, dir.z][t_axis];
            let v_t = [v.x, v.y, v.z][t_axis];
            let t = (v_t - origin_t) / dir_t;
            if (0.0..=1.0).contains(&t) {
                hits.push(RayHit {
                    face_id: tri as u64,
                    distance: t,
                    position: v,
                    normal: mesh.face_normal[tri],
                });
            }
        }
    });

    hits.sort_by(|a, b| {
        a.distance
            .partial_cmp(&b.distance)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits
}

