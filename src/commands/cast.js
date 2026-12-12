// Cast commands: a named character's root waypoints and IK key layer. They
// name their character explicitly, so they run the same way whichever
// character is active and whatever mode the editor is in.
import { studioActionDeclaration } from "../studio-actions.js";
import { characterOf, fail, changedIds, checkPoseBones } from "./shared.js";
import { elementSetSchema, registerElementSet } from './elements.js';
import './elements/character.js';
import { createCharacterEntry, NEW_CHARACTER_MODEL, POSTURES, PROXY_FIGURE_MODEL, isProxyFigure } from '../scenes.js';
import { importedRigOf, isImportedModel } from '../character-rig.js';
import { KIND_FIXED_REFUSAL } from '../character-kind.js';
import { track } from '../analytics.js';
import { createStableItemId } from '../stable-items.js';
import { STUDIO_TOOL_SCHEMAS, StudioSchemas } from '../studio-agent-protocol.js';
import { characterName } from '../character-name.js';
import { normalizeCharacterOps } from '../agent-arg-shapes.js';
import { SLAB_LOOK, isSlab, lookForForm, normalizeSceneForm } from '../scene-form.js';

// Box previs (src/scene-form.js): the user raises a box person to the human form in the Studio; an edit from any other
// origin may keep a box person a box or lower a human to one, and a new character in a box project is a box person.
export const BOX_RAISE_REFUSAL = Object.freeze({
	en: `A box person (look "${SLAB_LOOK}") is raised to the human form by the user in the Studio (the Form control in the character's Inspector), not by the agent, and stays the rig figure ${NEW_CHARACTER_MODEL} with look "${SLAB_LOOK}" under any other edit. In a box project a new character is a box person: model ${NEW_CHARACTER_MODEL} (or left out), look "${SLAB_LOOK}" or left out.`,
	ko: `박스 인물(look "${SLAB_LOOK}")을 사람 모습으로 올리는 일은 사용자가 Studio(인물 Inspector의 형태 버튼)에서 합니다. 에이전트는 할 수 없습니다. 다른 편집에서도 look "${SLAB_LOOK}"인 리그 인물 ${NEW_CHARACTER_MODEL}로 남습니다. 박스 프로젝트의 새 인물은 박스 인물입니다. model은 ${NEW_CHARACTER_MODEL}(또는 생략), look은 "${SLAB_LOOK}"(또는 생략)으로 보내세요.`,
	zh: `方块人物（look "${SLAB_LOOK}"）只能由用户在 Studio（角色检查器中的形态按钮）中提升为人形，代理不能这样做；其他编辑中它仍是 look "${SLAB_LOOK}" 的绑定人物 ${NEW_CHARACTER_MODEL}。方块项目中的新角色是方块人物：model 为 ${NEW_CHARACTER_MODEL}（或省略），look 为 "${SLAB_LOOK}"（或省略）。`,
});

const id = StudioSchemas.TargetGuard.properties.targetId;
const input = (properties, required = Object.keys(properties)) => ({ type: 'object', properties, required, additionalProperties: false });
const record = { type: 'object', properties: {}, additionalProperties: true };
// look: "slab" draws the character as one box over its body (a box person); null draws the launch look.
const look = { oneOf: [{ type: 'string', enum: [SLAB_LOOK] }, { type: 'null' }], description: `"${SLAB_LOOK}": drawn as one box over the whole body, which the motion tool still moves; null: the launch look. Left out of a new character, the project's form decides (box project: "${SLAB_LOOK}"). Only the user raises a "${SLAB_LOOK}" character to the launch look.` };
// A capsule figure is cast by model id; its posture is the one body choice it
// has. A patched posture outside POSTURES normalizes to "stand" (createCharacterEntry).
const newCharacter = { ...record, properties: { model: { type: 'string', description: `${NEW_CHARACTER_MODEL} (the default), ${PROXY_FIGURE_MODEL} or the model id of a rig imported into this scene. A new rig character is of model ${NEW_CHARACTER_MODEL}, drawn in the figure look the Studio was started with: y-bot-tpose is given ${NEW_CHARACTER_MODEL}.` }, posture: { type: 'string', enum: [...POSTURES] }, look,
	x: { type: 'number', description: 'floor position, metres (position { x, z } is read the same)' }, z: { type: 'number' }, rot: { type: 'number', description: 'yaw, degrees (yawDeg too)' } }, required: [] };
