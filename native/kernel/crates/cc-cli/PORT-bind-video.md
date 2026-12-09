# Lane bind-video: the document to colour frames to ffmpeg

The kernel arm's pictures and video drawn from the document by cc-gpu (PORT-BIND.md, the VIDEO chain).

```
project document (cc_doc::Document root)
  -> cc-viewport picture.rs picture_draw(doc, Picture { frame, view, width, height, toon })
       export camera of the frame (cc-view shot_camera: the frame's shot sampled in its own mode, applied to ShotRig's
       seed; timeline: a frame no shot owns through the opened page's shot camera, `opened_page_camera`; the cast placed as the session reads it)
       -> cc-view scene::draw_at (nothing selected, no grid, the light theme)
       -> list.rs gpu_list (looks, sculpt meshes, stage set, rig shadows) + the light objects' shadows
       -> the capture rig: layers of the shot camera less the gizmo layer, the capture fog, ACES Filmic (the Canvas)
       -> Look::passes from finish_look::passes_for(stage, form, toon) + the look's surface layer
       -> the rig's fill and rim aimed as the look sets them (applySurfaceLook aimFillLight: on themselves under
          bands, at the origin otherwise)
  -> cc-cli pictures.rs GpuPictures (one device per thread, opened at the first picture)
       render / frames: Renderer::render per frame; video: Renderer::render_range into capture::RawSink -> ffmpeg
```

Measures and their tools: `tools/oracle/bind/video-frames.mjs` (stills of the picture corpus named as the JS run),
`video-range.mjs` (a range as video against the JS captures), `video-host.mjs` (the recorded kernel-arm documents
drawn again against the Studio's videos), `crates/cc-viewport/examples/picture-camera.rs` (the export camera against
the JS draws), `picture-list.rs` (the list against the JS draw read by cc-gpu) and `crates/cc-cli/examples/
picture-swap.rs` (one frame drawn again with one part of the list taken from the JS draw: which part makes it
differ). Results and the change list: the lane's handoff.
