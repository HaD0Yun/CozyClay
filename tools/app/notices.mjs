// Package only crates in the locked target graph. A lockfile alone also lists tests and other OSes.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

function cargo(root, args) {
	return execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
}

export function hostTarget(root) {
	return cargo(root, ["-vV"]).match(/^host: (\S+)/m)[1];
}

function crates(root, target, manifest, packages) {
	const common = ["--locked", "--manifest-path", manifest];
	const from = cargo(root, ["tree", ...common, "--target", target, "--edges", "normal,build", "--prefix", "none", "--format", "{p}", ...packages]);
	const linked = new Set(from.split(/\r?\n/).map(line => line.split(" ").slice(0, 2).join(" ")));
	const metadata = JSON.parse(cargo(root, ["metadata", ...common, "--format-version", "1", "--filter-platform", target]));
	return metadata.packages.filter(p => p.source && linked.has(`${p.name} v${p.version}`));
}

export function dependencies(root, target) {
	const app = crates(root, target, "native/app/Cargo.toml", []);
	const kernel = crates(root, target, "native/kernel/Cargo.toml", ["-p", "cc-cli"]);
	const all = new Map([...app, ...kernel].map(p => [p.id, p]));
	return [...all.values()].sort((a, b) => a.id.localeCompare(b.id));
}

const standard = new Set(["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "Zlib", "ISC", "Unicode-3.0"]);

// A disjunction can be satisfied by a single permitted choice. Check both sides of AND.
function allowed(pkg, target) {
	if (pkg.license === "MPL-2.0") return pkg.name === "option-ext" && pkg.version === "0.2.0" && target.endsWith("-apple-darwin");
	if (pkg.license === "(MIT OR Apache-2.0) AND Unicode-3.0") return true;
	if (!pkg.license || /[()]/.test(pkg.license)) return false;
	return pkg.license.split(" AND ").every(term => term.split(/ OR |\//).some(choice => standard.has(choice)));
}

export function writeNotices(resources, target, packages, { systemNode = false } = {}) {
	const texts = new Map();
	const lines = [
		`CozyClay desktop dependencies for ${target}`,
		"See studio/THIRD_PARTY_NOTICES.md for the Studio and its WebAssembly modules.",
		...(systemNode ? [] : [`Node.js ${process.version}  https://github.com/nodejs/node/blob/${process.version}/LICENSE`]),
	];
	for (const pkg of packages) {
		const { name, version, license, manifest_path: path } = pkg;
		if (!allowed(pkg, target)) throw new Error(`Review ${name} ${version} (${license}) for ${target}`);
		const dir = dirname(path);
		const refs = [];
		for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
			if (!entry.isFile() || !/^(?:licen[cs]e|copying|notice|copyright)/i.test(entry.name)) continue;
			const text = readFileSync(join(dir, entry.name), "utf8").trim();
			if (!text) continue;
			if (!texts.has(text)) texts.set(text, texts.size + 1);
			refs.push(`[${texts.get(text)}]`);
		}
		if (/Unicode-3\.0|MPL-2\.0/.test(license) && refs.length === 0) throw new Error(`Missing licence for ${name}`);
		lines.push("", `${name} ${version}  ${license} ${refs.join(" ")}`, `https://crates.io/crates/${name}/${version}`);
		if (pkg.repository) lines.push(pkg.repository);
		if (license === "MPL-2.0") {
			const source = `sources/${name}-${version}`;
			mkdirSync(join(resources, "sources"), { recursive: true });
			cpSync(dir, join(resources, source), { recursive: true, filter: file => !file.endsWith(".cargo-ok") });
			lines.push(`Unmodified source included in ${source}`);
		}
	}
	for (const [text, number] of texts) lines.push("", `[${number}]`, text);
	writeFileSync(join(resources, "THIRD_PARTY_NOTICES.txt"), lines.join("\n") + "\n");
}
