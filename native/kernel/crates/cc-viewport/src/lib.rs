//! The Studio viewport drawn by the kernel (the last lane "page" of PORT-FULL.md): cc-view's session and draw list,
//! sculpt meshes from cc-shape and looks from cc-gpu bound into one draw list (list.rs), drawn by cc-gpu (paint.rs),
//! in the page through WebGPU (web.rs, the module under src/kernel/viewport/) and natively through Metal or Vulkan
//! (examples/viewport-picture.rs, the same code path). See PORT-page.md.
pub mod list;
pub mod paint;
// PORT-BIND.md: a document at a frame as the final picture's draw list (lane bind-video)
pub mod picture;
// PORT-BIND.md: the page's export, stills and thumbnails through the same renderer (lane bind-export)
pub mod export;
// PORT-BIND.md: the sculpt and made card pictures in the page (lane page-app)
pub mod thumb;
// PORT-BIND.md: the page's stills, live captures and data passes through the same renderer (lane page-capture)
pub mod capture;
// Pose mode's handles and drags over cc-pose (lane page-pose)
pub mod pose;
// The shape maker's meshes for the page's picture rig and measures (lane del-shapes)
pub mod shape;
// The agent's tool pictures: the plan from above and a given camera (lane plan-picture)
pub mod tool_picture;

// The ghosts' skin and the page's launch look (lane page-overlays)
pub mod overlays;
pub mod physics_view;
// The rig skeletons, forward kinematics and baked take patches the page's plain modules read (lane old-engine)
pub mod rig;
// lane tr-m3edit: the take reads (take-edit.js, take-baked.js through cc-pose) the page's rig-kernel.js asks.
pub mod take;
// Imported models and picture cards: their materials and pictures, the page's doors for their bytes (lane sh-assets)
pub mod sh_assets;
// Sculpt mode's turntable picture (lane sm-picture)
pub mod sm_picture;
// the module's request routing and the page's frame list, natively too (the app's native stage runs a twin session)
pub mod route;
// Keep the document byte interface alongside the viewport bindings in the browser build.
#[cfg(target_arch = "wasm32")]
pub use cc_wasm::{cc_alloc, cc_free, cc_handle};
#[cfg(target_arch = "wasm32")]
pub mod web;
#[cfg(target_arch = "wasm32")]
mod preview;

pub use paint::SIGN;

// verify_result's lighting check: the drawn scene its light facts read (lane r-light)
pub mod r_light;
// The lighting check's facts over the still and its pixels (src/stage-light-facts.js, studio-lighting-check.js; lane facts)
pub mod light_facts;
// verify_result's closeup drawn by the kernel: its stand-in, its drawn box (lane r-close, PORT-r-close.md)
pub mod r_close;
// verify_result's contact sheets and views on the kernel (lane r-visual)
pub mod r_visual;
// Sculpt mode's part pick and part gizmo (lane sm-parts)
pub mod sm_parts;
// The keys' and takes' reads of the page's panels and plain modules: fix rows, placement, Breakdown, finger presets,
// take sources (lane tr-ik)
pub mod motion;
// The cast's reads, the placement redirect and the take timing edits (lane tr-cast)
pub mod cast;
// The lowvis viewer page's panels and the pose library's tile pictures (lane tr-cast)
pub mod lowvis_viewer;
pub mod pose_thumb;
// The stage's answers the JS stage modules gave the page: coplanar faces, effect state, pass names, device recovery,
// the depth plate and the environment pictures (lane tr-stage)
pub mod stage;
// The page's small readers beside the panels: part list, draft ghost, tour marks, trace plot, MP4 mux (lane tr-assets)
pub mod tr_assets;
// The three.js math App.jsx did itself: the drop ray, a prop's bounds, the shot camera's look angles (lane pose-app)
pub mod app_math;
// A carried prop's drop conversion for the objects domain (lane looks-assets)
pub mod attach;
// lane fbx: model files read for the importers (model.bounds, model.nodes)
pub mod model_file;
// camera-direction.js's cast readers over the session's takes, and Send fixes' before | after pose and picture (lane cast-fix)
pub mod cast_direction;
pub mod fix_read;
// the annotated picture of the view Send attaches with marks (context-chips.js registerAnnotatedCapture)
pub mod annotate;
// the raw track's codec and the raw take install (motion.v4.install), and the v4 render sheet (lane v4-track)
pub mod raw_track;
pub mod v4_sheet;
// Annotate on the stage: what a pen drawing points at, read as a mark, and the marks drawn (lane dead)
pub mod annotate_pen;
// A lowvis clip in the Studio: its install, scene, contacts, parts, lines and figure reads (lane lowvis-page)
pub mod lowvis_studio;
// lane page-math: the panels' route, speed-curve, rail and pin math (src/kernel/page-math.js)
pub mod page_math;
// lane camera-rest: the rail schedule, rail head, screen box and made-card poses (src/kernel/page-camera.js)
pub mod page_camera;
// The sculpt recipe, reports and silhouette compare for the page, the MCP server and the sidecar (lane sculpt)
pub mod sculpt;
// verify_result's contact and closeup sheets, and picture cutouts with their editor (lane rest)
pub mod contact_sheet;
pub mod matte;
// lane shots: the shot words, the route sketch and the Top View picture (src/shot.js, src/kernel/page-math.js, src/kernel/plan-picture.js)
pub mod route_sketch;
pub mod shots;
