// spec.use in its declared shape, a list of { skill, f0, args? } (schema/fields.js USE_FIELDS, topic skills), #1471.
//   shapeUse(spec, notes)  the shapes with one reading, before correct.js fixes each entry; each is named in notes
//                          ("corrected: ..."): one entry sent bare instead of in a list is that list; an entry keyed by its
//                          skill ({ walkTo: { f0, args } }) is { skill: "walkTo", f0, args }; an f0 written as a whole-number
//                          string ("10") is that number. Anything else (a map of several skills, a bare skill name, no f0)
//                          is left for skills/index.js to refuse.
//   repairLine(at, skill)  the last line of a spec.use shape refusal: the exact field path, the accepted shape and one
//                          valid entry (the named skill's own example, skills/info.js), so the caller can correct the
//                          spec and send it once more without asking the user again.
//   repairOfUse(message)     that line read back from a refusal message as { path, shape, example } (a compile in the
//                          browser's worker passes its message only), for the refusal's details.repair; null for any
//                          other refusal, which no reshaping of spec.use can fix.
import { SKILL_INFO } from "./skills/info.js";

const plain = v => Boolean(v) && typeof v === "object" && !Array.isArray(v);
const squash = s => String(s).toLowerCase().replace(/[\s_-]/g, "");
const SKILLS = Object.keys(SKILL_INFO);
/** The skill a key names: exact, else the one skill equal to it once case, "_", "-" and spaces are ignored. */
const skillNamed = key => (SKILLS.includes(key) ? key : SKILLS.filter(n => squash(n) === squash(key)).length === 1 ? SKILLS.find(n => squash(n) === squash(key)) : null);

const USE_SHAPE = "spec.use is a list of { skill: <skill name>, f0: <integer start frame, 0 or more>, args?: { <that skill's args> } }";
const LIST_EXAMPLE = { skill: "standIdle", ...SKILL_INFO.standIdle.example };
const exampleOf = skill => (SKILL_INFO[skill] ? { skill, ...SKILL_INFO[skill].example } : LIST_EXAMPLE);

/** An entry keyed by its skill: { walkTo: { f0, args } } (f0 / args may also sit beside the key) -> { skill: "walkTo", f0, args }. */
function unkey(u, i, notes) {
	if (!plain(u) || u.skill !== undefined) return u;
	const named = Object.keys(u).filter(k => skillNamed(k) && plain(u[k]));
	if (named.length !== 1) return u;
	const { [named[0]]: inner, ...beside } = u;
	if (Object.keys(beside).some(k => !["f0", "args"].includes(k) || k in inner)) return u;
	notes.push(`corrected: use[${i}] { ${named[0]}: {...} } -> use[${i}] { skill: "${skillNamed(named[0])}", ... }: an entry names its skill in skill`);
	return { skill: skillNamed(named[0]), ...beside, ...inner };
}

/** f0 written as a whole-number string ("10") -> 10. */
function numberF0(u, i, notes) {
	if (!plain(u) || typeof u.f0 !== "string" || !/^\d+$/.test(u.f0.trim())) return u;
	notes.push(`corrected: use[${i}].f0 "${u.f0}" -> ${Number(u.f0)}`);
	return { ...u, f0: Number(u.f0) };
}

/** spec with spec.use in its declared shape where that has one reading (see above); spec itself when nothing changed. */
export function shapeUse(spec, notes) {
	if (!plain(spec)) return spec;
	let use = spec.use;
	if (plain(use) && use.skill !== undefined) { use = [use]; notes.push("corrected: spec.use { skill, ... } -> [{ skill, ... }]: spec.use is a list of entries"); }
	else if (plain(use) && Object.keys(use).length === 1 && unkey(use, 0, []) !== use) { use = [use]; notes.push("corrected: spec.use { <skill>: {...} } -> [ ... ]: spec.use is a list of entries"); }
	if (!Array.isArray(use)) return spec;
	const shaped = use.map((u, i) => numberF0(unkey(u, i, notes), i, notes));
	return shaped.every((u, i) => u === spec.use?.[i]) ? spec : { ...spec, use: shaped };
}

/** The repair line of a spec.use shape refusal: at is the field ("use[1].f0", "use"), skill the entry's skill if it has one. */
export const repairLine = (at, skill) => `repair ${`$.args.spec.${at}`}: ${USE_SHAPE}; one valid entry: ${JSON.stringify(exampleOf(skill))}; correct that field and send the spec once more`;

const REPAIR = /^repair (\$\.args\.spec\.use[^\s:]*): (.+); one valid entry: (\{.*\}); correct that field and send the spec once more$/m;
/** { path, shape, example } from a refusal message that carries a repair line, else null. */
export function repairOfUse(message) {
	const m = REPAIR.exec(String(message ?? ""));
	if (!m) return null;
	try { return { path: m[1], shape: m[2], example: JSON.parse(m[3]) }; } catch { return null; }
}