const characterPatch = { ...record, properties: { posture: { type: 'string', description: `One of ${POSTURES.join(', ')}; anything else stands.` }, look }, required: [] };
const mutation = (id, label, schema, exposure = 'open') => ({ id, label, description: label, kind: 'mutation', undoDomain: 'cast', input: schema, exposure });

const semantic = [
	mutation('character.set', 'Set character fields', elementSetSchema('character')),
	{ ...mutation('character.add', 'Add character', input({ character: newCharacter })), description: `Add character. A new rig character is of model ${NEW_CHARACTER_MODEL}, drawn in the figure look the Studio was started with.` },
	mutation('character.remove', 'Remove character', input({ characterId: id })),
	mutation('character.update', 'Update character', input({ characterId: id, patch: characterPatch })),
	studioActionDeclaration('character.move'),
	mutation('character.setPose', 'Set character pose', input({ characterId: id, pose: { oneOf: [id, record, { type: 'null' }] }, clearMotion: { type: 'boolean' } }, ['characterId', 'pose'])),
	
	mutation('characters.arrange', 'Arrange characters', STUDIO_TOOL_SCHEMAS.arrange_characters),
	// An empty cast is a legal stage (character.remove may empty it too); the UI replaces the cast with [] when the
	// last character goes or an empty scene loads, and a minItems refusal there was thrown uncaught (#1040).
	mutation('cast.replace', 'Replace cast', input({ characters: { type: 'array', items: record } }), 'ui-only'),
	mutation('cast.setLayer', 'Set character layer', input({ characterId: id, layer: record }), 'ui-only'),
];
// "Apply as walk" on a route sketch chip (workflow/ContextChips.jsx): the character's whole root path in one
// undo entry, written through the waypoint actions below (each pin is a nested character.addWaypoint).
const walkPin = input({ frame: { type: 'integer', minimum: 1 }, x: { type: 'number' }, z: { type: 'number' } });
const applyWalk = mutation('character.applyWalk', 'Apply route as walk', input({ characterId: id, pins: { type: 'array', items: walkPin, minItems: 1, maxItems: 32 } }), 'ui-only');
export const declarations = Object.freeze([...semantic, ...["character.addWaypoint", "character.moveWaypoint", "character.removeWaypoint", "character.clearWaypoints"].map(studioActionDeclaration), applyWalk]);

