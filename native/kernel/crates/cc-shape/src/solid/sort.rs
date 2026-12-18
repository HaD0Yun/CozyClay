// sort.rs — Phase 5: SortGeometry, Morton codes, vertex/face sorting
//
// Ports src/sort.cpp from the Manifold C++ library.
// The Collider is stubbed (Phase 10 will implement it fully).

use crate::solid::impl_mesh::ManifoldImpl;
use crate::solid::linalg::Vec3;
use crate::solid::types::Box as BBox;

// -----------------------------------------------------------------------
// Morton code (30-bit, 10 bits per axis)
// -----------------------------------------------------------------------

const K_NO_CODE: u32 = 0xFFFF_FFFFu32;

/// Element count from which the passes below run in parallel; above C++'s
/// `kSeqThreshold` (1e4), as they are cheap per element. Each is a per-element
/// map or update or a stable integer-key sort, so the result is sequential's.
const PAR_THRESHOLD: usize = 100_000;

/// Spread the low 10 bits of v into bits 0,3,6,9,...,27 (every 3rd bit).
/// This is the inverse of the interleaving needed for a 3D Morton code.
#[inline]
fn spread_bits3(mut v: u32) -> u32 {
    v = 0xFF0000FFu32 & v.wrapping_mul(0x00010001u32);
    v = 0x0F00F00Fu32 & v.wrapping_mul(0x00000101u32);
    v = 0xC30C30C3u32 & v.wrapping_mul(0x00000011u32);
    v = 0x49249249u32 & v.wrapping_mul(0x00000005u32);
    v
}

/// Compute a 30-bit Morton code for a position within the given bounding box.
/// Returns K_NO_CODE for NaN positions (unreferenced vertices).
pub fn morton_code(position: Vec3, bbox: &BBox) -> u32 {
    if position.x.is_nan() {
        return K_NO_CODE;
    }
    morton_code_impl(position, bbox)
}

fn morton_code_impl(position: Vec3, bbox: &BBox) -> u32 {
    let range = bbox.max - bbox.min;
    let xyz = (position - bbox.min) / range;
    let x_f = (1024.0 * xyz.x).min(1023.0).max(0.0);
    let y_f = (1024.0 * xyz.y).min(1023.0).max(0.0);
    let z_f = (1024.0 * xyz.z).min(1023.0).max(0.0);
    let x = spread_bits3(x_f as u32);
    let y = spread_bits3(y_f as u32);
    let z = spread_bits3(z_f as u32);
    x * 4 + y * 2 + z
}

// -----------------------------------------------------------------------
// SortVerts
// -----------------------------------------------------------------------

/// Sorts vertices by their Morton code and removes NaN-flagged vertices.
/// Updates all halfedge vertex references accordingly.
pub fn sort_verts(mesh: &mut ManifoldImpl) {
    let num_vert = mesh.vert_pos.len();
    let bbox = mesh.bbox;

    // Compute Morton code for each vertex
    let vert_pos = &mesh.vert_pos;
    let vert_morton: Vec<u32> =
        crate::solid::par::maybe_par_map(num_vert, PAR_THRESHOLD, |v| morton_code(vert_pos[v], &bbox));

    // Build sorted index array (a stable sort, so equal codes keep index order)
    let mut vert_new2old: Vec<i32> = (0..num_vert as i32).collect();
    crate::solid::par::maybe_par_sort_by_key(&mut vert_new2old, PAR_THRESHOLD, |&v| {
        vert_morton[v as usize]
    });

    // Find how many survive (NaN verts get K_NO_CODE, sort to end)
    let new_num_vert = vert_new2old.partition_point(|&v| vert_morton[v as usize] < K_NO_CODE);
    let vert_new2old_trimmed = &vert_new2old[..new_num_vert];

    reindex_verts(mesh, vert_new2old_trimmed, num_vert);

    // Permute vert positions (only surviving verts)
    let old_pos = std::mem::take(&mut mesh.vert_pos);
    mesh.vert_pos = crate::solid::par::maybe_par_map(new_num_vert, PAR_THRESHOLD, |v| {
        old_pos[vert_new2old_trimmed[v] as usize]
    });

    // Permute vert normals if present
    if mesh.vert_normal.len() == num_vert {
        let old_n = std::mem::take(&mut mesh.vert_normal);
        mesh.vert_normal = crate::solid::par::maybe_par_map(new_num_vert, PAR_THRESHOLD, |v| {
            old_n[vert_new2old_trimmed[v] as usize]
        });
    }
}

/// Updates halfedge start/end vert indices from old→new index mapping.
/// `vert_new2old[new] = old` — we invert to get `vert_old2new[old] = new`.
pub fn reindex_verts(mesh: &mut ManifoldImpl, vert_new2old: &[i32], old_num_vert: usize) {
    let mut vert_old2new = vec![-1i32; old_num_vert];
    for (new_idx, &old_idx) in vert_new2old.iter().enumerate() {
        vert_old2new[old_idx as usize] = new_idx as i32;
    }
    let has_prop = mesh.num_prop > 0;
    crate::solid::par::maybe_par_for_each_mut(&mut mesh.halfedge, PAR_THRESHOLD, |edge| {
        if edge.start_vert < 0 {
            return;
        }
        edge.start_vert = vert_old2new[edge.start_vert as usize];
        edge.end_vert = vert_old2new[edge.end_vert as usize];
        if !has_prop {
            edge.prop_vert = edge.start_vert;
        }
    });
}

