#!/usr/bin/env node
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { computePackageDigest, officialPackageCheck, verifyPackageMarker } from "../bin/package-signature.mjs";

// The child of the language check below: print one package's digest under this process's language.
if (process.argv[2] === "--digest") {
	console.log(`${new Intl.Collator().compare("ch", "cz") < 0 ? "ch<cz" : "cz<ch"} ${computePackageDigest(process.argv[3])}`);
	process.exit(0);
}

// The digest must not depend on the machine's language: the signer and every user compute it, each under their own.
// It ordered the files with localeCompare, so the signed 3.3.6 package read as changed under a Czech, Turkish,
// Hungarian, Estonian or Lithuanian system; with the telemetry gate back that would have turned those users off.
{
	const packed = mkdtempSync(join(tmpdir(), "cozyclay-package-order-"));
	try {
		mkdirSync(join(packed, "bin"));
		const contents = { "bin/Zeta.js": "z\n", "bin/alpha.js": "a\n", "bin/ch.js": "ch\n", "bin/cz.js": "cz\n" };
		for (const [name, text] of Object.entries(contents)) writeFileSync(join(packed, name), text);
		const hash = createHash("sha256");
		// code units: "Z" (0x5a) before every lower-case letter, "ch" before "cz"
		for (const name of ["bin/Zeta.js", "bin/alpha.js", "bin/ch.js", "bin/cz.js"]) hash.update(name).update("\0").update(contents[name]).update("\0");
		const expected = hash.digest("hex");
		assert.equal(computePackageDigest(packed), expected, "the digest orders files by code unit, the same on every machine");
		const seen = new Set();
		for (const language of ["en_US.UTF-8", "cs_CZ.UTF-8", "tr_TR.UTF-8"]) {
			const child = spawnSync(process.execPath, [fileURLToPath(import.meta.url), "--digest", packed], { env: { ...process.env, LC_ALL: language, LANG: language }, encoding: "utf8" });
			const [order, digest] = child.stdout.trim().split(" ");
			assert.equal(digest, expected, `the digest under ${language} (${child.stderr})`);
			seen.add(order);
		}
		// Where the system hands the language to Node (not every platform does), the two orders really were tried.
		console.log(`package digest is the same under every language PASS (collation orders tried: ${[...seen].join(", ")})`);
	} finally {
		rmSync(packed, { recursive: true, force: true });
	}
}

const directory = mkdtempSync(join(tmpdir(), "cozyclay-package-signature-"));
mkdirSync(join(directory, "dist"));
mkdirSync(join(directory, "dist", "media"));
mkdirSync(join(directory, "tools"));
mkdirSync(join(directory, "dist", "scene-node", "scene"), { recursive: true });
const content = join(directory, "dist", "scene-node", "scene", "content.js");
writeFileSync(content, "export default 1;");
writeFileSync(join(directory, "README.md"), "signed package\n");
writeFileSync(join(directory, "dist", "media", "demo.mp4"), "demo video\n");
writeFileSync(join(directory, "tools", "qa-check.mjs"), "qa script\n");
mkdirSync(join(directory, "tools", "lowvis"));
writeFileSync(join(directory, "tools", "lowvis", "bench.mjs"), "bench\n");
const marker = join(directory, "dist", "cozyclay-package.json");
const metadata = { version: "1.5.0" };
const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const publicDer = publicKey.export({ format: "der", type: "spki" }).toString("base64");
const payload = JSON.stringify({
	distribution: "npm",
	package: "cozyclay",
	version: "1.5.0",
	repository: "HaD0Yun/CozyClay",
	content_sha256: computePackageDigest(directory),
});

try {
	writeFileSync(marker, JSON.stringify({
		payload,
		signature: sign(null, Buffer.from(payload), privateKey).toString("base64"),
	}));
	assert.equal(verifyPackageMarker(marker, directory, metadata, publicDer), true);

	writeFileSync(join(directory, "dist", "media", "demo.mp4"), "re-encoded demo video\n");
	writeFileSync(join(directory, "tools", "qa-check.mjs"), "edited qa script\n");
	writeFileSync(join(directory, "tools", "lowvis", "bench.mjs"), "edited bench\n");
	assert.equal(
		verifyPackageMarker(marker, directory, metadata, publicDer),
		true,
		"files excluded by package.json#files do not invalidate the package marker",
	);

	// The launcher's telemetry gate (bin/cozyclay.mjs): the signed package only, never a source checkout or a renamed copy.
	const named = { ...metadata, name: "cozyclay" };
	const official = officialPackageCheck(directory, { sourceCheckout: false, metadata: named, publicKey: publicDer });
	assert.equal(official(), true, "the signed package passes the gate");
	assert.equal(officialPackageCheck(directory, { sourceCheckout: true, metadata: named, publicKey: publicDer })(), false, "a source checkout is never official, signed marker or not");
	assert.equal(officialPackageCheck(directory, { sourceCheckout: false, metadata: { ...named, name: "cozyclay-fork" }, publicKey: publicDer })(), false, "a renamed copy is not official");
	assert.equal(officialPackageCheck(directory, { sourceCheckout: false, metadata: named })(), false, "a marker signed by another key is not official");

	writeFileSync(content, "export default 2;");
	assert.equal(verifyPackageMarker(marker, directory, metadata, publicDer), false, "scene scripts must be signed");
	writeFileSync(content, "export default 1;");
	writeFileSync(join(directory, "README.md"), "forked package\n");
	assert.equal(verifyPackageMarker(marker, directory, metadata, publicDer), false, "modified package content is rejected");
	assert.equal(verifyPackageMarker(join(directory, "missing.json"), directory, metadata, publicDer), false);
	assert.equal(official(), true, "the answer is read once per process: the digest is not recomputed on every page load");
	assert.equal(officialPackageCheck(directory, { sourceCheckout: false, metadata: named, publicKey: publicDer })(), false, "a copy whose files changed is not official");
	rmSync(marker);
	assert.equal(officialPackageCheck(directory, { sourceCheckout: false, metadata: named, publicKey: publicDer })(), false, "an unsigned build is not official");

	console.log("all official package signature checks PASS");
} finally {
	rmSync(directory, { recursive: true, force: true });
}