export function register(registry, ports) {
	const owner = () => ports.storeDomain('cast');
	const mounted = () => Boolean(ports.storeDomain?.('cast')) || 'The cast document owner is not mounted.';
	const character = characterId => owner().read().find(row => row.id === characterId) ?? fail('STALE_TARGET', `Character ${characterId} is not in this scene.`);
	// Every pose path names only POSE_BONES joints: a pose sent whole, one chosen from the library by id,
	// and every library entry written (#773).
	const pose = value => {
		const resolved = typeof value === 'string' ? owner().poses().find(row => row.id === value) ?? fail('STALE_TARGET', `Pose ${value} is not in the library.`) : value;
		checkPoseBones(resolved?.bones);
		return resolved;
	};
	const patch = (characterId, update) => { character(characterId); owner().update(characterId, update); };
	const sceneForm = () => normalizeSceneForm(ports.storeDomain?.('scenes')?.metadata?.()?.form);
	const outsideUi = context => Boolean(context?.origin) && context.origin !== 'ui';
	// A change to a character (a patch, or character.set): from outside the UI it never turns a box person into one that
	// is not drawn as a box, whichever field does it (look null, or a model that takes no look, such as y-bot-tpose).
	const lookChange = (characterId, update, context) => {
		if (!outsideUi(context) || !update || typeof update !== 'object') return;
		const current = owner().read().find(row => row.id === characterId);
		if (isSlab(current) && !isSlab(createCharacterEntry({ ...current, ...update }))) fail('INVALID_ARGUMENT', BOX_RAISE_REFUSAL.en);
	};
	// A character groups under a scene object that stands in the world. An
	// object a character carries is refused: it rides a bone, not a route.
	const groupParent = value => {
		if (value === null || value === undefined) return;
		const object = ports.state().objects.find(row => row.id === value) ?? fail('STALE_TARGET', `Object ${value} is not in this scene.`);
		if (object.attach) fail('INVALID_ARGUMENT', 'A character cannot be grouped under an object that a character carries.');
	};
	const methods = {
		'character.add': ({ character: sent }, context) => {
			// position { x, z } and yawDeg were dropped without a word and the character stood at the origin (agent runs, 2026-10-30)
			const { position, yawDeg, ...value } = sent;
			if (position && typeof position === 'object') { if (Number.isFinite(position.x) && value.x === undefined) value.x = position.x; if (Number.isFinite(position.z) && value.z === undefined) value.z = position.z; }
			if (Number.isFinite(yawDeg) && value.rot === undefined) value.rot = yawDeg;
			// A new rig character is of NEW_CHARACTER_MODEL (the rig figure): without a model, or asking for the old Y Bot body.
			// Y Bot rows still load (CHARACTER_KIND_IDS); an imported rig id takes its rig from a cast member that has it.
			const model = !value.model || value.model === 'y-bot-tpose' ? NEW_CHARACTER_MODEL : value.model;
			// The project's form gives a new character its look unless the add names one.
			if (!Object.hasOwn(value, 'look')) value.look = lookForForm(sceneForm());
			const imported = isImportedModel(model) ? importedRigOf(owner().read().find(row => row.model === model)) : null;
			if (model !== NEW_CHARACTER_MODEL && model !== PROXY_FIGURE_MODEL && !imported) fail('INVALID_ARGUMENT', `A new character's model is ${NEW_CHARACTER_MODEL}, ${PROXY_FIGURE_MODEL} or the model id of a rig imported into this scene; ${model} is none of these.`);
			const row = createCharacterEntry({ ...value, ...imported, model, id: value.id ?? createStableItemId('character') }, owner().read().length);
			// In a box project a character added from outside the UI is a box person (or a capsule figure, which has no
			// human body to show): not a look null, not an imported rig, which is drawn in its own mesh.
			if (sceneForm() === 'box' && outsideUi(context) && !isSlab(row) && !isProxyFigure(row)) fail('INVALID_ARGUMENT', BOX_RAISE_REFUSAL.en);
			if (owner().read().some(entry => entry.id === row.id)) fail('INVALID_ARGUMENT', 'Character id already exists.');
			owner().write(rows => [...rows, row]);
		},
		// An empty stage is legal: a new project starts on one.
		'character.remove': ({ characterId }) => { character(characterId); owner().write(rows => rows.filter(row => row.id !== characterId)); },
		'character.update': ({ characterId, patch: value }, context) => {
			// Rig <-> capsule figure is a different kind of cast member; rig-to-rig model swaps stay.
			if (Object.hasOwn(value, 'model') && (value.model === PROXY_FIGURE_MODEL) !== isProxyFigure(character(characterId))) fail('INVALID_ARGUMENT', KIND_FIXED_REFUSAL.en);
			if (Object.hasOwn(value, 'parent')) groupParent(value.parent);
			lookChange(characterId, value, context);
			patch(characterId, value);
		},
		'character.move': ({ characterId, ...value }) => patch(characterId, value),
		'character.setPose': ({ characterId, pose: value, clearMotion }) => { character(characterId); owner().applyPose(characterId, pose(value), clearMotion); },
		
		'cast.replace': ({ characters }) => owner().write(characters),

		'cast.setLayer': ({ characterId, layer }) => patch(characterId, { layer: { ...character(characterId).layer, ...layer } }),
	};
	registerElementSet({ register(entry) {
		registry.register({ ...entry, available: mounted, run(args, context) {
			// A pose id selects a complete library entry, not a deep bone patch.
			const ops = args.ops ?? [args];
			for (const op of ops) lookChange(op.id, op.set, context);
			for (const op of ops) if (Object.hasOwn(op.set, 'parent')) groupParent(op.set.parent);
			const poses = ops.filter(op => Object.hasOwn(op.set, 'pose')).map(op => ({ id: op.id, value: pose(op.set.pose) }));
			const fields = ops.map(({ id, set: { pose: _pose, ...set } }) => ({ id, set }));
			const result = entry.run(args.ops ? { ops: fields } : fields[0]);
			for (const selected of poses) owner().applyPose(selected.id, selected.value, false);
			return result;
		} });
	} }, ports, semantic[0]);
	for (const declaration of semantic.slice(1)) registry.register({ ...declaration, ...(declaration.id === 'characters.arrange' ? { normalizeArgs: normalizeCharacterOps } : {}), available: mounted, run(args, context) {
		if (declaration.id === 'characters.arrange') { const plan = owner().arrange(args); return { affectedIds: plan.affectedIds, summary: 'Arranged characters.', checks: plan.checks, warnings: plan.warnings }; }
		const before = owner().read();
		methods[declaration.id](args, context);
		// The Assets tile and the MCP live path report themselves; this is the agent and
		// any other non-UI bus caller adding a capsule figure.
		if (declaration.id === 'character.add' && context?.origin && context.origin !== 'ui' && isProxyFigure(owner().read().find(row => !before.some(prior => prior.id === row.id)))) track('cast:proxy_added', { surface: 'agent' });
		const changed = changedIds(before, owner().read());
		return { affectedIds: changed.length ? changed : [args.characterId ?? ports.state().activeSceneId], summary: declaration.label };
	} });
	if (ports.storeDomain?.('cast')) registry.registerToolAlias('arrange_characters', 'characters.arrange');
	const castAction = (id, run) => registry.register({ ...studioActionDeclaration(id),
		available: state => state.characters.length > 0 || "There are no characters in this scene; add one with arrange_characters.",
		run: args => {
			const character = characterOf(ports, args.characterId);
			return { affectedIds: [character.id], summary: run(args, characterName(character)) };
		} });
	const pin = waypoint => `frame ${waypoint.frame} (x ${waypoint.x}, z ${waypoint.z}${Number.isFinite(waypoint.y) && waypoint.y ? `, y ${waypoint.y}` : ""}${waypoint.posture ? `, ${waypoint.posture} from then on` : ""}${Number.isFinite(waypoint.heading) ? `, facing ${waypoint.heading} deg` : ""})`;
	const warned = warnings => warnings.length ? `; ${warnings.length === 1 ? "warning" : "warnings"}: ${warnings.join("; ")}` : "";
	castAction("character.addWaypoint", ({ characterId, position, frame, posture, y, heading }, name) => {
		const { waypoint, index, warnings } = ports.addCharacterWaypoint(characterId, position, frame ?? null, posture ?? null, Number.isFinite(y) ? y : null, Number.isFinite(heading) ? heading : null);
		ports.setWaypointMode(true);
		return `Added ${name}'s root waypoint ${index + 1} at ${pin(waypoint)}${warned(warnings)}.`;
	});
	castAction("character.moveWaypoint", ({ characterId, frame, position }, name) => {
		const { waypoint, warnings } = ports.moveCharacterWaypoint(characterId, frame, position);
		ports.setWaypointMode(true);
		return `Moved ${name}'s root waypoint to ${pin(waypoint)}${warned(warnings)}.`;
	});
	castAction("character.removeWaypoint", ({ characterId, frame }, name) => {
		ports.removeCharacterWaypoint(characterId, frame);
		return `Removed ${name}'s root waypoint at frame ${frame}.`;
	});
	castAction("character.clearWaypoints", ({ characterId }, name) => {
		const count = ports.clearCharacterWaypoints(characterId);
		return count ? `Cleared ${name}'s root path (${count} waypoint${count === 1 ? "" : "s"}).` : `${name} has no root waypoints; nothing changed.`;
	});
	registry.register({ ...applyWalk, available: mounted, run({ characterId, pins }, context) {
		context.run("character.clearWaypoints", { characterId });
		for (const pin of pins) context.run("character.addWaypoint", { characterId, position: { x: pin.x, z: pin.z }, frame: pin.frame });
		return { affectedIds: [characterId], summary: `Walked the sketched route: ${pins.length} root waypoint${pins.length === 1 ? "" : "s"} to frame ${pins.at(-1).frame}.` };
	} });
}
