// The looks of the 17-joint figure. Each is ({ tint }) => { object3D, setPose(pos, quat, frame) } where pos/quat
// are a clip character's flat arrays (src/lowvis/clip.js) and frame is the frame index to show. colour (optional, with
// tint): the character's own colour; the block look then has that colour.
import { block } from "./block.js";
import { box } from "./box.js";
import { cube } from "./cube.js";
import { capsuleLook as capsule } from "./capsule.js";
import { man, woman } from "./mannequin.js";
import { stick } from "./stick.js";

export const LOOKS = { box, capsule, stick, man, woman, block, cube };
