// The kernel modules App.jsx loads when it needs them (lane page-app). App.jsx names no dynamic import itself (the live
// handlers' sources hold no execution primitive, test/verify-mcp-invariants.mjs G009); every path here is a fixed
// module of this tree.

/** A human project's start of the scene kernel in the page (src/kernel/human-kernel.js). */
export const loadHumanKernel = () => import("../human-kernel.js");

/** The viewport's kernel session (src/kernel/view-shadow.js). */
export const loadKernelView = () => import("../view-shadow.js");

/** The kernel's export, stills and card pictures in the page (./export.js). */
export const loadKernelExport = () => import("./export.js");

/** The three.js picture rig (src/viewport-three-mount.js): what the captures the kernel does not draw yet draw from. */
export const loadThreeMount = () => import("../../viewport-three-mount.js");
