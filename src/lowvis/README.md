# lowvis prototype: contract

A 17-joint figure over the X Bot's bones is the previs body. The lowvis engine answers one question: **how does
the figure move?** People judge it by eye. Since 3.3.0 it is the Studio agent's default motion engine (the motion door,
below); rig characters are drawn in the cube look unless the launch names another (`COZYCLAY_FIGURE`).

## Fixed files (do not edit; report a needed change instead)

| File | What it fixes |
|---|---|
| `src/lowvis/rig17.json` | The 17 joints, parents, rest positions (cm), tips; the kernel reads it (crate cc-motion `rig.rs`) |
| `lowvis.clip.v1` | The only thing an engine hands to the viewer, written by the kernel's motion tool (crate cc-told `pi/offender.rs` `serialize_clip`, checked by `validate_clip`). A character may carry `scale` and `tint` (see "Body size and colour") |

Conventions: metres, Y up, floor y = 0, rest figure faces +Z with +X on its left, 24 fps. A joint's quaternion in a
clip is its world rotation **from rest** (identity at rest).

## Who owns what

| Part | Owns | Output |
|---|---|---|
| Engine m3 | nothing: its engine, build tool, author, scene and specs are deleted | the clips already in `public/lowvis/clips/m3-xbot/`, `public/lowvis/clips/m3-17/` |
| Engine simple | nothing in JS: the engine is the kernel's (crate cc-motion `m/`, its manual `cc-told/src/pi/engine-manual.txt`), the writer's tool and the prompt too (crate cc-told `pi/`) | the clips already in `public/lowvis/clips/simple/`, every motion the writer makes |
| Viewer | `lowvis/index.html`, `src/lowvis/viewer/`, the looks in the kernel (crate cc-gpu `looks.rs`, `look_*.rs`), `tools/lowvis/record.mjs` | the page `/lowvis/`, videos in `lowvis-out/` |

## Look interface (crate cc-gpu `looks.rs`)

```rust
looks::build(name, tint, colour)  // LOOKS: box, capsule, stick, man, woman, block, cube, slab, slab-core
look.set_pose(pos, quat, frame, grip)  // pos/quat: a clip character's flat arrays
// grip (optional) = [Left, Right]: true where that hand holds a prop at this frame, read from the clip by
// the viewer's `hand_grips` (crate cc-viewport, lowvis_viewer.rs). A look may close such a hand (the block look shows a fist); a look may ignore it.
```
The looks' solids the inside measure reads are the kernel's data file `native/kernel/crates/cc-body/data/drawn-solids.txt`.

## Viewer page (`/lowvis/`)

- `?panels=<engine>/<demo>:<look>,<engine>/<demo>:<look>,...` One panel per entry, a grid, the same camera in every
  panel, a label per panel (engine and look). `&view=three|front|side|top` (default `three`), `&cols=<n>`.
- `window.lowvis = { ready, fps, frameCount, seek(f), play(), pause() }`. `ready` is a promise. `seek(f)` draws
  frame f in every panel and resolves when it is on screen. A shorter clip holds its last frame.
- Props are clay boxes; the floor has a 1 m grid.

## Studio layer (`src/lowvis/studio/`, `bin/agent/motion-*.mjs`)

A lowvis clip becomes ordinary Studio scene content (`install.js`): each prop a Studio object (a prop that moves
rides a track of a take), each character an X Bot cast member whose take is the clip's motion (`take.js`: exact,
because the 17 joints are X Bot bones). `skin.jsx` draws the launch look (`studio/figure.js`: the cube figure unless
`COZYCLAY_FIGURE` names another; `block` for the block figure) over every X Bot character from its bones; a new
character is an X Bot, so that look is the one look of rig characters. The files of `src/lowvis/studio/` keep their
names and exports; every answer of install, scene, contacts, parts, lines, the clip check and frame, and the looks'
bodies is the kernel's (crate cc-viewport `lowvis_studio.rs` over crate cc-told `studio/*.rs`;
`src/kernel/lowvis-studio.js`): the install names each editor action and the host runs it.

