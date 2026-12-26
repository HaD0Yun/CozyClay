import { ko } from "../locale.js";
import { LaneNumber, LaneRow, ShotOptions } from "./CameraTools.jsx";
import ToolLabel from "./ToolLabel.jsx";

/** The head of the timeline while an object is picked: what the camera has there for its rail. */
export function ObjectPathTools({ object: { name, drawing, playing, path, change, toggleDrawing, preview, remove } }) {
	const draw = drawing ? ko("Drawing…", "그리는 중…") : path ? ko("Redraw path", "경로 다시 그리기") : ko("Draw path", "경로 그리기");
	const play = playing ? ko("Stop", "정지") : ko("Preview", "미리보기");
	const flip = (key, label, title) => <button type="button" className={"tl-camera-tool" + (path[key] ? " active" : "")} aria-pressed={!!path[key]} title={title}
		onClick={() => change({ ...path, [key]: !path[key] })}>{label}</button>;
	return (
		<section className="tl-camera-editor" aria-label={ko(`Path controls for ${name}`, `${name} 경로 컨트롤`, `${name} 的路径控制`)}>
			{path && <button type="button" className={"tl-camera-tool" + (playing ? " active" : "")} title={`${play} · ${name}`} onClick={preview}>
				<ToolLabel icon={playing ? "stop" : "preview"}>{play}</ToolLabel>
			</button>}
			<button type="button" data-testid="scene-path-action" className={"tl-camera-tool tl-rail-draw" + (drawing ? " active" : "")}
				aria-pressed={drawing} title={`${draw} · ${name}`} aria-label={draw} onClick={toggleDrawing}>
				<ToolLabel icon={drawing ? "cancel" : "path"}>{drawing ? draw : ko("Draw path", "경로 그리기")}</ToolLabel>
			</button>
			{path && <ShotOptions key={name} className="tl-camera-advanced path-options" testId="scene-path-options" name={ko("Path settings", "경로 설정", "路径设置")}>
				<button type="button" className="tl-camera-tool danger" title={ko("Delete this route; the object stands still again", "경로를 지웁니다. 오브젝트는 다시 제자리에 섭니다")}
					onClick={(event) => { event.currentTarget.closest("[popover]")?.hidePopover(); remove(); }}>{ko("Delete path", "경로 삭제")}</button>
				{flip("faceTravel", ko("Faces travel", "진행 방향 봄"), ko("Turn to face the direction of travel", "진행 방향을 바라보게 합니다"))}
				{flip("extend", ko("Keep going", "계속 가기"), ko("Keep going in the last direction after the route ends", "경로가 끝나도 마지막 방향으로 계속 갑니다"))}
				{flip("loop", ko("Loop", "반복"), ko("Start again when the path ends", "경로가 끝나면 처음부터 다시 갑니다", "路径结束后重新开始"))}
			</ShotOptions>}
		</section>
	);
}

/** The names and numbers beside its two curves, in the place of the camera's. */
export function ObjectRideRows({ ride }) {
	return <>
		<LaneRow lane="Height" name={ko("Height", "높이", "高度")} of="object">
			{ride.removePoint && <button type="button" className="tl-lane-action" data-testid="path-point-remove" onClick={ride.removePoint}
				title={ko("Remove this point", "이 점 삭제", "删除此点")}><ToolLabel icon="minus">{ko("Remove this point", "이 점 삭제", "删除此点")}</ToolLabel></button>}
			<LaneNumber value={ride.height} digits={2} unit="m" min={0} max={60} testId="path-height" onChange={ride.setHeight}
				title={ride.picked ? ko("Height of this point", "이 점의 높이", "此点的高度") : ko("Height of the object here; changing it lifts the whole path", "지금 물체의 높이. 바꾸면 경로 전체가 함께 올라가요", "此处物体的高度；更改会抬升整条路径")} />
		</LaneRow>
		<LaneRow lane="Speed" name={ko("Speed", "속도", "速度")} of="object">
			{ride.resetTiming && <button type="button" className="tl-lane-action" data-testid="path-speed-reset" onClick={ride.resetTiming}
				title={ko("Back to constant speed", "등속으로 되돌리기", "恢复匀速")}><ToolLabel icon="reset">{ko("Back to constant speed", "등속으로 되돌리기", "恢复匀速")}</ToolLabel></button>}
			<LaneNumber value={ride.pace.speed} digits={ride.pace.speed < 1 ? 2 : 1} unit="m/s" min={0.1} max={50} testId="path-speed" onChange={ride.setSpeed}
				title={ko("How fast the object goes along the whole path. Faster arrives earlier and stays there; slower takes up to the whole film.", "물체가 경로 전체를 가는 속도예요. 올리면 더 빨리 도착해서 멈춰 있고, 내리면 필름 끝까지 천천히 가요.", "物体走完整条路径的速度。调高会更早到达并停住，调低则最多用满整个影片。")} />
		</LaneRow>
	</>;
}
