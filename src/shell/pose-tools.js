import { ko } from "../locale.js";

export function poseTools({ ikEditTool, setIkEditTool }) {
	return [
		{ key: "W", id: "ik", name: ko("Pose fix (IK parts)", "포즈 수정 (IK 파츠)"), active: ikEditTool === "ik", pick: () => setIkEditTool("ik") },
	];
}
