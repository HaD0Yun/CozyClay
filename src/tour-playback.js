// The tour's playback steps (studio-tour.jsx's play step, demo-tutorial.jsx's motion): a step waits for the ride or
// the motion to be watched, not for the press of Play.
import { useEffect, useRef, useState } from "react";
import { playbackFrame } from "./motion/playback-frame-store.js";

/** While `on`: true once a playback has run to its end (the playhead wrapped round) or was stopped after it moved.
 *  Playback loops, so "playing" alone is the press of ▶, not the ride watched. Read from the playhead store, which
 *  playback writes without re-rendering React. */
export function usePlayedThrough(on, playing) {
	const [played, setPlayed] = useState(false);
	const playingNow = useRef(playing);
	useEffect(() => { playingNow.current = playing; });
	useEffect(() => {
		if (!on) return undefined;
		const seen = { last: null, moved: false, wasPlaying: false, first: true };
		const timer = setInterval(() => {
			const frame = playbackFrame(), now = playingNow.current;
			if (now && seen.last !== null && frame !== seen.last) seen.moved = true;
			const through = (now && seen.last !== null && frame < seen.last) || (!now && seen.wasPlaying && seen.moved);
			seen.last = frame; seen.wasPlaying = now;
			if (seen.first || through) setPlayed(through);
			seen.first = false;
		}, 100);
		return () => clearInterval(timer);
	}, [on]);
	return on && played;
}
