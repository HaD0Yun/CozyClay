// The v4 "literal compile": a RawTrack (world frame, store.js) is used as written. There is no motion3 solve here:
// no spec compile runs, so no flow, auto, fixes, retime, repair or thinning can touch it. Both halves are the kernel's:
//   placedTake       the take v3 the editor plays for a character at its placement (bakeTake's frame): the viewport
//                    module's (motion-kernel.js), re-exported here
//   rawCompile       what verify_result and frame_shot read of an installed raw take in place of a spec compile: the
//                    kernel module's (motion-held.js; cc-motion v3 bound raw_out.rs, which also holds rawOut)
// The reload hook (a saved source whose spec carries `raw` back into the installed take) is the kernel's too:
// motion-kernel.js compileRawTakeSource.
// Browser-safe: the editor loads it through install-action.js and take-source.js.

// placedTake (the take v3 for a character at its placement) is the kernel's: src/kernel/motion-kernel.js.
export { placedTake } from "../../kernel/motion-kernel.js";

// rawCompile(take, records) -> { out, timeline: [], qa: { groups: [] }, expanded } | null: src/kernel/motion-held.js.
export { rawCompile } from "../../kernel/motion-held.js";
