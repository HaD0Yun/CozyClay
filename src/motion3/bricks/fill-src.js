// How a MotionBricks fill key is marked: src "fill#<key>.<gap>" (two short content hashes the scene kernel's fill writes and
// reads: native/kernel cc-motion v3/bricks fill_src.rs). A bare "fill" (older specs) counts as a fill key too. The motion3
// compiler reads only which keys are the fill's.
export const isFillKey = k => typeof k?.src === "string" && /^fill(#|$)/.test(k.src);
