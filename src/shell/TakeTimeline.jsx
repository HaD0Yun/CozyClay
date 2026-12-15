import Timeline from "../motion/timeline.jsx";
import { FixIslandBands, IkPartLabels, IkPartsToggle, useIkParts } from "../motion/TimelineFixIslands.jsx";
import { FixTools } from "./FixTools.jsx";
import { PhysicsToggle } from "../physics-toggle.jsx";
import { TakeSegmentClips, TakeSegmentTools } from "../motion/take-segments.jsx";

const takeTools = { FixTools, PhysicsToggle, TakeSegmentClips, TakeSegmentTools };

// Only the full Studio can merge corrections into a generated take. The
// shared timeline edits manual IK keys even without an underlying take.
export default function TakeTimeline(props) {
	const ikParts = useIkParts(props.frameCount);
	return <Timeline {...props} takeTools={takeTools} ikParts={ikParts} FixIslandBands={FixIslandBands}
		IkPartLabels={IkPartLabels} IkPartsToggle={IkPartsToggle} />;
}
