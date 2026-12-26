// Keep the original local demo command. External clients use cclay scene.
import { fileURLToPath } from "node:url";
import { runScene } from "../bin/scene/run.mjs";

await runScene(["serve", "--file", fileURLToPath(new URL("../scene/content.js", import.meta.url)), "--port", process.argv[2] ?? "5196"]);