// -----------------------------------------------------------------------
// GetFaceBoxMorton
// -----------------------------------------------------------------------

/// Computes per-face bounding boxes and Morton codes.
/// Faces with removed halfedges (pairedHalfedge < 0) get K_NO_CODE.
pub fn get_face_box_morton(mesh: &ManifoldImpl) -> (Vec<BBox>, Vec<u32>) {
    let num_tri = mesh.num_tri();
    let bbox = mesh.bbox;
    crate::solid::par::maybe_par_map(num_tri, PAR_THRESHOLD, |face| {
        let mut face_box = BBox::default();
        if mesh.halfedge[3 * face].paired_halfedge < 0 {
            return (face_box, K_NO_CODE);
        }
        let mut center = Vec3::new(0.0, 0.0, 0.0);
        for i in 0..3 {
            let pos = mesh.vert_pos[mesh.halfedge[3 * face + i].start_vert as usize];
            center = center + pos;
            face_box.union_point(pos);
        }
        center = center / 3.0;
        (face_box, morton_code_impl(center, &bbox))
    })
    .into_iter()
    .unzip()
}

// -----------------------------------------------------------------------
// SortFaces / GatherFaces
// -----------------------------------------------------------------------

/// Sorts faces by Morton code, removing faces flagged for removal (K_NO_CODE).
/// Updates `face_box` and `face_morton` in-place.
pub fn sort_faces(mesh: &mut ManifoldImpl, face_box: &mut Vec<BBox>, face_morton: &mut Vec<u32>) {
    let num_tri = face_box.len();
    let mut face_new2old: Vec<usize> = (0..num_tri).collect();

    // Stable sort by Morton code (removed tris get K_NO_CODE → sorted last)
    crate::solid::par::maybe_par_sort_by_key(&mut face_new2old, PAR_THRESHOLD, |&f| face_morton[f]);

    // Trim removed faces
    let new_num_tri = face_new2old.partition_point(|&f| face_morton[f] < K_NO_CODE);
    face_new2old.truncate(new_num_tri);

    // Permute face_morton and face_box to match new order
    let old_morton = std::mem::take(face_morton);
    let old_box = std::mem::take(face_box);
    let order = &face_new2old;
    *face_morton = crate::solid::par::maybe_par_map(new_num_tri, PAR_THRESHOLD, |f| old_morton[order[f]]);
    *face_box = crate::solid::par::maybe_par_map(new_num_tri, PAR_THRESHOLD, |f| old_box[order[f]]);

    gather_faces(mesh, &face_new2old);
}

/// Reorders halfedges (and related arrays) according to face_new2old permutation.
pub fn gather_faces(mesh: &mut ManifoldImpl, face_new2old: &[usize]) {
    let num_tri = face_new2old.len();
    let old_num_tri = mesh.num_tri();

    // Permute tri_ref if present
    if mesh.mesh_relation.tri_ref.len() == old_num_tri {
        let old_tri_ref = std::mem::take(&mut mesh.mesh_relation.tri_ref);
        mesh.mesh_relation.tri_ref =
            crate::solid::par::maybe_par_map(num_tri, PAR_THRESHOLD, |f| old_tri_ref[face_new2old[f]]);
    }

    // Permute face normals if present
    if mesh.face_normal.len() == old_num_tri {
        let old_normals = std::mem::take(&mut mesh.face_normal);
        mesh.face_normal =
            crate::solid::par::maybe_par_map(num_tri, PAR_THRESHOLD, |f| old_normals[face_new2old[f]]);
    }

    // Build faceOld2New for pairedHalfedge remapping
    let mut face_old2new = vec![-1i32; old_num_tri];
    for (new_f, &old_f) in face_new2old.iter().enumerate() {
        face_old2new[old_f] = new_f as i32;
    }

    // Gather halfedges from old layout into new
    let old_halfedge = std::mem::take(&mut mesh.halfedge);
    let old_tangent = std::mem::take(&mut mesh.halfedge_tangent);
    let has_tangent = !old_tangent.is_empty();

    mesh.halfedge = crate::solid::par::maybe_par_map(3 * num_tri, PAR_THRESHOLD, |new_edge_idx| {
        let old_edge_idx = 3 * face_new2old[new_edge_idx / 3] + new_edge_idx % 3;
        let mut edge = old_halfedge[old_edge_idx];
        // Remap pairedHalfedge
        if edge.paired_halfedge >= 0 {
            let paired_old_face = (edge.paired_halfedge / 3) as usize;
            let offset = edge.paired_halfedge % 3;
            edge.paired_halfedge = 3 * face_old2new[paired_old_face] + offset;
        }
        edge
    });
    if has_tangent {
        mesh.halfedge_tangent =
            crate::solid::par::maybe_par_map(3 * num_tri, PAR_THRESHOLD, |new_edge_idx| {
                old_tangent[3 * face_new2old[new_edge_idx / 3] + new_edge_idx % 3]
            });
    }
}

