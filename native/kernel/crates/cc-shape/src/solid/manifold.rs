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

// manifold.rs — the public `Manifold` handle: a thin, immutable wrapper over
// `ManifoldImpl` (impl_mesh.rs) that ports the C++ `Manifold` API.
//
// This file owns the struct, its constructors and accessors, the geometric
// queries, simplification, affine transforms and warps, property editing,
// compose / decompose, and slice / project. The rest of the API lives in
// child modules so they can reach the private `imp` field:
// manifold_boolean.rs (booleans, plane splits, operator overloads),
// manifold_robust.rs (robust-engine repair entry points),
// manifold_meshgl.rs (MeshGL import/export entry points and the import
// body), manifold_meshgl_export.rs (the export body), manifold_shape.rs
// (primitive and extrusion constructors) and manifold_smooth.rs (normals,
// smoothing, refinement).

use crate::solid::boolean3;
use crate::solid::impl_mesh::ManifoldImpl;
use crate::solid::linalg::{mat4_to_mat3x4, scaling_matrix, translation_matrix, Mat3, Mat3x4, Vec3};
use crate::solid::types::{Error, RayHit};

#[derive(Clone)]
pub struct Manifold {
    imp: ManifoldImpl,
}

impl Default for Manifold {
    fn default() -> Self {
        Self::new()
    }
}

impl Manifold {
    pub fn new() -> Self {
        Self {
            imp: ManifoldImpl::new(),
        }
    }

    pub fn empty() -> Self {
        Self::new()
    }

    /// Create an empty manifold with a specific error status.
    pub fn make_empty(status: crate::solid::types::Error) -> Self {
        let mut imp = ManifoldImpl::new();
        imp.make_empty(status);
        Self { imp }
    }

    pub fn from_impl(imp: ManifoldImpl) -> Self {
        Self { imp }
    }

    pub fn as_impl(&self) -> &ManifoldImpl {
        &self.imp
    }

    pub fn into_impl(self) -> ManifoldImpl {
        self.imp
    }

    pub fn num_vert(&self) -> usize {
        self.imp.num_vert()
    }
    pub fn num_tri(&self) -> usize {
        self.imp.num_tri()
    }
    pub fn num_edge(&self) -> usize {
        self.imp.num_edge()
    }
    pub fn num_prop(&self) -> usize {
        self.imp.num_prop
    }
    pub fn num_prop_vert(&self) -> usize {
        self.imp.num_prop_vert()
    }
    pub fn is_empty(&self) -> bool {
        self.imp.is_empty()
    }
    pub fn status(&self) -> Error {
        self.imp.status
    }
    pub fn get_tolerance(&self) -> f64 {
        self.imp.tolerance
    }
    pub fn get_epsilon(&self) -> f64 {
        self.imp.epsilon
    }


    /// Port of C++ Manifold::OriginalID()
    pub fn original_id(&self) -> i32 {
        self.imp.mesh_relation.original_id
    }

    /// Soup impls (non-manifold geometry imported via
    /// [`Manifold::from_mesh_gl_robust`]) support only robust-engine
    /// booleans, transforms, bounding-box queries, hulls, and mesh export.
    /// Pairing-dependent operations call this and return an empty manifold
    /// with [`Error::NotManifold`] instead of walking incomplete halfedges.
    pub(crate) fn require_paired(&self) -> Option<Self> {
        if self.imp.is_soup {
            Some(Self::make_empty(Error::NotManifold))
        } else {
            None
        }
    }

    /// Port of C++ Manifold::AsOriginal()
    /// Removes all mesh relations (original IDs, face IDs, transforms) and
    /// recreates this as an original mesh with a new ID; exported face IDs
    /// then fall back to coplanar groups. To keep caller-assigned face IDs,
    /// import a MeshGL with `face_id` set instead (see
    /// [`Self::from_mesh_gl`]).
    pub fn as_original(&self) -> Self {
        if let Some(e) = self.require_paired() {
            return e;
        }
        if self.is_empty() {
            return self.clone();
        }
        let mut out = self.imp.clone();
        out.initialize_original();
        out.set_normals_and_coplanar();
        Self::from_impl(out)
    }

    /// Port of C++ Manifold::ReserveIDs()
    pub fn reserve_ids(n: u32) -> u32 {
        crate::solid::impl_mesh::reserve_ids(n)
    }

    /// Port of C++ Manifold::SetTolerance()
    pub fn set_tolerance(&self, tolerance: f64) -> Self {
        if let Some(e) = self.require_paired() {
            return e;
        }
        if self.is_empty() {
            return self.clone();
        }
        let mut out = self.imp.clone();
        // Matches C++ SetTolerance: operate on the `tolerance` field (which
        // drives coplanar grouping in mark_coplanar), not `epsilon`. When
        // raising tolerance, recompute coplanar groups *first* so the
        // colinear-edge collapse in simplify_topology can see the newly
        // co-planar regions, then simplify, then re-sort.
        if tolerance > out.tolerance {
            out.tolerance = tolerance;
            out.set_normals_and_coplanar();
            crate::solid::edge_op::simplify_topology(&mut out, 0);
            out.sort_geometry();
        } else {
            // Reducing tolerance: keep it at least epsilon.
            out.tolerance = out.epsilon.max(tolerance);
        }
        Self::from_impl(out)
    }




