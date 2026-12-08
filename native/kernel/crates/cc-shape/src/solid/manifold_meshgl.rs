// MeshGL conversion methods for Manifold
// Extracted from manifold.rs for file size management. This file holds every
// public import/export entry point and the import body; the export body
// (`get_mesh_gl_impl`) lives in manifold_meshgl_export.rs.
//
// The import/export bodies are generic over the mesh precision and index
// types, mirroring the C++ `Impl::Impl(const MeshGLP<Precision, I>&)` and
// `GetMeshGLImpl<Precision, I>` templates: the f32/u32 instantiation narrows
// exactly where the C++ float instantiation does, and the f64/u64
// instantiation is lossless into and out of the f64 kernel.

use super::Manifold;
use crate::solid::impl_mesh::ManifoldImpl;
use crate::solid::linalg::{IVec3, Mat3x4, Vec3};
use crate::solid::types::{MeshGL, MeshGL64, MeshGLP, MeshIndex, MeshPrecision};

/// Per-triangle references and relations the robust engine supplies for a
/// mesh it assembled ([`Manifold::from_mesh_gl64_robust_assembled`]).
pub(crate) struct AssembledRefs {
    pub tri_ref: Vec<crate::solid::types::TriRef>,
    pub relations: std::collections::BTreeMap<i32, crate::solid::types::Relation>,
}

/// How the import treats non-manifold connectivity.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ImportMode {
    /// Reject with `Error::NotManifold` (existing behavior, byte-identical).
    Strict,
    /// Keep geometrically closed + orientable geometry as a triangle soup
    /// (`ManifoldImpl::is_soup`) for the robust boolean engine; reject only
    /// with `Error::NotClosed` when even that fails.
    AllowSoup,
}

impl Manifold {
    /// Import a single-precision mesh, matching C++ `Manifold(const MeshGL&)`.
    ///
    /// Provenance survives the import, as in the reference: each triangle
    /// keeps `mesh.face_id[tri]` (any caller-chosen value; many triangles may
    /// share one, coplanar or not), and each run keeps its
    /// `run_original_id`. When `run_original_id` is empty the whole mesh gets
    /// one freshly reserved ID; to know the ID up front, set
    /// `run_original_id = vec![Manifold::reserve_ids(1)]` and leave
    /// `run_index` empty. Booleans on both engines carry both through (the
    /// robust engine gives every output triangle the `TriRef` of the input
    /// triangle it is a piece of), and an exported
    /// mesh's `run_original_id[run]` and `face_id[tri]` name the input mesh
    /// and input face each output triangle lies on. [`Self::original_id`]
    /// stays -1 for an imported mesh (the input is the original, not this
    /// Manifold), and [`Self::as_original`] discards the face IDs.
    ///
    /// The imported [`Self::get_tolerance`] is `mesh.tolerance`, but at least
    /// `f32::EPSILON * bbox.scale()`: single-precision positions are only that
    /// exact, so Booleans treat smaller differences as rounding.
    pub fn from_mesh_gl(mesh: &MeshGL) -> Self {
        Self::from_mesh_impl(mesh, ImportMode::Strict, false, None)
    }

    /// Import a double-precision mesh directly into the f64 kernel. Unlike
    /// [`Self::from_mesh_gl`], no narrowing occurs anywhere on this path:
    /// coordinates, run transforms, tangents, and tolerance are consumed at
    /// full f64 precision, matching C++ `Manifold(const MeshGL64&)`.
    /// Indices still truncate to 32 bits exactly as the C++ import's
    /// `uint32_t` casts do — the kernel indexes vertices with 32 bits.
    /// Face IDs and run original IDs are kept as in [`Self::from_mesh_gl`].
    pub fn from_mesh_gl64(mesh: &MeshGL64) -> Self {
        Self::from_mesh_impl(mesh, ImportMode::Strict, false, None)
    }



