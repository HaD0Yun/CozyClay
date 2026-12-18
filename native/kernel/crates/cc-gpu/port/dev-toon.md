# dev-toon: the toon picture as the Studio draws it (finish, prepass, marks, occlusion, composite in the real chain)

Continues bind-finish, dev-finish and dev-shadow. The JS original: `src/stage-finish.js` (finish quad, normal prepass,
mark pass), `src/stage-occlusion.js`, `src/stage-finish-view.jsx`. Measure: PORT-BIND.md's picture measure on the 690
stills of the picture corpus against the JS box run (box, Vulkan), and the real-chain split of
`tests/bind-finish.rs real_chain_inputs_against_the_records` on the 45 traced toon captures.

## The finish's own programs are at parity

| check (box, Vulkan, the join tree `22cbeb65`) | result |
|---|---|
| the quad on the JS beauty, JS prepass and JS marks (all inputs recorded) | 45 / 45 pass |
| the quad on the JS beauty with this port's prepass and marks | 39 / 45 pass |
| this port's normal prepass drawn from the JS's own recorded list, against the JS prepass | at most 110 pixels off by more than 8 per capture (most under 40) |
| the real chain's normals against the JS prepass | 6 captures off by 20,000 to 400,000 pixels: their lists differ (figure looks other than cube, object geometry), not the program |
| the mark pass off over all 690 stills (`CC_GPU_PASSES_OFF=marks`) | toon pass 321 -> 279, 473 frames farther, 77 closer |

The 77 frames that come closer without the marks are of two kinds, neither the mark pass's:
- 37 documents, one frame each: the frame the JS run traced. The JS run's trace hook leaves the mark target empty, so
  these reference frames have no own-line ink at all (the untraced frames of the same documents have it). A reference
  fault: such a frame cannot pass while the port draws the ink the Studio draws.
- 12 documents, all frames: documents whose figures the JS drew in another look (capsule, slab, slab-core, man,
  woman, stick, box). The kernel draws the cube look there, whose hands carry own lines; the JS look has none.

So nothing in the finish, prepass, marks, occlusion or composite programs was changed in this round.

## What keeps toon frames from passing (all in the list the device draws)

Found with a material-by-material tool (`mat-diff`, kept with the lane notes) (the picture's materials item by item against the JS's recorded draw) and
`picture-swap` (the night deck `6fc4f2df` passes, mean 0.38, once its standard materials are the JS's):

| cause | JS | port | files |
|---|---|---|---|
| a sculpt's record colour | shared-sculpt.js `tintSculpt`: multiplies every part colour (not the blockout grey, not under auto colour) | not applied | cc-view `scene/props.rs`, cc-viewport `list.rs` |
| a primitive's surface preset | primitive-look.js `usePrimitiveLook`: `lookMaterial({ material, finish, color, side, size })` when the record names a material or a finish | plain clay (roughness 0.82, no pattern, no glass) | same |
| a record's own opacity | pose-fade.js `applyPoseFade(group, fade, object.opacity ?? 1)`: every mesh material transparent, opacity times the record's, no depth write | opaque | same |
| a sculpt part's pattern | shared-sculpt.js `sculptInstance` draws `material.clone()` of each part; three's `Material.copy` does not carry `onBeforeCompile`, so addPattern's hook (and `reflectWhenBare`'s `onBeforeRender`) is lost: sculpt parts draw no pattern (a JS bug, ported as it is) | the pattern drawn | cc-viewport `list.rs` |
| figure looks other than cube | the look the Studio was launched with | cube (the stills tool names no look) | cc-view looks, the measure tool |

The first four are ported as a patch for the join (the pattern loss keeps the pattern program with every pattern
amount at 0, so the preset's sheenRoughness, which the clone keeps, still reaches the device) (`join.patch` of the lane notes): their files are outside
this lane's write scope. Each is the JS's general rule, nothing for one object, motion or scene (rules 1, 2).

## Measured with the patch (box, Vulkan, 690 stills against the JS box run)

| tree | pass | toon / off / plain | mean of means | vs base |
|---|---|---|---|---|
| join `22cbeb65` (this branch's code) | 332 | 282 / 17 / 33 | 2.492 | - |
| + tintSculpt | 374 | 321 / 20 / 33 | 1.773 | 80 closer, 0 farther |
| + usePrimitiveLook, applyPoseFade | 434 | 374 / 27 / 33 | 1.340 | 272 closer, 1 farther |
| + the clone's lost pattern | 558 | 478 / 47 / 33 | 1.131 | 530 closer, 2 farther (max +0.25), 0 passes lost |

## Review

Re-measured on the box (Vulkan) from this branch's sources with the join patch applied, one whole run of the 690
stills against the JS box run: 558 pass (toon 478, off 47, plain 33), mean of means 1.131, the same frame by frame as
the implementer's run; against the base 0 passes lost, 3 frames farther by more than 0.001 in mean (0.04, 0.001,
0.25; the first still passes). cc-view and cc-viewport unit tests pass with the patch.

One change to the patch: tintSculpt's test for the blockout grey compared the record's colour without case, the JS
compares the string exactly (`color !== GREY_BOX`); the patch now does too. No corpus document writes the grey in
upper case, so the measure is unchanged.

The four ports are bound only when the join applies the patch and rebuilds the page's module (the page draws through
the same list). Nothing in the finish, prepass, marks, occlusion or composite programs changed.
