// Compares the kernel's measurements (doc-NNNN.rs.json, examples/corpus.rs) with the base's (doc-NNNN.js.json,
// tools/corpus.mjs) over a corpus directory, per fact kind.
//   node native/kernel/crates/cc-measure/tools/compare.mjs <corpus dir> [details.json]
// Person facts are compared twice: with the base's logic over a set view of the records' flat boxes (`records`: the
// port itself) and over the page's drawn meshes (`page`: what the Studio reads today). A row is `exact` when every
// field and the text are equal, `close` when kind and frames are equal and every number in text and fields is
// within 0.011 (one rounding step of 0.01) of the other side's.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [dir, detailsPath] = process.argv.slice(2);
const TOL = 0.011;
const names = readdirSync(dir).filter(n => n.endsWith(".js.json")).map(n => n.slice(0, -8)).sort();
const numbersOf = text => (text.match(/-?\d+(\.\d+)?/g) ?? []).map(Number);
const wordsOf = text => text.replace(/-?\d+(\.\d+)?/g, "#");
// fields the kernel adds to a base row (CONTRACT.md 9): travel names its posture
const ADDED = { travel: ["posture"] };
const rowText = (row, base = row) => JSON.stringify(Object.fromEntries(Object.entries(row).filter(([k]) => k in base || !(ADDED[row.kind] ?? []).includes(k)).sort()));
const closeRows = (a, b) => {
	if (a.kind !== b.kind || a.frames[0] !== b.frames[0] || a.frames[1] !== b.frames[1]) return false;
	if (wordsOf(a.text) !== wordsOf(b.text)) return false;
	const na = numbersOf(a.text), nb = numbersOf(b.text);
	if (na.length !== nb.length || na.some((v, i) => Math.abs(v - nb[i]) > TOL)) return false;
	for (const k of Object.keys(b)) {
		if (["text", "frames", "characterId"].includes(k)) continue;
		const [x, y] = [a[k], b[k]];
		if (typeof x === "number" && typeof y === "number") { if (Math.abs(x - y) > TOL) return false; }
		else if (JSON.stringify(x) !== JSON.stringify(y)) return false;
	}
	return true;
};

const tally = {}, details = { people: { records: [], page: [] }, rest: [], placements: [], boxChecks: [], cameras: [], framing: [] };
const count = (group, key, field) => { tally[group] ??= {}; tally[group][key] ??= { base: 0, kernel: 0, exact: 0, close: 0 }; tally[group][key][field] += 1; };
let maxPlacement = 0, maxCamera = { pos: 0, angle: 0, fov: 0 }, maxFraction = 0, maxInFrame = 0, maxHidden = 0;

