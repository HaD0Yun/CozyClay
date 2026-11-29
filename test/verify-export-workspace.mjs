#!/usr/bin/env node
// Export folder: safe names, collision numbering, directory writes and the download fallback.
import assert from "node:assert/strict";
import { collisionName, sanitizeExportName, saveExport, writeBlobToDirectory } from "../src/export-workspace.js";

class FakeFileHandle {
	constructor(directory, name) {
		this.directory = directory;
		this.name = name;
	}

	async createWritable() {
		const { directory, name } = this;
		return {
			async write(blob) {
				if (directory.failWrites) throw new Error("disk full");
				directory.files.set(name, blob);
			},
			async close() {},
			async abort() {},
		};
	}
}

class FakeDirectory {
	constructor(name = "Exports", { failWrites = false } = {}) {
		this.name = name;
		this.files = new Map();
		this.failWrites = failWrites;
	}

	async getFileHandle(name, options = {}) {
		if (this.files.has(name)) return new FakeFileHandle(this, name);
		if (options.create) {
			this.files.set(name, new Blob([]));
			return new FakeFileHandle(this, name);
		}
		const error = new Error(`${name} not found`);
		error.name = "NotFoundError";
		throw error;
	}

	async removeEntry(name) {
		this.files.delete(name);
	}
}

class ReadOnlyDirectory {
	constructor() {
		this.name = "Read only";
	}

	async getFileHandle() {
		const error = new Error("read only");
		error.name = "NotAllowedError";
		throw error;
	}
}

function downloadSpy() {
	const calls = [];
	const download = (source, name) => { calls.push({ source, name }); };
	return { calls, download };
}

assert.equal(sanitizeExportName("../../evil.mp4"), "evil.mp4");
assert.equal(sanitizeExportName("shot:01?.mp4"), "shot-01-.mp4");
assert.equal(sanitizeExportName(".hidden"), "hidden");
assert.equal(sanitizeExportName("   "), "cozyclay-export");
console.log("PASS export names keep one safe segment");

assert.equal(collisionName("shot.zip", 2), "shot (2).zip");
assert.equal(collisionName("README", 1), "README (1)");
console.log("PASS collision names number like browser downloads");

const directory = new FakeDirectory();
directory.files.set("shot.zip", new Blob(["old"]));
directory.files.set("shot (1).zip", new Blob(["older"]));
const written = await writeBlobToDirectory(directory, new Blob(["new"], { type: "application/zip" }), "shot.zip");
assert.equal(written.name, "shot (2).zip");
assert.equal(await directory.files.get("shot (2).zip").text(), "new");
assert.equal(await directory.files.get("shot.zip").text(), "old");
console.log("PASS a folder write never overwrites an existing file");

const raceDirectory = new FakeDirectory();
const raced = await Promise.all([
	writeBlobToDirectory(raceDirectory, new Blob(["one"]), "race.zip"),
	writeBlobToDirectory(raceDirectory, new Blob(["two"]), "race.zip"),
]);
assert.deepEqual(raced.map((entry) => entry.name).sort(), ["race (1).zip", "race.zip"]);
const raceTexts = await Promise.all([...raceDirectory.files.values()].map((blob) => blob.text()));
assert.deepEqual(raceTexts.sort(), ["one", "two"]);
console.log("PASS overlapping writes with one name get different names");

const failing = new FakeDirectory("Exports", { failWrites: true });
await assert.rejects(writeBlobToDirectory(failing, new Blob(["broken"]), "failed.zip"), /disk full/);
assert.equal(failing.files.has("failed.zip"), false);
console.log("PASS a failed write leaves no partial file");

const workspaceSpy = downloadSpy();
const workspaceSave = await saveExport(new Blob(["pack"]), "shot.zip", { directory, download: workspaceSpy.download });
assert.equal(workspaceSave.method, "workspace");
assert.equal(workspaceSave.name, "shot (3).zip");
assert.equal(workspaceSave.folderName, "Exports");
assert.equal(workspaceSpy.calls.length, 0);
console.log("PASS a save with a folder writes into it and skips the download");

const noWorkspaceSpy = downloadSpy();
const noWorkspaceSave = await saveExport(new Blob(["pack"]), "shot.zip", { directory: null, download: noWorkspaceSpy.download });
assert.equal(noWorkspaceSave.method, "download");
assert.equal(noWorkspaceSpy.calls.length, 1);
assert.equal(noWorkspaceSpy.calls[0].name, "shot.zip");
assert.ok(noWorkspaceSpy.calls[0].source instanceof Blob);
console.log("PASS no folder falls back to the download with the original bytes");

const readOnlySpy = downloadSpy();
const readOnlySave = await saveExport(new Blob(["pack"]), "shot.zip", { directory: new ReadOnlyDirectory(), download: readOnlySpy.download });
assert.equal(readOnlySave.method, "download");
assert.equal(readOnlySave.reason, "workspace-write-failed");
assert.equal(readOnlySpy.calls.length, 1);
assert.equal(readOnlySpy.calls[0].name, "shot.zip");
console.log("PASS a folder write failure falls back to the download");

const permissionSpy = downloadSpy();
const permissionSave = await saveExport(new Blob(["pack"]), "permission.zip", { directory, permission: "prompt", download: permissionSpy.download });
assert.equal(permissionSave.method, "download");
assert.equal(permissionSave.reason, "workspace-permission");
assert.equal(permissionSpy.calls.length, 1);
console.log("PASS a folder without permission falls back to the download");

const dataDirectory = new FakeDirectory();
const dataSpy = downloadSpy();
const dataUrl = `data:text/plain;base64,${Buffer.from("data-url").toString("base64")}`;
const dataSave = await saveExport(dataUrl, "note.txt", { directory: dataDirectory, download: dataSpy.download });
assert.equal(dataSave.method, "workspace");
assert.equal(await dataDirectory.files.get("note.txt").text(), "data-url");
assert.equal(dataSpy.calls.length, 0);
console.log("PASS a data URL export is decoded into the folder");

// export:saved: one closed method/reason pair per saved file, never a name.
const saved = [];
const spy = (event, props) => saved.push({ event, props });
const ignore = () => {};
await saveExport(new Blob(["a"]), "private-a.zip", { directory: new FakeDirectory(), download: ignore, track: spy });
await saveExport(new Blob(["b"]), "private-b.zip", { download: ignore, track: spy });
await saveExport(new Blob(["c"]), "private-c.zip", { directory: null, download: ignore, track: spy });
await saveExport(new Blob(["d"]), "private-d.zip", { directory: new FakeDirectory(), permission: "denied", download: ignore, track: spy });
await saveExport(new Blob(["e"]), "private-e.zip", { directory: new ReadOnlyDirectory(), download: ignore, track: spy });
assert.deepEqual(saved, [
	{ event: "export:saved", props: { method: "workspace", reason: "none" } },
	{ event: "export:saved", props: { method: "download", reason: "unsupported" } },
	{ event: "export:saved", props: { method: "download", reason: "no_workspace" } },
	{ event: "export:saved", props: { method: "download", reason: "permission" } },
	{ event: "export:saved", props: { method: "download", reason: "write_failed" } },
]);
console.log("PASS every save reports export:saved with its method and closed fallback reason");

console.log("PASS all export workspace checks");
