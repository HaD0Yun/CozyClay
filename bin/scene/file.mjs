// The agent works on one explicitly chosen module. The host never evaluates it.
import { createHash, randomUUID } from "node:crypto";
import { closeSync, lstatSync, mkdirSync, openSync, readFileSync, realpathSync, renameSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, extname, resolve } from "node:path";
import { spawnSync } from "node:child_process";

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

function validate(source) {
	if (typeof source !== "string" || !source.trim()) throw new Error("Expected non-empty JavaScript source.");
	checkSize(Buffer.byteLength(source));
	const checked = spawnSync(process.execPath, ["--input-type=module", "--check"], {
		input: source, encoding: "utf8", timeout: 5000, windowsHide: true,
	});
	if (checked.error) throw checked.error;
	if (checked.status !== 0) throw new Error(checked.stderr.trim().slice(0, 1200) || "Invalid JavaScript");
}

function updatedSource(before, args) {
	if (Object.hasOwn(args, "source")) return args.source;
	const { find, replace } = args;
	if (typeof find !== "string" || !find || typeof replace !== "string") throw new Error("Supply a non-empty find string and a replace string.");
	const at = before.indexOf(find);
	if (at < 0 || before.indexOf(find, at + 1) !== -1) throw new Error("Expected one exact match. Read the source and include more context.");
	return before.slice(0, at) + replace + before.slice(at + find.length);
}

export function commitScene(file, args) {
	const before = readScene(file);
	const stale = () => new Error("Stale scene revision. Read the source again before applying this change.");
	if (args.revision !== before.revision) throw stale();
	const source = updatedSource(before.source, args);
	validate(source);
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

const starter = `// One editable Three.js module. Keep id and root.name stable across edits.
export default function build({ THREE: T }) {
	const scene = new T.Scene();
	scene.background = new T.Color(0x242629);
	const camera = new T.PerspectiveCamera(38, 16 / 9, 0.1, 300);
	const shape = new T.Mesh(new T.BoxGeometry(), new T.MeshStandardMaterial({ color: 0xced2d8 }));
	shape.name = "Cube";
	shape.position.y = 0.5;
	const sun = new T.DirectionalLight(0xffffff, 2);
	sun.position.set(4, 6, 3);
	scene.add(shape, sun, new T.HemisphereLight(0xffffff, 0x555555, 1));
	return {
		id: "main", title: "Scene", scene, camera, frames: 240, fps: 24,
		editor: { position: [3, 2, 5], target: [0, 0.5, 0] },
		cuts: [{ name: "Orbit", start: 0, keys: [0, 60, 120, 180, 239] }],
		frame(f) {
			const a = f / 239;
			camera.position.set(4 * Math.sin(a), 1.5, 4 * Math.cos(a));
			camera.lookAt(0, 0.5, 0);
		},
	};
}
`;
