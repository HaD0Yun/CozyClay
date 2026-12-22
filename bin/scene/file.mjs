// The agent works on one explicitly chosen module. The host never evaluates it.
import { createHash, randomUUID } from "node:crypto";
import { closeSync, lstatSync, mkdirSync, openSync, readFileSync, realpathSync, renameSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, extname, resolve } from "node:path";
import { replaceSource } from "./changes.mjs";
import { checkSyntax } from "./syntax.mjs";
import { removeEdits } from "./edits.mjs";

const MAX_BYTES = 4 * 1024 * 1024;
const digest = data => createHash("sha256").update(data).digest("hex");
function checkSize(size) {
	if (size > MAX_BYTES) throw new Error("Scene source exceeds 4 MiB. Keep large assets outside the module.");
}
function checkPath(file) {
	if (![".js", ".mjs"].includes(extname(file))) throw new Error("Choose a trusted local .js or .mjs scene file.");
}

export function initScene(file) {
	checkPath(file);
	mkdirSync(dirname(file), { recursive: true });
	writeFileSync(file, starter, { flag: "wx" });
	return readScene(file);
}

// Back to the starter, hand edits included. The rename leaves a connected preview no moment without a file.
export function resetScene(file) {
	checkPath(file);
	mkdirSync(dirname(file), { recursive: true });
	const temp = file + "." + randomUUID() + ".tmp";
	try {
		writeFileSync(temp, starter, { flag: "wx" });
		renameSync(temp, file);
	} finally { rmSync(temp, { force: true }); }
	removeEdits(file);
}

export function readScene(file) {
	checkPath(file);
	const stat = lstatSync(file);
	if (!stat.isFile()) throw new Error("The selected scene must be a regular file, not a link.");
	checkSize(stat.size);
	const bytes = readFileSync(file);
	checkSize(bytes.length);
	return { scope: digest(realpathSync(resolve(file))), revision: digest(bytes),
		source: new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes) };
}

export async function commitScene(file, args, validate = checkSyntax, prepare) {
	const before = readScene(file);
	const stale = () => new Error("Stale scene revision. Read the source again before applying this change.");
	if (args.revision !== before.revision) throw stale();
	if (args.retry !== undefined && !prepare) throw new Error("Retry requires the original MCP session.");
	const source = args.source ?? (prepare ? prepare(before, args).source : replaceSource(before.source, args.edits ?? [args]));
	if (typeof source !== "string" || !source.trim()) throw new Error("Expected non-empty JavaScript source.");
	checkSize(Buffer.byteLength(source));
	await validate(source);
	if (source === before.source) return { revision: before.revision, changed: false };

	const lock = file + ".cozyclay-lock", temp = file + "." + randomUUID() + ".tmp";
	// Serialize short commits from other agents. Check again after staging so a
	// human save during validation wins. Rename in the same directory.
	const fd = openSync(lock, "wx", 0o600);
	try {
		writeFileSync(temp, source, { flag: "wx", mode: lstatSync(file).mode & 0o777 });
		if (readScene(file).revision !== before.revision) throw stale();
		renameSync(temp, file);
	} finally {
		closeSync(fd);
		unlinkSync(lock);
		rmSync(temp, { force: true });
	}
	return { revision: digest(source), changed: true, previous: before.source };
}

const starter = `// One editable Three.js module. Use a stable root.userData.cozyId for renamable objects.
export default function build({ THREE: T }) {
	const scene = new T.Scene();
	scene.background = new T.Color(0x232428);
	const camera = new T.PerspectiveCamera(38, 16 / 9, 0.1, 300);
	camera.position.set(-2.8, 1.8, 3.8);
	camera.lookAt(0, 0.5, 0);
	const shape = new T.Mesh(new T.BoxGeometry(), new T.MeshStandardMaterial({ color: 0xced2d8 }));
	shape.name = "Cube";
	shape.userData.cozyId = "cube";
	shape.position.y = 0.5;
	const sun = new T.DirectionalLight(0xffffff, 2);
	sun.position.set(4, 6, 3);
	scene.add(shape, sun, new T.HemisphereLight(0xffffff, 0x555555, 1));
	return {
		id: "main", title: "Scene", scene, camera, frames: 240, fps: 24, grid: true, select: "none",
		editor: { position: [3.6, 2.6, 4.8], target: [0, 0.5, 0] },
		cuts: [],
	};
}
`;