for (const name of names) {
	const js = JSON.parse(readFileSync(join(dir, `${name}.js.json`), "utf8"));
	const rs = JSON.parse(readFileSync(join(dir, `${name}.rs.json`), "utf8"));
	for (const side of ["records", "page"]) {
		const ids = new Set([...Object.keys(js.people[side]), ...Object.keys(rs.people)]);
		for (const id of ids) {
			const base = js.people[side][id] ?? [], ours = [...(rs.people[id] ?? [])];
			for (const row of base) count(`people.${side}`, row.kind, "base");
			for (const row of ours) count(`people.${side}`, row.kind, "kernel");
			const left = [...ours];
			const unmatched = [];
			for (const row of base) {
				let at = left.findIndex(r => rowText(r, row) === rowText(row));
				if (at >= 0) { count(`people.${side}`, row.kind, "exact"); count(`people.${side}`, row.kind, "close"); left.splice(at, 1); continue; }
				at = left.findIndex(r => closeRows(r, row));
				if (at >= 0) { count(`people.${side}`, row.kind, "close"); details.people[side].push({ doc: name, id, close: true, base: row.text, kernel: left[at].text }); left.splice(at, 1); continue; }
				unmatched.push(row);
			}
			if (unmatched.length || left.length) details.people[side].push({ doc: name, id, base: unmatched.map(r => r.text), kernel: left.map(r => r.text) });
		}
	}
	js.rest.records.forEach((r, i) => {
		const ours = rs.rest[i];
		for (const [side, base] of [["records", r], ["page", js.rest.page[i]]]) {
			count(`rest.${side}`, "rest", "base"); count(`rest.${side}`, "rest", "kernel");
			if (base.y === ours.y && base.on === ours.on) { count(`rest.${side}`, "rest", "exact"); count(`rest.${side}`, "rest", "close"); }
			else if (Math.abs(base.y - ours.y) <= TOL) { count(`rest.${side}`, "rest", "close"); details.rest.push({ doc: name, side, query: js.queries.rest[i], base, kernel: ours, close: true }); }
			else details.rest.push({ doc: name, side, query: js.queries.rest[i], base, kernel: ours });
		}
	});
	for (const [id, rows] of Object.entries(js.placements)) rows.forEach((row, i) => {
		const ours = rs.placements[id][i];
		const d = Math.max(Math.abs(row.x - ours.x), Math.abs(row.y - ours.y), Math.abs(row.z - ours.z), Math.abs(row.rot - ours.rot));
		maxPlacement = Math.max(maxPlacement, d);
		count("placements", "placement", "base"); count("placements", "placement", "kernel");
		if (d <= 1e-9 && row.posture === ours.posture) { count("placements", "placement", "exact"); count("placements", "placement", "close"); }
		else details.placements.push({ doc: name, id, base: row, kernel: ours });
	});
	for (const [id, clause] of Object.entries(js.boxChecks)) {
		count("boxChecks", "parts", "base"); count("boxChecks", "parts", "kernel");
		// the base's lifted clause ends in an instruction ("lower the parts so it stands"); the kernel says the number only
		const base = (clause ?? "").replace(/lowest point is (-?[\d.]+) m above the base \(y 0\): lower the parts so it stands/, "lowest point $1 m over the object's base (y 0)");
		if (base === rs.boxChecks[id]) { count("boxChecks", "parts", "exact"); count("boxChecks", "parts", "close"); }
		else details.boxChecks.push({ doc: name, id, base: clause, kernel: rs.boxChecks[id] });
	}
	for (const [id, rows] of Object.entries(js.cameras)) rows.forEach((row, i) => {
		if (!row) return;
		const ours = rs.cameras[id][i];
		count("cameras", "camera", "base"); count("cameras", "camera", "kernel");
		const wrap = a => Math.abs(Math.atan2(Math.sin(a), Math.cos(a)));
		const dp = Math.max(...["x", "y", "z"].map(k => Math.abs(row.position[k] - ours.position[k]))), da = Math.max(wrap(row.yaw - ours.yaw), Math.abs(row.pitch - ours.pitch)), df = Math.abs(row.fovDeg - ours.fovDeg) + Math.abs((row.rollDeg ?? 0) - ours.rollDeg);
		maxCamera = { pos: Math.max(maxCamera.pos, dp), angle: Math.max(maxCamera.angle, da), fov: Math.max(maxCamera.fov, df) };
		if (dp <= 1e-9 && da <= 1e-9 && df <= 1e-9) { count("cameras", "camera", "exact"); count("cameras", "camera", "close"); }
		else details.cameras.push({ doc: name, id, base: row, kernel: ours });
	});
	for (const [id, framing] of Object.entries(js.framing)) {
		if (!framing || framing.notMeasured) continue;
		// the base's check looks through a camera without its roll (a lookAt camera); the kernel's own facts keep the
		// roll. Compared here: the kernel's check with the roll set to 0, and how many frames the roll changes.
		const ours = rs.framingLevel[id] ?? [], rolled = rs.framing[id] ?? [];
		for (const r of rolled) { const level = ours.find(x => x.frame === r.frame); if (level && JSON.stringify(level) !== JSON.stringify(r)) count("framing", "roll changes the check", "kernel"); }
		for (const check of framing.sampledChecks) {
			const mine = ours.find(r => r.frame === check.frame);
			count("framing", "size", "base");
			if (!mine) { details.framing.push({ doc: name, id, frame: check.frame, missing: true }); continue; }
			count("framing", "size", "kernel");
			const df = Math.abs(mine.screenFraction - check.screenFraction);
			maxFraction = Math.max(maxFraction, df);
			if (df <= 1e-9) { count("framing", "size", "exact"); count("framing", "size", "close"); } else details.framing.push({ doc: name, id, frame: check.frame, screenFraction: [check.screenFraction, mine.screenFraction] });
			const issue = framing.issueFrames.find(f => f.frame === check.frame);
			for (const s of mine.subjects) {
				const baseSubject = issue?.subjects?.find(x => x.id === s.id);
				const baseCodes = baseSubject?.codes ?? [];
				const myCodes = [s.clipped && "CLIPPED", s.behind && "BEHIND_CAMERA", s.hidden >= 0.5 && "OCCLUDED"].filter(Boolean);
				for (const [kind, code] of [["cut", "CLIPPED"], ["behind", "BEHIND_CAMERA"], ["hidden", "OCCLUDED"]]) {
					if (baseCodes.includes(code)) count("framing", kind, "base");
					if (myCodes.includes(code)) count("framing", kind, "kernel");
					if (baseCodes.includes(code) && myCodes.includes(code)) {
						const d = kind === "cut" ? Math.abs(Math.round(s.inFrame * 1000) / 1000 - baseSubject.inFrame) : kind === "hidden" ? Math.abs(Math.round(s.hidden * 1000) / 1000 - baseSubject.hidden) : 0;
						if (kind === "cut") maxInFrame = Math.max(maxInFrame, d);
						if (kind === "hidden") maxHidden = Math.max(maxHidden, d);
						count("framing", kind, "close");
						if (d <= 1e-9) count("framing", kind, "exact"); else details.framing.push({ doc: name, id, frame: check.frame, subject: s.id, kind, base: baseSubject, kernel: s });
					} else if (baseCodes.includes(code) !== myCodes.includes(code)) details.framing.push({ doc: name, id, frame: check.frame, subject: s.id, kind, base: baseCodes, kernel: myCodes, ours: s });
				}
			}
		}
	}
}

const lines = [`${names.length} documents`, "", "| group | kind | base | kernel | exact | within tolerance |", "| --- | --- | --- | --- | --- | --- |"];
for (const [group, kinds] of Object.entries(tally)) for (const [kind, t] of Object.entries(kinds)) lines.push(`| ${group} | ${kind} | ${t.base} | ${t.kernel} | ${t.exact} | ${t.close} |`);
lines.push("", `largest differences: placement ${maxPlacement.toExponential(2)}; camera position ${maxCamera.pos.toExponential(2)} m, angle ${maxCamera.angle.toExponential(2)} rad, lens+roll ${maxCamera.fov.toExponential(2)} deg; screenFraction ${maxFraction.toExponential(2)}; inFrame ${maxInFrame}; hidden ${maxHidden}`);
lines.push(`unexplained rows listed in details: people.records ${details.people.records.filter(d => !d.close).length}, people.page ${details.people.page.filter(d => !d.close).length}, rest ${details.rest.filter(d => !d.close).length}, placements ${details.placements.length}, boxChecks ${details.boxChecks.length}, cameras ${details.cameras.length}, framing ${details.framing.length}`);
console.log(lines.join("\n"));
if (detailsPath) writeFileSync(detailsPath, JSON.stringify({ tally, details }, null, 1));