    /// Import a mesh of any supported precision and index width — e.g. an
    /// f64-vertex / u32-index `MeshGLP<f64, u32>` — without first converting
    /// its buffers to [`MeshGL`] or [`MeshGL64`].
    ///
    /// This is the generic body the C++ templates as
    /// `Impl::Impl(const MeshGLP<Precision, I>&)`; the C++ publicly exposes
    /// only its `MeshGL` and `MeshGL64` instantiations, which here are
    /// [`Self::from_mesh_gl`] (`P = f32, I = u32`) and [`Self::from_mesh_gl64`]
    /// (`P = f64, I = u64`) — calling this with those parameters gives
    /// identical results. Precision follows `P`: `f32` data is widened into
    /// the f64 kernel exactly as [`Self::from_mesh_gl`] does, `f64` data is
    /// consumed losslessly. Indices follow `I` but the kernel indexes
    /// vertices with 32 bits, so `u64` indices wider than 32 bits truncate
    /// as the C++ import's `uint32_t` casts do. Face IDs and run original
    /// IDs are kept as in [`Self::from_mesh_gl`].
    pub fn from_mesh_glp<P: MeshPrecision, I: MeshIndex>(mesh: &MeshGLP<P, I>) -> Self {
        Self::from_mesh_impl(mesh, ImportMode::Strict, false, None)
    }



