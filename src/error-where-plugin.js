// Build-only: writes assets/error-areas.json for app:error `where` (#1427,
// error-where.js). The build makes hidden source maps; for every JS chunk this
// turns its map into, per output line, [column, area index] runs that start
// wherever the area of the source module changes. Then the .map files are
// dropped from the output, so no source map ships, and the table holds no path.
import { dirname, join, relative, resolve } from "node:path";
import { WHERE_VALUES, areaForSource } from "./error-where.js";

const B64 = new Map([..."ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"].map((char, index) => [char, index]));

/** The [generated column, source index] of every segment, per generated line (source map v3 mappings). */
export function decodeMappings(mappings) {
	const lines = [];
	let source = 0;
	for (const line of String(mappings ?? "").split(";")) {
		const segments = [];
		let column = 0;
		for (const segment of line.split(",")) {
			if (!segment) continue;
			const fields = [];
			let value = 0, shift = 0;
			for (const char of segment) {
				const digit = B64.get(char);
				if (digit === undefined) break;
				value += (digit & 31) << shift;
				if (digit & 32) { shift += 5; continue; }
				fields.push(value & 1 ? -(value >>> 1) : value >>> 1);
				value = 0;
				shift = 0;
			}
			column += fields[0] ?? 0;
			if (fields.length >= 4) {
				source += fields[1];
				segments.push([column, source]);
			}
		}
		lines.push(segments);
	}
	return lines;
}

/** One chunk's table entry from its source map: { lines: [[col, area, col, area, ...], ...] }. */
export function areaRuns(map, toRepoPath = (source) => source) {
	const areaOf = (map?.sources ?? []).map((source) => WHERE_VALUES.indexOf(areaForSource(toRepoPath(source))));
	let previous = -1;
	const lines = decodeMappings(map?.mappings).map((segments) => {
		const runs = [];
		for (const [column, source] of segments) {
			const area = areaOf[source] ?? -1;
			if (area < 0 || area === previous) continue;
			runs.push(column, area);
			previous = area;
		}
		return runs;
	});
	while (lines.length && lines.at(-1).length === 0) lines.pop();
	return { lines };
}

/** The Vite plugin: hidden source maps in, error-areas.json out, no .map shipped. */
export function errorAreasTable() {
	let root = process.cwd(), outDir = "dist";
	return {
		name: "cozyclay-error-areas",
		apply: "build",
		config: () => ({ build: { sourcemap: "hidden" } }),
		configResolved(config) {
			root = config.root;
			outDir = resolve(config.root, config.build.outDir);
		},
		// Last, after Vite's own post hooks have finished editing chunk code (and its map).
		generateBundle: { order: "post", handler(_options, bundle) {
			const files = {};
			for (const [fileName, output] of Object.entries(bundle)) {
				if (output.type !== "chunk" || !fileName.startsWith("assets/")) continue;
				// The emitted .map asset is the final (minified) map; chunk.map can describe the code before minification.
				const asset = bundle[`${fileName}.map`];
				const map = asset?.source ? JSON.parse(typeof asset.source === "string" ? asset.source : new TextDecoder().decode(asset.source)) : output.map;
				// Map sources are relative to the map file: back to a repo path ("src/x.js", "node_modules/...").
				const base = dirname(join(outDir, fileName));
				if (map) files[fileName.slice("assets/".length)] = areaRuns(map, (source) => relative(root, resolve(base, `${map.sourceRoot ?? ""}${source}`)).replaceAll("\\", "/"));
			}
			for (const fileName of Object.keys(bundle)) if (fileName.endsWith(".map")) delete bundle[fileName];
			this.emitFile({ type: "asset", fileName: "assets/error-areas.json", source: JSON.stringify({ v: 1, files }) });
		} },
	};
}
