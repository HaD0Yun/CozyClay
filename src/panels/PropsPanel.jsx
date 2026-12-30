import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { ASSET_IMAGE_TYPES } from "../scene-assets.js";
import { sceneObjectNameDisplayKo, sceneRendererLabelKo } from "../stage-labels-ko.js";
import { isCodeObject } from "../shell/details-selection.js";

export default function PropsPanel({
	selectedHierarchyId, inspectorDrop, cutoutInputRef, meshInputRef, importCutout,
	importMesh, sceneObjects, selectHierarchy,
}) {
	return (
<Foldout hidden={selectedHierarchyId !== "props"}>
					<div className="props-drop v2-details-props" data-drop={inspectorDrop.over ? "over" : "target"} {...inspectorDrop.handlers}>
					<p className="inspector-hint v2-details-hint">{ko("Everything you add to the set lives here. Pick one to edit it, or click it in the shot view. Drop a picture anywhere here — or on the shot view — to stand it up as a cutout. You can also drop a .glb, .obj or .fbx to import a 3D object.", "장면에 놓인 물건이 모두 여기 모입니다. 하나를 고르면 편집할 수 있습니다. 사진이나 .glb, .obj, .fbx 파일을 여기나 화면에 끌어다 놓으면 장면에 들어갑니다.")}</p>
					<button
						type="button"
						className="btn ghost full"
						onClick={() => cutoutInputRef.current?.click()}
						title={ko("A photo of the real thing, standing in the set as a card", "사진을 얇은 판으로 세워 장면에 놓습니다")}
					>
						{ko("Import image as cutout", "사진을 판으로 세우기")}
					</button>
					<button
						type="button"
						className="btn ghost full"
						onClick={() => meshInputRef.current?.click()}
						title={ko("A GLB, OBJ or FBX model standing in the set", "GLB, OBJ 또는 FBX 모델을 세트에 배치합니다")}
					>
						{ko("Import 3D object", "3D 오브젝트 가져오기")}
					</button>
					<input
						ref={cutoutInputRef}
						type="file"
						hidden
						accept={ASSET_IMAGE_TYPES.join(",")}
						onChange={(event) => {
							const [file] = event.target.files ?? [];
							// Cleared before the await: picking the same file twice in a
							// row has to fire change twice, and it will not if the input
							// still holds it.
							event.target.value = "";
							if (file) importCutout(file);
						}}
					/>
					<input
						ref={meshInputRef}
						type="file"
						hidden
						accept=".glb,.obj,.fbx,model/gltf-binary,model/obj,model/fbx"
						onChange={(event) => {
							const [file] = event.target.files ?? [];
							// Cleared first, as above, so the same model can be picked again.
							event.target.value = "";
							if (file) importMesh(file);
						}}
					/>
						<div className="inspector-list compact">
							{sceneObjects.map((object) => (
								<button
									type="button"
									key={object.id}
									onClick={() => selectHierarchy(`object:${object.id}`)}
								>
									<span>{sceneObjectNameDisplayKo(object.name)}</span>
								<small>{isCodeObject(object) ? ko("3D object", "3D 오브젝트", "3D 对象") : sceneRendererLabelKo(object.renderer)}</small>
								</button>
							))}
						</div>
					</div>
					</Foldout>
	);
}