// -----------------------------------------------------------------------
// CompactProps
// -----------------------------------------------------------------------

/// Removes unreferenced property vertices and reindexes propVerts.
pub fn compact_props(mesh: &mut ManifoldImpl) {
    if mesh.num_prop == 0 {
        return;
    }
    let num_prop = mesh.num_prop;
    let num_prop_verts = mesh.properties.len() / num_prop;

    // Mark which prop verts are referenced
    let mut keep = vec![false; num_prop_verts];
    for edge in &mesh.halfedge {
        if edge.prop_vert >= 0 && (edge.prop_vert as usize) < num_prop_verts {
            keep[edge.prop_vert as usize] = true;
        }
    }

    // Build prefix sum for old→new mapping
    let mut prop_old2new = vec![0i32; num_prop_verts + 1];
    for i in 0..num_prop_verts {
        prop_old2new[i + 1] = prop_old2new[i] + if keep[i] { 1 } else { 0 };
    }
    let new_num_prop_verts = prop_old2new[num_prop_verts] as usize;

    // Compact properties array
    let old_prop = mesh.properties.clone();
    mesh.properties.resize(num_prop * new_num_prop_verts, 0.0);
    for old_idx in 0..num_prop_verts {
        if !keep[old_idx] {
            continue;
        }
        let new_idx = prop_old2new[old_idx] as usize;
        for p in 0..num_prop {
            mesh.properties[new_idx * num_prop + p] = old_prop[old_idx * num_prop + p];
        }
    }

    // Remap propVert indices in halfedges
    for edge in mesh.halfedge.iter_mut() {
        if edge.prop_vert >= 0 {
            edge.prop_vert = prop_old2new[edge.prop_vert as usize];
        }
    }
}

// -----------------------------------------------------------------------
// SortGeometry — main entry point
// -----------------------------------------------------------------------

/// Sorts vertices and faces by Morton code, removes flagged-for-deletion
/// elements, and compacts property arrays. Should be called after
/// `create_halfedges()` to finalize the mesh topology.
///
/// Note: Collider construction is done in Phase 10.
pub fn sort_geometry(mesh: &mut ManifoldImpl) {
    if mesh.halfedge.is_empty() {
        mesh.collider = crate::solid::collider::Collider::default();
        return;
    }
    sort_verts(mesh);
    let (mut face_box, mut face_morton) = get_face_box_morton(mesh);
    sort_faces(mesh, &mut face_box, &mut face_morton);
    if mesh.halfedge.is_empty() {
        mesh.collider = crate::solid::collider::Collider::default();
        return;
    }
    // Cache the face BVH on the mesh (C++ builds collider_ here in
    // SortGeometry); query sites reuse it instead of rebuilding per query.
    mesh.collider = crate::solid::collider::Collider::new(face_box, face_morton);
    compact_props(mesh);

    debug_assert!(
        mesh.halfedge.len() % 6 == 0,
        "Not an even number of halfedges after sorting (expected multiple of 6, got {})",
        mesh.halfedge.len()
    );
}

/// Counts faces whose true bounding box cannot find its own leaf in the mesh's
/// cached collider.
///
/// A box always overlaps itself, so on a closed mesh with more than one face
/// this is zero exactly when the collider was built from the geometry the mesh
/// currently holds. Anything above zero means the impl is lying about itself:
/// some site moved or added geometry without re-running `sort_geometry`, and the
/// booleans that query this collider will silently miss real intersections
/// before failing somewhere else entirely.
///
/// **It reports false misses, so only assert on it for meshes that avoid both
/// cases.** Neither is a collider fault:
/// - Faces with an unpaired halfedge — soup, or anything mid-`remove_degenerates`
///   — get no box from `get_face_box_morton` (it returns `K_NO_CODE` and leaves
///   the default empty box), and `collisions_with_boxes` skips empty queries.
///   Every such face counts as a miss.
/// - A mesh of 0 or 1 faces builds a collider with no internal nodes, and the
///   query returns immediately. Its one face counts as a miss.
///
/// Test-only — production code never asks, because every site that changes
/// geometry is supposed to finish with `sort_geometry`.
#[cfg(test)]
pub(crate) fn collider_self_misses(mesh: &ManifoldImpl) -> usize {
    let (face_box, _) = get_face_box_morton(mesh);
    let mut found_itself = vec![false; face_box.len()];
    mesh.collider
        .collisions_with_boxes(&face_box, false, |query_idx, leaf_idx| {
            if query_idx == leaf_idx {
                found_itself[query_idx] = true;
            }
        });
    found_itself.iter().filter(|found| !**found).count()
}

// -----------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------
