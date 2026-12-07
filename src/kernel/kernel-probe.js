// A box project measures its box persons with the scene kernel (cc-measure through cc-wasm `page.measure`), from the
// records as they are authored now: an object an edit added or moved in this same call is measured before the stage
// draws it. It takes the place of the drawn-scene probe (box-person-probe.js) on globalThis.__cozyclayBoxPerson,
// with the same three answers (restHeight, pinRest, boxPersonFacts) and the facts in the shape the receipts and
// entity rows carry (studio-agent-protocol.js boxFact). The kernel reads each part as its declared flat box; the
// drawn page rounded its edges (CONTRACT.md 4.2).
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

/**
 * The probe over kernel surface `kernel` ({ call }) and `records()`: { objects, characters, frameCount } of the page
 * now. Installed on globalThis.__cozyclayBoxPerson; answers what the drawn probe answered.
 */
export function installKernelProbe(kernel, records) {
	const measure = params => kernelResult(kernel.call({ method: "page.measure", params }));
	const probe = {
		kernel: true,
		restHeight: (posture, x, z, heading = 0, scale = 1) => {
			if (!["sit", "lie"].includes(posture)) return { y: 0, on: null };
			const now = records();
			return measure({ document: measuredDocument({ objects: now.objects, frameCount: now.frameCount }), ask: "rest", posture, x, z, heading, scale });
		},
		pinRest: args => pinRest(probe.restHeight, args),
		boxPersonFacts: ({ characters, objects, frameCount }) => {
			const facts = new Map();
			for (const fact of measure({ document: measuredDocument({ objects, characters, frameCount }), ask: "people" }).facts) {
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