    fn from_mesh_impl<P: MeshPrecision, I: MeshIndex>(
        mesh: &MeshGLP<P, I>,
        mode: ImportMode,
        skip_swap: bool,
        refs: Option<AssembledRefs>,
    ) -> Self {
        let num_vert = mesh.num_vert() as u32;
        let num_tri = mesh.num_tri();

        // Validation checks matching C++ Impl::Impl(const MeshGLP&)
        if num_vert == 0 && num_tri == 0 {
            return Self::make_empty(crate::solid::types::Error::NoError);
        }
        if num_vert < 4 || num_tri < 4 {
            return Self::make_empty(match mode {
                ImportMode::Strict => crate::solid::types::Error::NotManifold,
                ImportMode::AllowSoup => crate::solid::types::Error::NotClosed,
            });
        }
        if mesh.num_prop.to_u64() < 3 {
            return Self::make_empty(crate::solid::types::Error::MissingPositionProperties);
        }
        if mesh.merge_from_vert.len() != mesh.merge_to_vert.len() {
            return Self::make_empty(crate::solid::types::Error::MergeVectorsDifferentLengths);
        }
        if !mesh.run_transform.is_empty()
            && 12 * mesh.run_original_id.len() != mesh.run_transform.len()
        {
            return Self::make_empty(crate::solid::types::Error::TransformWrongLength);
        }
        if !mesh.run_original_id.is_empty()
            && !mesh.run_index.is_empty()
            && mesh.run_original_id.len() + 1 != mesh.run_index.len()
            && mesh.run_original_id.len() != mesh.run_index.len()
        {
            return Self::make_empty(crate::solid::types::Error::RunIndexWrongLength);
        }
        if !mesh.face_id.is_empty() && mesh.face_id.len() != num_tri {
            return Self::make_empty(crate::solid::types::Error::FaceIdWrongLength);
        }
        if !mesh.vert_properties.iter().all(|x| x.to_f64().is_finite()) {
            return Self::make_empty(crate::solid::types::Error::NonFiniteVertex);
        }
        if !mesh.run_transform.iter().all(|x| x.to_f64().is_finite()) {
            return Self::make_empty(crate::solid::types::Error::InvalidConstruction);
        }
        if !mesh.halfedge_tangent.iter().all(|x| x.to_f64().is_finite()) {
            return Self::make_empty(crate::solid::types::Error::InvalidConstruction);
        }

        // Check merge indices are in bounds. Like the C++ import, u64 indices are
        // first truncated to u32 (the kernel's index width).
        for i in 0..mesh.merge_from_vert.len() {
            if mesh.merge_from_vert[i].to_u64() as u32 >= num_vert
                || mesh.merge_to_vert[i].to_u64() as u32 >= num_vert
            {
                return Self::make_empty(crate::solid::types::Error::MergeIndexOutOfBounds);
            }
        }

        // Check tri_verts are in bounds
        for &v in &mesh.tri_verts {
            if v.to_u64() as u32 >= num_vert {
                return Self::make_empty(crate::solid::types::Error::VertexOutOfBounds);
            }
        }

        let mut imp = ManifoldImpl::new();
        let num_prop = mesh.num_prop.to_u64() as usize;
        imp.num_prop = num_prop.saturating_sub(3);

        imp.vert_pos = (0..mesh.num_vert())
            .map(|i| {
                let p = mesh.get_vert_pos(i);
                Vec3::new(p[0].to_f64(), p[1].to_f64(), p[2].to_f64())
            })
            .collect();

        if imp.num_prop > 0 {
            imp.properties = (0..mesh.num_vert())
                .flat_map(|i| {
                    let offset = i * num_prop;
                    mesh.vert_properties[offset + 3..offset + num_prop]
                        .iter()
                        .map(|&v| v.to_f64())
                        .collect::<Vec<_>>()
                })
                .collect();
        }

        // Build prop2vert mapping from merge vectors
        let has_merges = !mesh.merge_from_vert.is_empty();
        let needs_prop_map = imp.num_prop > 0 && has_merges;
        let prop2vert: Vec<i32> = if has_merges {
            let mut p2v: Vec<i32> = (0..num_vert as i32).collect();
            for i in 0..mesh.merge_from_vert.len() {
                p2v[mesh.merge_from_vert[i].to_u64() as u32 as usize] =
                    mesh.merge_to_vert[i].to_u64() as u32 as i32;
            }
            p2v
        } else {
            vec![]
        };

        // Set up mesh relations from runOriginalID (matches C++ MeshGL constructor)
        let run_index: Vec<usize> = if mesh.run_index.is_empty() {
            vec![0, 3 * num_tri]
        } else {
            let mut ri: Vec<usize> = mesh
                .run_index
                .iter()
                .map(|&v| v.to_u64() as usize)
                .collect();
            // The two branches mirror the C++ MeshGL constructor's.
            #[allow(clippy::if_same_then_else)]
            if ri.len() == mesh.run_original_id.len() {
                ri.push(3 * num_tri);
            } else if ri.len() == 1 {
                ri.push(3 * num_tri);
            }
            ri
        };
        let mut run_original_id: Vec<u32> = mesh.run_original_id.clone();
        let num_runs = run_original_id.len().max(1);
        let start_id = crate::solid::impl_mesh::reserve_ids(num_runs as u32) as i32;
        if run_original_id.is_empty() {
            run_original_id.push(start_id as u32);
        }

        // Build tri_ref for all input tris
        let mut all_tri_ref: Vec<crate::solid::types::TriRef> =
            vec![crate::solid::types::TriRef::default(); num_tri];
        for (i, &orig_id) in run_original_id.iter().enumerate() {
            let mesh_id = start_id + i as i32;
            let run_start = if i < run_index.len() {
                run_index[i] / 3
            } else {
                num_tri
            };
            let run_end = if i + 1 < run_index.len() {
                run_index[i + 1] / 3
            } else {
                num_tri
            };
            for tri in run_start..run_end {
                if tri < all_tri_ref.len() {
                    all_tri_ref[tri].mesh_id = mesh_id;
                    all_tri_ref[tri].original_id = orig_id as i32;
                    all_tri_ref[tri].face_id =
                        if !mesh.face_id.is_empty() && tri < mesh.face_id.len() {
                            mesh.face_id[tri].to_u64() as i32
                        } else {
                            -1
                        };
                    all_tri_ref[tri].coplanar_id = tri as i32;
                }
            }
            let transform = if mesh.run_transform.len() >= (i + 1) * 12 {
                let m = &mesh.run_transform[i * 12..i * 12 + 12];
                Mat3x4::from_cols(
                    Vec3::new(m[0].to_f64(), m[1].to_f64(), m[2].to_f64()),
                    Vec3::new(m[3].to_f64(), m[4].to_f64(), m[5].to_f64()),
                    Vec3::new(m[6].to_f64(), m[7].to_f64(), m[8].to_f64()),
                    Vec3::new(m[9].to_f64(), m[10].to_f64(), m[11].to_f64()),
                )
            } else {
                Mat3x4::identity()
            };
            // run_flags is a bitmask (#1718): bit 0 = backside, bit 1 = hasNormals.
            let flags = if i < mesh.run_flags.len() {
                mesh.run_flags[i]
            } else {
                0
            };
            let back_side = (flags & 1) != 0;
            // Defensively require >= 3 extra props so a caller setting the bit on a
            // too-small MeshGL doesn't make us read past the slot 0..2 bounds.
            let run_has_normals = (flags & 2) != 0 && imp.num_prop >= 3;
            imp.mesh_relation.mesh_id_transform.insert(
                mesh_id,
                crate::solid::types::Relation {
                    original_id: orig_id as i32,
                    transform,
                    back_side,
                    has_normals: run_has_normals,
                },
            );
        }

        let keep_coplanar = refs.is_some();
        if let Some(refs) = refs {
            all_tri_ref = refs.tri_ref;
            imp.mesh_relation.mesh_id_transform = refs.relations;
        }

        // Build triangles, filtering out degenerates from merges
        let mut tri_prop: Vec<IVec3> = Vec::with_capacity(num_tri);
        let mut tri_vert: Vec<IVec3> = Vec::new();
        if needs_prop_map {
            tri_vert.reserve(num_tri);
        }
        imp.mesh_relation.tri_ref.clear();
        imp.mesh_relation.tri_ref.reserve(num_tri);

        for i in 0..num_tri {
            let t = mesh.get_tri_verts(i);
            // Indices truncate to u32 like the C++ import's uint32_t casts; the
            // bounds check above already ran on the truncated values.
            let t = [
                t[0].to_u64() as u32,
                t[1].to_u64() as u32,
                t[2].to_u64() as u32,
            ];
            let tri_p = IVec3::new(t[0] as i32, t[1] as i32, t[2] as i32);
            let tri_v = if prop2vert.is_empty() {
                tri_p
            } else {
                IVec3::new(
                    prop2vert[t[0] as usize],
                    prop2vert[t[1] as usize],
                    prop2vert[t[2] as usize],
                )
            };

            // Skip degenerate triangles (where merged verts collapse)
            if tri_v.x != tri_v.y && tri_v.y != tri_v.z && tri_v.z != tri_v.x {
                if needs_prop_map {
                    tri_prop.push(tri_p);
                    tri_vert.push(tri_v);
                } else {
                    tri_prop.push(tri_v);
                }
                imp.mesh_relation.tri_ref.push(all_tri_ref[i]);
            }
        }

        imp.create_halfedges(&tri_prop, &tri_vert);

        // Import halfedge tangents from MeshGL (flat f32 array, 4 per halfedge)
        if !mesh.halfedge_tangent.is_empty() {
            let n_tangents = mesh.halfedge_tangent.len() / 4;
            imp.halfedge_tangent
                .resize(n_tangents, crate::solid::linalg::Vec4::new(0.0, 0.0, 0.0, 0.0));
            for i in 0..n_tangents {
                imp.halfedge_tangent[i] = crate::solid::linalg::Vec4::new(
                    mesh.halfedge_tangent[4 * i].to_f64(),
                    mesh.halfedge_tangent[4 * i + 1].to_f64(),
                    mesh.halfedge_tangent[4 * i + 2].to_f64(),
                    mesh.halfedge_tangent[4 * i + 3].to_f64(),
                );
            }
        }

        if !imp.is_manifold() {
            return Self::make_empty(crate::solid::types::Error::NotManifold);
        }

        // A Manifold created from input mesh is never an original
        imp.mesh_relation.original_id = -1;

        // C++ pipeline: DedupePropVerts, SetNormalsAndCoplanar,
        // RemoveDegenerates, RemoveUnreferencedVerts, SortGeometry
        // Note: CleanupTopology omitted — it would fix opposite-face meshes but
        // conflicts with is_manifold check ordering.
        imp.dedupe_prop_verts();
        imp.calculate_bbox();
        // The mesh's tolerance raises epsilon and tolerance alike, and a
        // single-precision mesh's tolerance is floored at an f32 step of its
        // scale: its positions are only that exact, so differences below it
        // are rounding, not shape.
        //
        // Output change (manifold-sharp must mirror it in its `MeshGL`
        // import): the f32 floor is new. Without it a Boolean on f32 input
        // treated the input as exact to 1e-12 of its scale and kept edges far
        // shorter than an f32 step, needles whose corners coincide when the
        // result is exported as a `MeshGL`. Evidence:
        // `edge_op::tests::test_single_precision_import_tolerance_is_an_f32_step`
        // and `test_union_leaves_no_edge_shorter_than_tolerance` (MatterCAD's
        // thread-and-core union exported two such triangles; now none).
        // Expected values that moved: Thingi10K #1147177, imported as single
        // precision, reads 3202 verts, 6420 tris, genus 5 instead of 3206,
        // 6424, genus 4 (`thingi_1147177_import_counts`). A `MeshGL64` import
        // is unchanged.
        imp.set_epsilon(mesh.tolerance.to_f64(), P::IS_SINGLE);
        // Supplied references keep their own coplanar groups (the flood fill
        // still sets the face normals).
        let kept: Vec<i32> = if keep_coplanar {
            imp.mesh_relation
                .tri_ref
                .iter()
                .map(|r| r.coplanar_id)
                .collect()
        } else {
            Vec::new()
        };
        imp.set_normals_and_coplanar();
        for (r, &c) in imp.mesh_relation.tri_ref.iter_mut().zip(&kept) {
            r.coplanar_id = c;
        }
        if skip_swap {
            // remove_degenerates without its swap_degenerates stage; see
            // `Self::from_mesh_gl64_robust_assembled`.
            crate::solid::edge_op::cleanup_topology(&mut imp);
            crate::solid::edge_op::collapse_short_edges(&mut imp, 0);
            crate::solid::face_op::calculate_vert_normals(&mut imp);
        } else {
            crate::solid::edge_op::remove_degenerates(&mut imp, 0);
        }
        imp.remove_unreferenced_verts();
        imp.sort_geometry();
        Self { imp }
    }

