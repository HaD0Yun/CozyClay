import { useStudioShell } from "./studio-shell-context.js";
import { ko } from "../locale.js";
import { elementByPath } from "../studio-elements.js";
import { addCameraShot } from "./add-camera-shot.js";
import { addImportedCharacter } from "../character-import.js";

const CHARACTER_BOUNDS = elementByPath("character.position").gizmo;
const characterSpawnX = (count) => Math.min(CHARACTER_BOUNDS.max.x, Math.max(CHARACTER_BOUNDS.min.x, count));

export default function AddSceneEntries({ onDone }) {
	const shell = useStudioShell();
	if (!shell) return null;
	const { characters, appContext, runStudioAction, setToast } = shell;
	return (
		<div className="add-object-group">
			<span className="add-object-heading">{ko("Scene", "장면")}</span>
			{/* A character file of the user's own (.glb, .vrm or .fbx with a skeleton): it plays takes on its own bones. */}
			<label role="menuitem" className="add-object-item" data-add="import-character">
				<input type="file" accept=".glb,.vrm,.fbx,model/gltf-binary" hidden data-import-character
					onChange={(event) => {
						const file = event.target.files?.[0];
						event.target.value = "";
						onDone?.();
						if (file) void addImportedCharacter(appContext, file, characterSpawnX(characters.length));
					}}
				/>
				<span className="add-object-swatch vp-add-swatch-cast" aria-hidden="true" />
				<span>{ko("Import character…", "인물 가져오기…", "导入角色…")}</span>
			</label>
			<button type="button" role="menuitem" className="add-object-item" data-add="camera"
				onClick={() => { addCameraShot({ appContext, runStudioAction, setToast }); onDone?.(); }}
			>
				<span className="add-object-swatch vp-add-swatch-camera" aria-hidden="true" />
				<span>{ko("Camera", "카메라")}</span>
			</button>
		</div>
	);
}
