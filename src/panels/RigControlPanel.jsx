import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { HIERARCHY_INSPECTOR_TITLES } from "../stage-labels-ko.js";
import { useStudioShell } from "../shell/studio-shell-context.js";
import FingerPanel from "./FingerPanel.jsx";
import "./pose.css";

export default function RigControlPanel({
 isRigSelection, rigSelection, ikChains, ikFocus, footSnap, bodyContact, ikMode, poseObjectOpacity = 0.2, setPoseObjectOpacity,
 motion, ikEditTool, figure, onResetPose, fingerPanel = null,
}) {
 const shell = useStudioShell();
 const floorContact = bodyContact ?? shell?.bodyContact ?? true;
 const hold = (on, set, testid, label) => <button type="button" className="pose-hold" aria-pressed={on} aria-label={label} data-testid={testid} onClick={() => set?.(value => !value)}>{on ? ko("On", "켜짐", "开") : ko("Off", "꺼짐", "关")}</button>;
 return <Foldout hidden={!isRigSelection} title={ko("Pose", "포즈")}>
  <div className="pose-details" data-testid="pose-details">
   <section className="pose-section">
    <h4>{ko("Pose", "포즈")}</h4>
    <div className="pose-row"><span>{ko("Foot lock", "발 고정")}</span>{hold(footSnap, shell?.setFootSnap, "details-foot-snap", ko("Foot lock", "발 고정"))}</div>
    <div className="pose-row"><span>{ko("Body contact", "바닥 접촉", "身体接触")}</span>{ikChains ? hold(floorContact, shell?.setBodyContact, "details-contact", ko("Body contact", "바닥 접촉", "身体接触")) : <b>{ko("Unavailable", "사용 불가")}</b>}</div>
    <div className="pose-row"><span>{ko("Influence", "영향")}</span><b>{ikFocus ? HIERARCHY_INSPECTOR_TITLES["rig." + ikFocus.replace("UpLeg", "Leg")] : ko("All", "전체", "全部")}</b></div>
    {setPoseObjectOpacity && <div className="pose-row pose-object-opacity">
     <span>{ko("Object opacity", "오브젝트 투명도")}</span>
     <input type="range" min={0} max={100} step={5} value={Math.round(poseObjectOpacity * 100)}
      data-testid="pose-object-opacity" aria-label={ko("Scene object opacity while posing", "포즈 편집 중 오브젝트 불투명도")}
      onChange={(event) => setPoseObjectOpacity(Number(event.target.value) / 100)} />
     <b>{Math.round(poseObjectOpacity * 100)}%</b>
    </div>}
    {onResetPose && <div className="pose-actions">
     <button type="button" className="btn" data-testid="pose-reset-default" onClick={onResetPose}
      title={motion || figure ? ko("Remove every IK edit; the motion plays as it was", "IK 수정을 모두 지워요. 모션은 원래대로 재생돼요") : ko("Back to the default pose", "기본 포즈로 되돌려요")}>
      {motion || figure ? ko("Clear pose edits", "포즈 수정 지우기") : ko("Reset to default pose", "기본 포즈로")}
     </button>
    </div>}
    {!figure && <p className="inspector-hint">{rigSelection && rigSelection.token !== "rig" ? ko(`${HIERARCHY_INSPECTOR_TITLES[rigSelection.token]} is the active control group.`, `${HIERARCHY_INSPECTOR_TITLES[rigSelection.token]}이(가) 활성 컨트롤 그룹이에요.`, `${HIERARCHY_INSPECTOR_TITLES[rigSelection.token]} 是当前控制组。`) : ko("Select a body group to pose it in the viewport.", "몸 부위 그룹을 선택하면 뷰포트에서 포즈를 잡을 수 있어요.")}</p>}
   </section>
   {ikMode && <section className="pose-section" data-testid="pose-active-tool">
    <h4>{ko("Active tool", "활성 도구")} · IK</h4>
    {(ikEditTool === "ik" && <p className="inspector-hint">{ko("Grab a hand, foot, elbow or knee handle in the viewport.", "뷰포트에서 손·발·팔꿈치·무릎 핸들을 잡으세요.")}</p>)}
   </section>}
   {ikMode && ikEditTool === "ik" && fingerPanel && <FingerPanel {...fingerPanel} />}
  </div>
 </Foldout>;
}
