import { ko } from "../locale.js";
import { useStageTransaction } from "../domains/panel-transactions.js";
import Foldout from "./Foldout.jsx";
import { Field } from "../ui.jsx";
import ReferenceImageField from "./ReferenceImageField.jsx";

export default function EnvironmentPanel(props) {
	const { run, begin, commit } = useStageTransaction();
	return (
<Foldout hidden={props.selectedHierarchyId !== "environment"} title={ko("Environment", "환경")}>
						<label className="check details-toggle-row">
							<span>{ko("I have an environment sheet", "환경 시트가 있어요")}</span>
							<input type="checkbox" checked={props.hasEnvSheet} onChange={(event) => run("stage.setEnvironment", { hasEnvSheet: event.target.checked })} />
						</label>
						{!props.hasEnvSheet && (
						<Field label={ko("Environment description", "환경 설명")}>
								<input type="text" value={props.environment} placeholder={ko("Describe the location", "어떤 장소인지 적어 주세요", "描述这个地点")} onChange={(event) => run("run.update", { txId: begin("stage.setEnvironment"), args: { environment: event.target.value } })} onBlur={commit} />
							</Field>
						)}
					<Field label={ko("Look / style", "룩 / 스타일")}>
							<input type="text" value={props.style} placeholder={ko("Describe the look and lighting", "룩과 조명을 적어 주세요", "描述画面风格和光线")} onChange={(event) => run("run.update", { txId: begin("stage.setStyle"), args: { style: event.target.value } })} onBlur={commit} />
						</Field>
						<ReferenceImageField
							label={ko("Environment reference", "환경 참고 이미지")}
							hint={ko(
								"A picture of this location. Saved with the scene; an agent sees it is set in scene_status and can read it on request with scene_capture.",
								"이 장소의 사진입니다. 장면과 함께 저장되며, 에이전트가 scene_status에서 설정 여부를 확인하고 필요할 때 scene_capture로 읽어 갑니다.",
							)}
							value={props.environmentImage}
							alt={ko("Environment reference", "환경 참고 이미지")}
							inputProps={{ "data-environment-image-input": "" }}
							onPick={(dataUrl) => {
								run("stage.setEnvironment", { environmentImage: dataUrl });
								props.setToast(ko("Environment reference set", "환경 참고 이미지를 설정했어요"));
							}}
							onClear={() => run("stage.setEnvironment", { environmentImage: null })}
						/>
					</Foldout>
	);
}