The scene the motion writer reads (`scene.js` `studioScene(describe, { turn, tops })`): the Studio's objects as boxes,
each the object's own box turned about Y as the object stands (`turn`), with the parts it draws where its shape is not
its box (`tops`: `tops.js` objectParts over the editor's describe answer, `parts.js`; the motion tool asks for them
again before every compile, sets them on the writer's scene as the only parts a prop has, and tells the ones the Studio
draws later, cc-told `pi/shapes.rs`; the compiled scene kept with a take carries them); the X Bot characters, and the Y Bot characters, which the install
changes to the rig figure before it animates them (the report ends "Changed to the rig figure (model x-bot-tpose): <ids>."), each with
the scale and tint the Studio holds for it (`body`). Capsule figures and imported rigs cannot be animated and stand as
they are; the request says so. An existing character loses its root path before its new take goes in.

Body size and colour. A character of the motion writer's scene may have `scale` (0.2 to 3, the limits of the Studio's
`character.scale`) and `tint` ("#rrggbb"). They are the cast member's own `scale` and `tint` fields: the scene the
motion writer reads lists them, a value its scene leaves out is the one the Studio holds (a new character: scale 1, no
tint), and the install sets what differs (`character.add`, `character.update`). The engine never chooses either.
- The motion is of a body of that size: the engine (cc-motion `m/size.rs`) builds the body layer and solves each frame for the
  rig's own figure in a world divided by the scale and multiplies the result by it, and the lengths the engine keeps
  for a body (the pad between a wrist and what it holds, the default heights) are multiplied by the
  scale of the body they belong to. Lengths in a spec stay world metres. The clip character carries `scale` and `tint`;
  the clip check, the checks (cc-motion `m/checks.rs`, cc-told `pi/measure.rs`) and the sheets (cc-told `pi/render.rs`) read them.
- The Studio take of a sized body (`studio/take.js`, `kernel/raw-track.js` `scale`) holds the unit skeleton's
  motion; `motion.v4.install` installs it on a character at that scale and refuses another, the rig plays it at the
  character's scale, and the readers of a take (the kernel's cc-motion v3 `physics_frames.rs`, `studio-export-framing.js`) multiply by it.
  `skin.jsx` draws the launch look at the character's scale and, when it has a tint, in that colour.
- The motion tool's result names each animated character's scale and tint (`bodies`) when one is not the default, and
  the scale and tint the install set (`bodiesSet`, also the first word of a progress line of the tool, only when it set
  one). An edit that changes the scale of an animated
  character answers with `motionFit.bodies` (`bin/agent/motion-fit.mjs`): the take then plays that many times as large.
- Not following the size: the timing of a move (frames are as written; `travel` says the speed and steps that came
  out), the old engine's readers of other people's takes (cc-motion v3 `people.rs`) and its QA numbers.

