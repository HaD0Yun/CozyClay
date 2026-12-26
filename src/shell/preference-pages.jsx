import { ko } from "../locale.js";
import ReadonlyHotkeys from "./ReadonlyHotkeys.jsx";
import ExportFolderPreference from "./ExportFolderPreference.jsx";
import {
	LanguageControls,
	PreferenceRow,
	PreferenceSection,
	ToggleControl,
	WorldScaleControls,
} from "./preference-controls.jsx";

export function preferenceSection(section, props) {
	const { autoColor, setAutoColor, gridView, setGridView } = props;

	switch (section) {
		case "Appearance":
			return (
				<>
					<PreferenceSection title={ko("Display", "표시")}>
						<PreferenceRow title={ko("Language", "언어")} description={ko("Choose the labels used throughout the editor.", "에디터에서 사용할 언어를 선택하세요.")}>
							<LanguageControls />
						</PreferenceRow>
					</PreferenceSection>
					<PreferenceSection title={ko("Editor", "에디터")}>
						<PreferenceRow title={ko("Auto colour", "자동 색")} description={ko("Give scene objects stable display colours.", "씬 오브젝트에 고정된 표시 색을 사용해요.")}>
							<ToggleControl pressed={autoColor} onChange={setAutoColor} label={ko("Auto colour", "자동 색")} testid="preferences-auto-color" />
						</PreferenceRow>
					</PreferenceSection>
				</>
			);
		case "Viewport":
			return (
				<PreferenceSection>
					<PreferenceRow title={ko("Reference grid", "기준 그리드")} description={ko("Show a grid at floor height in the editor. Without it you see the floor the scene has.", "편집기에서 바닥 높이에 그리드를 보여 줘요. 끄면 씬에 있는 바닥만 보여요.", "在编辑器中按地面高度显示网格。关闭后只显示场景自带的地面。")}>
						<ToggleControl pressed={gridView} onChange={setGridView} label={ko("Reference grid", "기준 그리드")} testid="preferences-grid" />
					</PreferenceRow>
					<PreferenceRow
						title={ko("World scale", "월드 크기", "世界尺寸")}
						description={ko("Large lets a scene hold an exterior at full size: 3 km of floor, a 600 m crane and a 6 km lens. Switching reloads the editor.", "대형은 실외 세트를 실제 크기로 담아요: 바닥 3 km, 크레인 600 m, 렌즈 6 km. 바꾸면 에디터를 다시 불러와요.", "大型可让场景以真实尺寸容纳室外布景：3 km 地面、600 m 摇臂和 6 km 镜头。切换后会重新加载编辑器。")}
					>
						<WorldScaleControls />
					</PreferenceRow>
				</PreferenceSection>
			);
		case "Export":
			return (
				<PreferenceSection>
					<ExportFolderPreference />
				</PreferenceSection>
			);
		case "Hotkeys":
			return (
				<PreferenceSection>
					<p className="v2-preferences__section-note">{ko("Shortcuts are read-only.", "단축키는 변경할 수 없어요.", "快捷键不可更改。")}</p>
					<ReadonlyHotkeys preferences />
				</PreferenceSection>
			);
		default:
			return null;
	}
}
