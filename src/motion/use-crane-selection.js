import { useState } from "react";

// Selecting a point can switch shots in the same gesture. Associate the
// point with its own shot so the switch only clears the previous selection.
export function useCraneSelection(shotId, crane) {
	const [point, setPoint] = useState(null);
	function select(index, owner = shotId) {
		setPoint(index == null ? null : { shotId: owner, index });
	}
	if (point && (point.shotId !== shotId || !crane?.points[point.index])) {
		setPoint(null);
		return [null, select];
	}
	return [point?.index ?? null, select];
}
