//! The object shape maker (src/sculpt*) ported one to one: a recipe becomes a mesh, its report and its refusals.
//! See PORT-FULL.md and PORT-shapes.md (the lanes, the shared types and the pass line).
//!
//! One file per JS module. The map wrote the shared base (`buffer`, `matrix`, `noise`, `oracle`) and typed stubs;
//! each other file belongs to the lane its doc names:
//!
//! - shapes-recipe: recipe_read, recipe, recipe_partial, shapes, shapes_curved, shapes_loft_convex, loft_rings,
//!   curve, scatter_shape, surface_fields, part_fields, cutters, repeat, refusal_path, shape_examples, report,
//!   compare, views
//! - shapes-solids: part_geometry, geometry_shapes, three_sphere, three_box, three_cylinder, three_torus,
//!   three_extrude, earcut
//! - shapes-surface: detail, colours, scatter, scatter_items, group, thumb, three_color, three_quaternion,
//!   three_polyhedron, run
//! - shapes-cut: csg, solid, geometry_loft_convex, three_loft, three_convex

/// A recipe, a part or an answer object: JSON with the JS's key order.
pub type Json = cc_doc::Value;

// map: the shared base
pub mod buffer;
pub mod matrix;
pub mod noise;
pub mod oracle;

// shapes-recipe
pub mod compare;
pub mod curve;
pub mod cutters;
pub mod loft_rings;
pub mod part_fields;
pub mod recipe;
pub mod recipe_partial;
pub mod recipe_read;
pub mod refusal_path;
pub mod repeat;
pub mod report;
pub mod scatter_shape;
pub mod shape_examples;
pub mod shapes;
pub mod shapes_curved;
pub mod shapes_loft_convex;
pub mod surface_fields;
pub mod views;

// shapes-solids
pub mod earcut;
pub mod geometry_shapes;
pub mod part_geometry;
pub mod three_box;
pub mod three_cylinder;
pub mod three_extrude;
pub mod three_sphere;
pub mod three_torus;

// shapes-surface
pub mod colours;
pub mod detail;
pub mod group;
pub mod run;
pub mod scatter;
pub mod scatter_items;
pub mod three_color;
pub mod three_polyhedron;
pub mod three_quaternion;
pub mod thumb;

// shapes-cut
pub mod csg;
pub mod geometry_loft_convex;
pub mod solid;
pub mod three_convex;
pub mod three_loft;

// Imported model files (glTF binary, OBJ) as the page's loaders read them
pub mod model_import;
// sh-assets: imported model files (glTF binary, OBJ) as the Studio loads and stands them
pub mod sh_assets;
// lane fbx: FBX model files (three's FBXLoader), binary and ASCII
pub mod fbx;
// The picture half of the blueprint step (src/sculpt-blueprint.js): a model sheet cut into its masked views
pub mod blueprint;
