// A box project measures its box persons with the scene kernel (cc-measure through cc-wasm `page.measure`), from the
// records as they are authored now: an object an edit added or moved in this same call is measured before the stage
// draws it. It takes the place of the drawn-scene probe (box-person-probe.js) on globalThis.__cozyclayBoxPerson,
// with the same three answers (restHeight, pinRest, boxPersonFacts) and the facts in the shape the receipts and
// entity rows carry (studio-agent-protocol.js boxFact). The kernel reads each part as its declared flat box; the
// drawn page rounded its edges (CONTRACT.md 4.2).
//
// The kernel answers only for what it read. When the records hold something it leaves out (`notMeasured`: an object
// with a part that is not a plain box, one on a route, a carrier or a parent, another renderer; a box person with
// placement keys or a parent), or when it refuses the document, the call is answered by the drawn-scene probe that
// was installed before (`drawn`), as on the base: nothing is told as measured that the kernel did not measure.
import { pinRest } from "../box-person-path.js";
import { kernelResult } from "./kernel-wasm.js";

// the fields each kind carries on the page (box-person-path.js figureFacts), in its order
const KIND_FIELDS = { support: ["posture", "y"], inside: ["depthM"], facing: ["angleDeg", "backGapM"], travel: ["distanceM"], clear: [] };
const frameText = ([first, last]) => first === last ? `frame ${first}` : `frames ${first}-${last}`;

/** A project document holding one scene of `objects`, `characters` and a timeline of `frameCount`: what is measured. */
export function measuredDocument({ objects = [], characters = [], frameCount = 360 }) {
	return { app: "cozyclay", kind: "project", version: 5, name: "measure", form: "box",
		scenes: { version: 5, activeSceneId: "measure", scenes: [{ id: "measure", name: "measure", objects,
			shotDocument: { version: 8, frameCount, waypoints: [], shots: [] }, stage: { characters } }] } };
}

/** A kernel person fact as the page's receipts carry it: `characterId`, the frames written before the text. */
export function pageFact(fact) {
	const joiner = fact.kind === "travel" || fact.kind === "clear" ? ": " : " ";
	const text = `${frameText(fact.frames)}${joiner}${fact.text}`.slice(0, 240);
	// key order as figureFacts writes it: a travel fact carries its distance before its text
	if (fact.kind === "travel") return { characterId: fact.subject, frames: fact.frames, kind: fact.kind, distanceM: fact.distanceM ?? null, text };
	const out = { characterId: fact.subject, frames: fact.frames, kind: fact.kind, text };
	if (fact.objectId !== undefined && fact.objectId !== null) out.objectId = fact.objectId;
	for (const key of KIND_FIELDS[fact.kind] ?? []) out[key] = fact[key] ?? null;
	return out;
}

const PROXY_FIGURE = "proxy-figure";
/** Whether `notMeasured` names something the drawn page would have measured: a shown object, or a box person. */
function leftOut(notMeasured, { objects = [], characters = [] }) {
	return (notMeasured ?? []).some(row =>
		(row.what === "object" && objects.some(o => o.id === row.id && !o.hidden))
		|| (row.what === "character" && characters.some(c => c.id === row.id && c.model === PROXY_FIGURE && !c.hidden)));
}

/**
 * The probe over kernel surface `kernel` ({ call }) and `records()`: { objects, characters, frameCount } of the page
 * now. `drawn` is the probe it stands in front of (the drawn-scene one App installed, or none). Installed on
 * globalThis.__cozyclayBoxPerson; answers what the drawn probe answered. `probe.answered` counts which side answered.
 */
export function installKernelProbe(kernel, records, drawn = globalThis.__cozyclayBoxPerson ?? null) {
	const measure = params => kernelResult(kernel.call({ method: "page.measure", params }));
	const answered = { kernel: 0, drawn: 0 };
	// the kernel's answer, or null when the drawn probe is to answer: the kernel left something out or refused the
	// document. With no drawn probe (Node) the kernel's answer stands, and a refusal is thrown.
	const ask = (params, read) => {
		try {
			const answer = measure(params);
			if (drawn && leftOut(answer.notMeasured, read)) { answered.drawn++; return null; }
			answered.kernel++;
			return answer;
		} catch (error) {
			if (!drawn) throw error;
			answered.drawn++;
			return null;
		}
	};
	const probe = {
		kernel: true, drawn, answered,
		restHeight: (posture, x, z, heading = 0, scale = 1) => {
			if (!["sit", "lie"].includes(posture)) return { y: 0, on: null };
			const now = records();
			const answer = ask({ document: measuredDocument({ objects: now.objects, frameCount: now.frameCount }), ask: "rest", posture, x, z, heading, scale }, { objects: now.objects });
			return answer ? { y: answer.y, on: answer.on } : drawn.restHeight(posture, x, z, heading, scale);
		},
		pinRest: args => pinRest(probe.restHeight, args),
		boxPersonFacts: ({ characters, objects, frameCount }) => {
			// only box persons are measured (a rig character's row, with its takes, stays in the page)
			const people = (characters ?? []).filter(row => row?.model === PROXY_FIGURE);
			const answer = ask({ document: measuredDocument({ objects, characters: people, frameCount }), ask: "people" }, { objects, characters: people });
			if (!answer) return drawn.boxPersonFacts({ characters, objects, frameCount });
			const facts = new Map();
			for (const fact of answer.facts) {
				const row = pageFact(fact);
				if (!facts.has(row.characterId)) facts.set(row.characterId, []);
				facts.get(row.characterId).push(row);
			}
			return facts;
		},
	};
	globalThis.__cozyclayBoxPerson = probe;
	return probe;
}