The motion door. The Studio's default agent has one tool for body motion, `motion { request, images? }`
(`bin/agent/motion-door.mjs`). In an ordinary turn, `request: true` forwards the current message without
a second description. A string supplies a note for context or changes. Omit the field to refit existing
takes without a writer. A delegated task still supplies its own text brief.
The door hands the user's words to `runMotion` (`bin/agent/motion-run.mjs`): the editor's
describe answer becomes the props and characters of the scene, the motion writer (`src/lowvis/pi/harness.mjs`: the model
session, its prompt and tool the kernel's; variant `studio`) writes and checks the motion, and the clip is installed. The writer's model
(`bin/agent/motion-writer.mjs`): claude-opus-5-5 at effort medium through `CLIPROXY_BASE_URL` / `CLIPROXY_API_KEY` when
they are set and that proxy lists it; else through a sign-in of the model picker that offers it, on the provider
registry the agent's own turns use; else the model the turn runs on. With none of them the session has no motion tool,
and the agent tells the user to sign in. A sign-in that lists the motion model and then refuses it for the account
(not found, not permitted, not on the plan; never a rate limit, a refused credential or a server error) is asked once
per conversation: the model the turn runs on writes that motion and the later ones. The answer's `writer` names the
model that wrote, and the sign-in that refused which model when one did. The tool answers the motion writer's report, which ends with a Missing line; the agent repeats it. Pictures
the user attached go along when the agent sets `images: true`. The scene and spec of the conversation's last motion
go with the next request. The agent's prompt under this engine has no guidance for the old motion engine
(`bin/agent/studio-prompt-lowvis.mjs`), and the old motion and hand-fix actions are out of its view
(`bin/agent/agent-view.mjs`, `HIDDEN_ACTIONS` in `bin/agent/motion-engine.mjs`); the editor and MCP keep them.
Under this engine the agent works with the human form only. Its prompt says people are rig figures (model
x-bot-tpose) moved by the motion tool, with no cast-style gate and nothing on capsule figures; the actions it reads have
no capsule model, posture or cast style, its context has no `scene.castStyle`, and `run_action` / `patch_elements`
refuse its adding a capsule figure (model proxy-figure) or changing a character into one. A capsule figure the user
adds in the editor stays and the motion tool lists it with the characters it cannot animate.
In task mode a motion is an ordinary task whose agent calls the same tool. In a task the tool adds no character or
prop: a motion that needs one the scene does not have is not installed and the task is told to build it first. The
task's summary carries the Missing line of its last motion call (`missing`), and the coordinator repeats it
(`bin/agent/main-prompt.mjs` rule 8).

### Box form

A project has a `form` (`src/scene-form.js`): `"human"` (the default) or `"box"`, picked when it is made and only the
default look of new cast. A character may carry `look: "slab"`: it is drawn as one box over its body (cc-gpu `look_slab.rs`),
while the motion tool solves its whole body as for any rig character. Absent or null is the launch look.

- Raise (slab to the launch look) is the user's, in the Studio (the Form control in the character's Inspector). From
  any other origin a `character.update` or `character.set` that would leave a box person not drawn as a box (look null,
  or a model that takes no look such as `y-bot-tpose`), and a `character.add` in a box project whose row is not a box
  person (look null, an imported rig) are refused with `BOX_RAISE_REFUSAL` (`src/commands/cast.js`). Lower (to
  `"slab"`) is open to the agent. A `character.add` without a look takes the project form's look.
- The agent's context shows `scene.form` and each character's `look` when it is `"slab"` (`src/studio-agent-protocol.js`);
  `castStyle` stays hidden.
- Its prompt has one paragraph on it (`BOX_FORM_PARAGRAPH`, `bin/agent/studio-prompt-lowvis.mjs`): a box person is
  one box whose hands, face and limbs move but cannot be seen, so a reply says when a request rests on them; a box
  project's set is rough box compositions (object.sculpt with box parts) unless the user asks for detail, stand-ins
  stay plain; the agent cannot raise a box person.

Switches (`bin/agent/motion-engine.mjs`, read from the environment of the agent sidecar):

- `COZYCLAY_FIGURE=<look>`: the look rig characters are drawn in and the body the engine builds for, in the page and in
  the agent sidecar alike (`studio/figure.js`). Unset: the cube figure; `block`: the block figure.
- `COZYCLAY_MOTION_MODEL=<id>`, `COZYCLAY_MOTION_EFFORT=<level>`: the motion writer's model and effort (default
  claude-opus-5-5 at medium).
- `COZYCLAY_MOTION_DIRECT=on`: the model picker also lists "Opus 5.5 (lowvis motion)", which sends the whole request
  straight to the motion writer with no Studio agent around it (`bin/agent/lowvis-turn.mjs`).
- `COZYCLAY_MOTION_OFF=pace,turn,tops,body,balance,inside,kinds`: engine steps of the lowvis engine switched off by name
  (the kernel's `told.off`, cc-told `pi/prompt.rs` `OFF`): the travel line of the tool result, turned props, a prop's drawn parts and a body's (the
  parts of the launch look, cc-motion `m/body_parts.rs`, the word `{on: characterId, part}` and the rows against them,
  cc-told `pi/bodies.rs`), a body's scale
  and tint (off: a character at another scale than 1 is not animated, as before), the row of a body at rest whose
  centre of mass lies outside its supports, the rows of a body or a moving prop inside another prop, the Studio objects
  with no box of their own listed as small boxes with a kind.

Requests go through the Studio's Agent box; there is no separate request panel.

## Lines

