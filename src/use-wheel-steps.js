import { useEffect, useLayoutEffect, useRef } from "react";

/** For a control that is no plain input: `step(value, steps)` gives the next value and sends it. Swipes come faster than
 * renders, so each goes on from the value sent last until the control shows a new one. (wheel-number.js) */
export function useWheelSteps(value, step) {
	const element = useRef(null), sent = useRef(null), latest = useRef(null);
	useLayoutEffect(() => { latest.current = { value, step }; });
	useLayoutEffect(() => { sent.current = null; }, [value]);
	useEffect(() => {
		const control = element.current;
		const onSteps = (event) => { sent.current = latest.current.step(sent.current ?? latest.current.value, event.detail.steps); };
		control.addEventListener("wheelsteps", onSteps);
		return () => control.removeEventListener("wheelsteps", onSteps);
	}, []);
	return element;
}
