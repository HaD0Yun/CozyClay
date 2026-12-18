// Where the QA Chrome lives, resolved the same way tools/qa-browser.mjs does
// it: an explicit CHROME_PATH wins, then the macOS app bundle, then the Linux
// system binaries the CI runner images ship. The live-editor suites spawned
// their own hardcoded macOS path before, which is why none of them could run
// in CI at all.
import { existsSync, mkdtempSync } from "node:fs";
import { rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromeLaunchFlags } from "../tools/qa-chrome-flags.mjs";
import { SCENES_STORAGE_KEY, createSceneDocument, serializeSceneDocument } from "../src/scenes.js";

export function resolveChromePath() {
	const candidates = [
		process.env.CHROME_PATH,
		"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
		"/usr/bin/google-chrome",
		"/usr/bin/chromium",
	].filter(Boolean);
	const found = candidates.find(existsSync);
	if (!found) throw new Error("Google Chrome/Chromium not found; set CHROME_PATH");
	return found;
}

/** Each suite owns one temporary profile. Chrome subprocesses can finish
 * writing after the parent exits, so retry transient ENOTEMPTY/EBUSY. */
export function createChromeSession(cdpPort, { render = false } = {}) {
	const profile = mkdtempSync(join(tmpdir(), "cozyclay-live-qa-"));
	return {
		profile,
		args: [
			"--headless=new",
			"--no-first-run",
			"--no-default-browser-check",
			"--disable-notifications",
			...(process.platform === "linux" ? ["--password-store=basic"] : []),
			...chromeLaunchFlags(render),
			`--remote-debugging-port=${cdpPort}`,
			`--user-data-dir=${profile}`,
		],
		cleanup: () => rm(profile, { recursive: true, force: true, maxRetries: 6, retryDelay: 100 }),
	};
}

/** A new studio scene starts on an empty stage. The live suites drive the
 * `char-a` Y Bot the first-run stage used to hold, so seed that stage into a
 * fresh profile before the studio's first document reads its storage. Call it
 * after Page.enable and before navigating to the studio. */
export function seedCharacterStage(send) {
	const key = JSON.stringify(SCENES_STORAGE_KEY), raw = JSON.stringify(serializeSceneDocument(createSceneDocument({ seedCharacter: true })));
	return send("Page.addScriptToEvaluateOnNewDocument", { source: `try { if (!localStorage.getItem(${key})) localStorage.setItem(${key}, ${raw}); } catch {}` });
}
