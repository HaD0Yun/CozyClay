// The Y Bot rig file the Blender side of the bench imports. The repository does not hold it (the Studio makes its rig
// character in the page, src/rig-model.js), so the bench takes the path of a copy: --fbx <file> where a tool has that
// option, else COZYCLAY_BENCH_RIG_FBX.
import { existsSync } from "node:fs";

export function benchRigFile(given = process.env.COZYCLAY_BENCH_RIG_FBX) {
	if (!given || !existsSync(given)) throw new Error(`The bench needs the Y Bot rig file (.fbx), which is not in the repository: pass its path with --fbx or COZYCLAY_BENCH_RIG_FBX${given ? ` (no file at ${given})` : ""}.`);
	return given;
}