A scene prop `{ id, line: { length, thick }, at, turn? }` is a line (cc-motion `m/line.rs`): a chain of up to 64
segments of about 0.1 m solved after each frame's bodies and props (gravity, fixed segment length, the floor and the
solid props' boxes or drawn parts, a little friction where it lies), fastened by its own keys `tie`, `over`, `untie` and
by the hands of a `hold` of it. Before frame 0 it is laid from what frame 0 fastens (straight between two fastened
points, the slack let out as it settles), so those fastenings drag it through no prop. The clip stores it as `lines`
(every point of every frame). The tool tells each span between fastened points as taut or slack
(cc-motion `m/line_told.rs`); the sheets and the viewer draw it as boxes along it. The Studio gets one thin box
object per segment, named `<id>~<k>`, each on a track of the take of the character that holds it most
(`studio/line-objects.js`, `install.js`: a listed line's boxes are moved again when they are as many and of that
length and thickness, else made anew); `studio/scene.js` tells them back as one line, outside the 40 props it lists
(the line of a playing take's scene, or, for a whole set no take plays, the length and thickness read off the boxes).
The Studio agent's answer counts them as `lines`. One-way: a line moves nothing it is fastened to; it does not touch
bodies; no knots, coils, wraps, cloth or stiff rods. A box keeps its length, so a span drawn longer than the line's
thickness over its segment length (0.04 m on 0.1 m: 40 %) shows gaps between its boxes in the Studio.

## Balance assist

`LOWVIS_BALANCE_ASSIST=1` in the environment of the process that builds the clip (the agent sidecar, a tool, a test)
switches it on for the engine (cc-motion `m/balance.rs`; the writer's prompt says so, as the process that runs the session reads it); unset or anything else, the engine builds what it built
before, byte for byte. With it on, a body that stands on its feet with its centre of mass, dropped to the floor, outside
the soles it stands on moves its pelvis sideways and forward or back over them while the clip is built: the balance
row (cc-told `pi/balance.rs`) then tells nothing for it.
- The centre of mass: the shares of an adult human body's segments (the table `pi/balance.rs` reads too). Supports:
  the soles of the feet on the floor in the pose as the spec has it (a foot the body layer holds planted, or a keyed
  foot down on the floor whose key's target is there too; a foot a key lifts, or one that hangs short of a target out
  of the leg's reach, is none) and a hand on its target on the floor. The centre of mass is taken 5 mm x scale inside.
- Only the pelvis moves, on top of the hip key's x and z. Planted feet stay; a lifted foot stays on its target (one the
  shift takes out of the leg's reach goes with the pelvis); no bow, lean, look or twist key changes. A hand with a
  target keeps it: the shift is cut back where a hand would end more than 1.5 mm x scale further from its target, and a
  hand in its blend keeps its path in the world.
- The shift eases in and out (at most 2 mm x scale of change of its speed a frame), is eased away over the 10 frames
  before a frame it leaves alone, and waits while the centre of mass already moves back over the feet or the body comes
  up from a bend.
- Left alone (those frames exactly as with it off): a sit, kneel, lie or push stance, a step, turn, walk, run or push
  and every other change of the body layer, a launch and its flight, a body on a prop (standing on its drawn parts or
  riding it), a tilt, a hold, carry or place of a prop or line, a hand, elbow or foot on a target that is a prop, a
  world point or another body, a deep crouch (the hips under 0.45 m x scale; it fades out from 0.52 m), and a body that
  carries a prop riding one of its joints (all its frames).
- Cost: on the frames it works, the last of the two solves the engine does of each frame is done twice (once as the
  spec has it, once shifted). Tests: the engine's own in crate cc-motion (`m/balance.rs`, `--test traces`).

## Not done

- Fingers and wrists: the hand is one piece.
- A line as one Studio object (a tube along its points); a line that pulls what it is tied to; a hand that lets a line
  run through it under tension.
- Collisions between bodies and props, other than what an action aims at.
- Attaching a prop to a body point, doors, support by a body point, stepping onto heights, pre-roll, elbow and knee
  direction.
- A block woman, a look per character, a look picker.
- `src/motion-v4` is deleted (its label font is the kernel's, cc-told `font.rs`); `mcp/motionbricks` keeps the brick
  service's process and protocol. `src/motion3` is deleted; the Studio's motion commands compile on the kernel (cc-motion v3). No switch brings the old motion engine back.

## Recorder

`node tools/lowvis/record.mjs --url <viewer url> --out <file.mp4>`: headless Chrome, `seek` frame by frame, one
screenshot per frame, ffmpeg at the clip's fps. Dev server port for this work: 5193 (never 5180 or 5184).
