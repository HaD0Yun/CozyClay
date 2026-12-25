import { useStudioShell } from "../shell/studio-shell-context.js";
import { ko } from "../locale.js";

/** Why an object is not drawn at the position its fields show. */
export default function MovedObjectHint({ object }) {
	const { source } = useStudioShell();
	const moved = source?.instances.movedByCode(object.id);
	if (!object.path && !moved) return null;
	return <p className="inspector-hint" data-field="position-moved">{object.path && moved
		? ko("The scene's code moves it too: its path is added to that movement.", "씬 코드도 이 물건을 움직여요. 경로는 그 움직임에 더해져요.", "场景代码也在移动它：路径会叠加到该移动上。")
		: object.path
		? ko("It travels on its path. This is where it stands without one.", "경로를 따라 움직여요. 이 값은 경로가 없을 때의 자리예요.", "它沿路径移动。此处为没有路径时的位置。")
		: ko("The scene's code moves it. A change here is added on every frame.", "씬 코드가 움직이는 물건이에요. 여기서 바꾼 만큼 모든 프레임에 더해져요.", "场景代码在移动它。此处的更改会叠加到每一帧。")}</p>;
}
