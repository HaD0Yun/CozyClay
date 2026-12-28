// Export menu: the output aspect ratio every export writes, chosen without leaving the menu. It is
// the stage's shotAspect (the viewport frame and the shot camera use it too), set through
// stage.setFilmback like the camera toolbar and the shot card, so the picture seen is the one written.
import { useStudioShell } from "./studio-shell-context.js";
import { SHOT_ASPECT_PRESETS } from "../stage-startup-defaults.js";
import { blurmoveRefSize } from "../blurmove-ref.js";
import { ko } from "../locale.js";

export default function ExportAspectChoice({ disabled }) {
	const { shotAspectKey, shotOutput, runStudioAction } = useStudioShell();
	const size = `${shotOutput.width}×${shotOutput.height}`;
	const reference = blurmoveRefSize(shotOutput.width, shotOutput.height);
	return (
		<div className="export-aspect" role="group" data-testid="export-aspect" aria-label={ko("Aspect ratio", "화면 비율", "画面比例")}>
			<span className="export-aspect-head" title={ko(`Video and depth ${size}`, `영상·뎁스 ${size}`, `视频和深度 ${size}`)}>
				{ko("Aspect ratio", "화면 비율", "画面比例")}
				<small data-testid="export-aspect-size">{size}</small>
				<small className="export-reference-size">{reference.width}×{reference.height}</small>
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
