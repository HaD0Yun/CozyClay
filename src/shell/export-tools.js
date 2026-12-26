import { createExportJobs } from "./export-jobs.js";
import { createVideoExports } from "./export-video.js";
import { createPackExports } from "./export-packs.js";
import { createPictureExports } from "./export-pictures.js";

export function exportTools(inputs) {
	const { shotOutput } = inputs;
	function bufferToPng(buffer, output = shotOutput, decorate = null) {
		const canvas = document.createElement("canvas");
		if (output === shotOutput) {
			canvas.width = shotOutput.width;
			canvas.height = shotOutput.height;
		} else {
			canvas.width = output.width;
			canvas.height = output.height;
		}
		const ctx = canvas.getContext("2d");
		const image = ctx.createImageData(output.width, output.height);
		// WebGL reads bottom-up; flip into canvas order.
		for (let row = 0; row < output.height; row += 1) {
			const from = (output.height - 1 - row) * output.width * 4;
			image.data.set(
				buffer.subarray(from, from + output.width * 4),
				row * output.width * 4
			);
		}
		ctx.putImageData(image, 0, 0);
		decorate?.(ctx);
		return canvas.toDataURL("image/png");
	}

	const jobs = createExportJobs(inputs);
	const video = createVideoExports({ ...inputs, ...jobs });
	const packs = createPackExports({ ...inputs, ...jobs, ...video, bufferToPng });
	const pictures = createPictureExports({ ...inputs, ...packs, bufferToPng });
	return { ...jobs, ...video, ...packs, ...pictures, bufferToPng };
}
