// Measurements for verify_result. A sheet shot through the export camera owns its
// frame selection. The visual passes those frames here before drawing its first tile.
import { framingChecks, placementChecks, sampledFramingChecks } from "./studio-agent-commands.js";
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { sampleContactSheetFrames } from "./studio-contact-sheet.js";

export function verifySpatial(args, { result, s, receipt, scene, ports, measured }) {
	const measure = (check, read) => {
		try {
			result.checks = { ...result.checks, [check]: read() };
		} catch (error) {
			if (!(error instanceof StudioProtocolError)) throw error;
			result.unsupportedReasons[check] = error.message;
		}
	};
	if (measured && args.checks.includes("placement")) {
		if (!measured.length) result.unsupportedReasons.placement = "No target is an object or character in the current scene.";
		else measure("placement", () => placementChecks(measured, scene, { bounds: ports.bounds, takes: s.targets }));
	}
	if (!args.checks.includes("framing")) return;
	const shotSheet = args.visual === "contact_sheet" && !args.views;
	const ranged = args.range !== undefined && !args.rangeWasDefaulted;
	if (!ranged && !(shotSheet && args.targets)) {
		// A receipt with evidence of its own keeps it, even if the scene has since changed.
		if (!measured) return;
		if (!measured.length) result.unsupportedReasons.framing = "No target is an object or character in the current scene.";
		else measure("framing", () => framingChecks(measured, scene, ports));
		return;
	}
	if (args.range?.endFrameExclusive > s.frameCount) throw new StudioProtocolError("INVALID_RANGE", "Framing verification range exceeds the scene timeline.");
	const ids = measured ?? receipt.affectedIds.filter(id => scene.objects.some(o => o.id === id) || scene.characters.some(c => c.id === id));
	if (!ids.length) {
		result.unsupportedReasons.framing = "No target is available for sampled framing verification.";
		return;
	}
	const sample = frames => measure("framing", () => sampledFramingChecks(ids, scene, ports, frames));
	if (shotSheet) return sample;
	sample(sampleContactSheetFrames(args.range, s.frameCount));
}