    /// Get the bounding box of this manifold.
    pub fn bounding_box(&self) -> crate::solid::types::Box {
        crate::solid::types::Box {
            min: self.imp.bbox.min,
            max: self.imp.bbox.max,
        }
    }



    pub fn compose(parts: &[Self]) -> Self {
        let impls: Vec<_> = parts.iter().map(|m| m.imp.clone()).collect();
        Self::from_impl(boolean3::compose_meshes(&impls))
    }

    pub fn decompose(&self) -> Vec<Self> {
        use crate::solid::disjoint_sets::DisjointSets;

        if let Some(e) = self.require_paired() {
            return vec![e];
        }
        let num_vert = self.imp.num_vert();
        if num_vert == 0 {
            // Propagate error status: errored manifolds decompose to [self]
            if self.imp.status != Error::NoError {
                return vec![self.clone()];
            }
            return vec![];
        }

        let uf = DisjointSets::new(num_vert as u32);
        for he in &self.imp.halfedge {
            if he.is_forward() {
                uf.unite(he.start_vert as u32, he.end_vert as u32);
            }
        }

        let mut component_indices = vec![0i32; num_vert];
        let num_components = uf.connected_components(&mut component_indices);

        if num_components <= 1 {
            return vec![self.clone()];
        }

        // Each component is gathered from its own vertices, faces and property
        // vertices, in their original order, so the cost does not grow with
        // the number of components. `vert_local` and `face_local` hold every
        // vertex's and face's index within its own component.
        let source = &self.imp;
        let num_tri = source.num_tri();
        let num_prop = source.num_prop;
        let mut vert_local = vec![0i32; num_vert];
        let mut verts: Vec<Vec<usize>> = vec![Vec::new(); num_components as usize];
        for (vert, &comp) in component_indices.iter().enumerate() {
            vert_local[vert] = verts[comp as usize].len() as i32;
            verts[comp as usize].push(vert);
        }
        let mut face_local = vec![0i32; num_tri];
        let mut faces: Vec<Vec<usize>> = vec![Vec::new(); num_components as usize];
        for face in 0..num_tri {
            let start = source.halfedge[3 * face].start_vert;
            if start >= 0 {
                let comp = component_indices[start as usize] as usize;
                face_local[face] = faces[comp].len() as i32;
                faces[comp].push(face);
            }
        }
        let mut prop_local = vec![0i32; source.num_prop_vert()];

        let mut meshes = Vec::new();
        for (verts, faces) in verts.iter().zip(&faces) {
            if faces.is_empty() {
                continue;
            }
            let edges = || faces.iter().flat_map(|&face| 3 * face..3 * face + 3);

            let mut imp = ManifoldImpl::new();
            imp.tolerance = source.tolerance;
            imp.vert_pos = verts.iter().map(|&v| source.vert_pos[v]).collect();
            if !source.vert_normal.is_empty() {
                imp.vert_normal = verts.iter().map(|&v| source.vert_normal[v]).collect();
            }
            if source.face_normal.len() == num_tri {
                imp.face_normal = faces.iter().map(|&f| source.face_normal[f]).collect();
            }
            if !source.halfedge_tangent.is_empty() {
                imp.halfedge_tangent = edges().map(|e| source.halfedge_tangent[e]).collect();
            }
            imp.mesh_relation.original_id = source.mesh_relation.original_id;
            imp.mesh_relation.mesh_id_transform = source.mesh_relation.mesh_id_transform.clone();
            if source.mesh_relation.tri_ref.len() == num_tri {
                imp.mesh_relation.tri_ref = faces
                    .iter()
                    .map(|&f| source.mesh_relation.tri_ref[f])
                    .collect();
            }
            imp.halfedge = edges().map(|e| source.halfedge[e]).collect();

            imp.num_prop = num_prop;
            if num_prop > 0 {
                let mut props: Vec<usize> = imp
                    .halfedge
                    .iter()
                    .filter(|edge| edge.prop_vert >= 0)
                    .map(|edge| edge.prop_vert as usize)
                    .collect();
                props.sort_unstable();
                props.dedup();
                for (new_prop, &old_prop) in props.iter().enumerate() {
                    prop_local[old_prop] = new_prop as i32;
                    imp.properties.extend_from_slice(
                        &source.properties[old_prop * num_prop..(old_prop + 1) * num_prop],
                    );
                }
            }
            for edge in &mut imp.halfedge {
                edge.start_vert = vert_local[edge.start_vert as usize];
                edge.end_vert = vert_local[edge.end_vert as usize];
                if edge.paired_halfedge >= 0 {
                    let paired = edge.paired_halfedge as usize;
                    edge.paired_halfedge = 3 * face_local[paired / 3] + (paired % 3) as i32;
                }
                if num_prop == 0 {
                    edge.prop_vert = edge.start_vert;
                } else if edge.prop_vert >= 0 {
                    edge.prop_vert = prop_local[edge.prop_vert as usize];
                }
            }

            imp.calculate_bbox();
            imp.sort_geometry();

            meshes.push(Self::from_impl(imp));
        }

        meshes
    }


}

#[path = "manifold_boolean.rs"]
mod boolean;


#[path = "manifold_meshgl.rs"]
mod meshgl;
pub(crate) use meshgl::AssembledRefs;

#[path = "manifold_meshgl_export.rs"]
mod meshgl_export;



