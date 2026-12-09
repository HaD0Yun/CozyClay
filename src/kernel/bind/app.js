// What App.jsx loads by the page switch COZYCLAY_KERNEL_VIEW (lane page-app): each module is fetched only when the
// switch asks for it, so the page with the switch on fetches none of the three.js stage's components and the page with
// it off none of the kernel's viewport. App.jsx names no dynamic import itself (the live handlers' sources hold no
// execution primitive, test/verify-mcp-invariants.mjs G009); every path here is a fixed module of this tree.

/** The three.js stage's own components (src/viewport-three-mount.js): the switch off. */
export const loadThreeMount = () => import("../../viewport-three-mount.js");

/** A human project's start of the scene kernel in the page (src/kernel/human-kernel.js): the switch on. */
export const loadHumanKernel = () => import("../human-kernel.js");

/** The viewport's kernel session (src/kernel/view-shadow.js): the switch on. */
export const loadKernelView = () => import("../view-shadow.js");

/** The kernel's export, stills and card pictures in the page (./export.js): the switch on. */
export const loadKernelExport = () => import("./export.js");
