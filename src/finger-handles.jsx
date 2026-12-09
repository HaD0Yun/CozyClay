import { useState } from "react";
import { fingersOf } from "./motion/fingers.js";

/** The focused hand's fingers, and fingertip editing: a mode of the focused hand, on only while a hand is focused. */
export function useFingerEdit(ikFocus, fkJoints) {
	const [fingerEdit, setFingerEdit] = useState(false);
	const side = ikFocus === "leftHand" ? "Left" : ikFocus === "rightHand" ? "Right" : null;
	const handFingers = side ? [...(fingersOf(fkJoints)?.values() ?? [])].filter((finger) => finger.side === side) : [];
	return { handFingers, fingerEditing: fingerEdit && handFingers.length > 0, setFingerEdit };
}
