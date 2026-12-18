import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { NEW_CHARACTER_MODEL, isProxyFigure, takesCharacterLook } from "../scenes.js";
import { isSlab, SLAB_LOOK } from "../scene-form.js";
import { FIGURE_LABEL } from "../character-name.js";
import { useBus } from '../app-context.js';
import { isImportedCharacter } from "../character-rig.js";
import ImportedRigPanel from "./ImportedRigPanel.jsx";

// The form a rig figure is drawn in (src/scene-form.js): Human (the launch look) or Box (one cuboid over its solved body).
// Raise (Box -> Human) and lower (Human -> Box) are one character.update of its look, undoable and saved; the take stays.
const FORMS = [
	{ look: null, label: () => ko("Human", "사람", "人形") },
	{ look: SLAB_LOOK, label: () => ko("Box", "박스", "方块") },
];
function CharacterFormPanel({ isCharacterSelection, activeChar, run }) {
	const current = isSlab(activeChar) ? SLAB_LOOK : null;
	return (
<Foldout hidden={!isCharacterSelection} defaultOpen title={ko("Form", "형태", "形态")}>
					<p className="inspector-hint">{ko("How this character is drawn. Its motion stays as it is.", "이 인물을 그리는 방식이에요. 모션은 그대로 둡니다.", "这个人物的画法。动作保持不变。")}</p>
					<div style={{ display: "flex", gap: 6 }} role="group" aria-label={ko("Form", "형태", "形态")} data-character-form={current ?? "human"}>
						{FORMS.map(({ look, label }) => (
							<button
								key={look ?? "human"}
								type="button"
								className={"btn" + (current === look ? " primary" : "")}
								aria-pressed={current === look}
								data-character-look={look ?? "human"}
								onClick={() => current !== look && run('character.update', { characterId: activeChar.id, patch: { look } })}
							>
								{label()}
							</button>
						))}
					</div>
				</Foldout>
	);
}

// Every new character is the rig figure (the X Bot skeleton, drawn in the Studio's figure look), so an X Bot row has
// no rig to pick, only its form. A Y Bot row from an older project gets one button that changes it to that figure.
export default function RigPanel({ isCharacterSelection, activeChar }) {
	const { run } = useBus();
	if (isProxyFigure(activeChar)) return null;
	if (isImportedCharacter(activeChar)) return <ImportedRigPanel isCharacterSelection={isCharacterSelection} activeChar={activeChar} />;
	if (takesCharacterLook(activeChar)) return <CharacterFormPanel isCharacterSelection={isCharacterSelection} activeChar={activeChar} run={run} />;
	if (activeChar.model === NEW_CHARACTER_MODEL) return null;
	return (
<Foldout hidden={!isCharacterSelection} defaultOpen={false} title={ko("Rig", "리그")}>
					<button
						type="button"
						className="btn full"
						data-rig-change={NEW_CHARACTER_MODEL}
						onClick={() => run('character.update', { characterId: activeChar.id, patch: { model: NEW_CHARACTER_MODEL } })}
					>
						{ko(`Change to ${FIGURE_LABEL.toLowerCase()}`, `${FIGURE_LABEL}으로 바꾸기`, `改为${FIGURE_LABEL}`)}
					</button>
				</Foldout>
	);
}