    pub fn get_mesh_gl(&self, normal_idx: i32) -> MeshGL {
        self.get_mesh_gl_impl(normal_idx)
    }

    /// Export a double-precision mesh straight from the f64 kernel. Unlike
    /// [`Self::get_mesh_gl`], nothing narrows on this path — coordinates,
    /// tangents, transforms, and tolerance come out at full f64 precision — and
    /// the tolerance is *not* floored at `f32::EPSILON * bbox.scale()`, matching
    /// C++ `GetMeshGL64` vs `GetMeshGL`.
    pub fn get_mesh_gl64(&self, normal_idx: i32) -> MeshGL64 {
        self.get_mesh_gl_impl(normal_idx)
    }

    /// Export a mesh of any supported precision and index width, e.g.
    /// `get_mesh_glp::<f64, u32>(-1)` for f64 vertices with u32 indices.
    ///
    /// This is the generic body the C++ templates as
    /// `GetMeshGLImpl<Precision, I>`; the C++ publicly exposes only its
    /// `GetMeshGL` and `GetMeshGL64` instantiations, which here are
    /// [`Self::get_mesh_gl`] (`P = f32, I = u32`) and [`Self::get_mesh_gl64`]
    /// (`P = f64, I = u64`). Precision follows `P`: `f32` narrows every value
    /// and floors the exported tolerance at `f32::EPSILON * bbox.scale()`
    /// like [`Self::get_mesh_gl`]; `f64` is lossless and leaves the tolerance
    /// unfloored like [`Self::get_mesh_gl64`]. The kernel indexes with 32
    /// bits; `I` only sets the width of the exported index buffers.
    pub fn get_mesh_glp<P: MeshPrecision, I: MeshIndex>(&self, normal_idx: i32) -> MeshGLP<P, I> {
        self.get_mesh_gl_impl(normal_idx)
    }



    fn apply_epsilon(&mut self, epsilon: f64) {
        self.imp.set_epsilon(epsilon, false);
    }
} // impl Manifold
