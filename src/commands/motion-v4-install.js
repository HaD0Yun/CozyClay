// motion.v4.install: the editor action the track store commits a raw track through. The kernel decodes the encoded raw
// track, checks it fits the character, bakes the take v3 the editor plays for the character's placement and gives it
// back (src/kernel/raw-track.js installRawTake: cc-viewport raw_track.rs); this module installs it on the motion owner
// like motion.compile does. The encoded track stays at take.spec.raw, so a save keeps it (take-source.js copies the
// spec) and a reload rebuilds it (the kernel's compileRawTakeSource).
// A track is of a body of one size (its scale: a share of the skeleton's own body, 1 unless it says another): it
// installs on a character that stands that large, its scale times its look's body (src/lowvis/studio/figure.js).
// lowvis (optional): the motion writer's scene and spec the track was compiled from ({ name, scene, spec }), kept in the
// take's spec, so they are saved, reloaded, duplicated and undone with the take that plays them.
// agentHidden: the old engine's action index and inspect leave it out, so its prompt does not change.
// A command module in the shape src/commands/index.js loads: declarations and register(registry, ports).
import { fail, characterOf } from "./shared.js";
import { installRawTake } from "../kernel/raw-track.js";
import { characterName } from "../character-name.js";
import { bodyScale } from "../lowvis/studio/figure.js";

export const declarations = Object.freeze([
	{ id: "motion.v4.install", label: "Install raw take", description: "Install a raw per-bone take (v4 engine).",
		kind: "mutation", undoDomain: "motion", agentHidden: true, timeoutMs: 60000,
		input: { type: "object", additionalProperties: false, required: ["characterId", "raw"],
			properties: { characterId: { type: "string", minLength: 1 }, raw: { type: "object", properties: {}, required: [], additionalProperties: true },
				label: { type: "string", maxLength: 80 }, lowvis: { type: "object", properties: {}, required: [], additionalProperties: true } } } },
]);

export function register(registry, ports) {
	const owner = () => ports.storeDomain("motion");
	const mounted = () => Boolean(ports.storeDomain?.("motion")) || "The motion owner is not mounted.";
	registry.register({ ...declarations[0], available: mounted, target: args => args.characterId, run({ characterId, raw, label, lowvis }) {
		const character = characterOf(ports, characterId);
		const answer = installRawTake({ raw, character, name: characterName(character), bodyScale: bodyScale(character), lookBody: bodyScale({ model: character.model }), label, lowvis });
		if (answer.refused) fail(answer.refused.code, answer.refused.message);
		const { take } = answer;
		owner().replace(characterId, take);
		return { affectedIds: [characterId], summary: `Installed raw take: ${take.frames} frames.`, output: { frames: take.frames } };
	} });
}
