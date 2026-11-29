// Export menu: the output aspect ratio every export writes, chosen without leaving the menu. It is
// the stage's shotAspect (the viewport frame and the shot camera use it too), set through
// stage.setFilmback like the camera toolbar and the shot card, so the picture seen is the one written.
import { useStudioShell } from "./studio-shell-context.js";
import { SHOT_ASPECT_PRESETS } from "../stage-startup-defaults.js";
import { exportFrameSizes } from "../export-frame-size.js";
import { ko } from "../locale.js";

export default function ExportAspectChoice({ disabled }) {
	const { shotAspectKey, runStudioAction } = useStudioShell();
	const sizes = exportFrameSizes(shotAspectKey);
	const size = `${sizes.video.width}×${sizes.video.height}`;
	return (
		<div className="export-aspect" role="group" data-testid="export-aspect" aria-label={ko("Aspect ratio", "화면 비율", "画面比例")}>
			<span className="export-aspect-head" title={ko(`Video and depth ${size}, AI video reference ${sizes.aiReference.width}×${sizes.aiReference.height}`,
				`영상·뎁스 ${size}, AI 영상 레퍼런스 ${sizes.aiReference.width}×${sizes.aiReference.height}`, `视频和深度 ${size}，AI 视频参考 ${sizes.aiReference.width}×${sizes.aiReference.height}`)}>
				{ko("Aspect ratio", "화면 비율", "画面比例")}
				<small data-testid="export-aspect-size">{size}</small>
			</span>
			<div className="export-aspect-options">
				{Object.entries(SHOT_ASPECT_PRESETS).map(([key, preset]) => (
					<button
						type="button"
						role="menuitemradio"
						key={key}
						data-aspect={key}
						aria-checked={key === shotAspectKey}
						disabled={disabled}
						title={preset.title ?? `${preset.width}×${preset.height}`}
						onClick={() => runStudioAction("stage.setFilmback", { shotAspect: key })}
					>
						{preset.label.replace(/^(\d+\.\d+):1$/, "$1")}
					</button>
				))}
			</div>
		</div>
	);
}
