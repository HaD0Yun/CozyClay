// What a host app (CozyClay Desktop) uses of the scene files and tools. A host imports this module and nothing else of
// bin/scene, so the files behind it can change. A scene here is { file, port, secret? }: its module, and the port and
// host secret of the Studio that shows it.
import { existsSync, readFileSync } from "node:fs";
import { createEditSession } from "./changes.mjs";
import { initScene, resetScene } from "./file.mjs";
import { createParser } from "./syntax.mjs";
import { captureScene, runTool, tools } from "./tools.mjs";

function readGuide() {
	const file = new URL("../../plugins/cozyclay/skills/cozyclay-previs/SKILL.md", import.meta.url);
	try { return readFileSync(file, "utf8").replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/, "").trim(); }
	catch (error) {
		if (error.code === "ENOENT") return "";
		throw error;
	}
}

export function openSceneHost() {
	const parser = createParser();
	return {
		tools, guide: readGuide(), resetScene,
		dispose: parser.dispose,
		/** Makes the starter scene where there is none yet. Answers whether it did. */
		ensureScene(file) {
			if (existsSync(file)) return false;
			initScene(file);
			return true;
		},
		/** One chat's tools. A failed edit's retry code belongs to the chat that made it. */
		openTools() {
			const prepare = createEditSession();
			const session = { receipts: new Map() };
			return ({ file, port, secret }, name, args) =>
				runTool({ file, port, hostSecret: secret, validate: parser.validate, prepare, session }, name, args);
		},
		/** The scene through its own camera at the playhead, as JPEG bytes. */
		capture: ({ file, port, secret }) => captureScene({ file, port, hostSecret: secret }),
	};
}
