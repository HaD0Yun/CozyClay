import { useLayoutEffect, useMemo } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { watchSurfaceDepth } from "./surface-depth.js";

export function SceneRoot({ instances, binding, id }) {
	const entry = useMemo(() => instances.instance(binding, id), [instances, binding, id]);
	useLayoutEffect(() => entry.mount(), [entry]);
	return <primitive object={entry.content} dispose={null} />;
}

const stageFields = ["background", "backgroundIntensity", "backgroundRotation", "backgroundBlurriness",
	"fog", "environment", "environmentIntensity", "environmentRotation"];

export function syncStage(scene, source) {
	for (const key of stageFields) scene[key] = source[key];
}

const seekStage = (source, frame) => source.runtimeErrors ? source.runtimeErrors.seek(source, frame) : source.seek(frame);

// The Studio renders both cameras (and the recorder) against one scene.
// Keep the renderer on that path, including during a context restoration.
export default function SceneStage({ source, frameRef }) {
	const readStage = useThree(state => state.get);
	useLayoutEffect(() => {
		const { scene, gl, invalidate } = readStage();
		const previous = Object.fromEntries(stageFields.map(key => [key, scene[key]]));
		const exposure = gl.toneMappingExposure, mapping = gl.toneMapping;
		gl.toneMapping = source.renderer.toneMapping ?? mapping;
		gl.toneMappingExposure = source.renderer.toneMappingExposure ?? exposure;
		seekStage(source, frameRef.current);
		syncStage(scene, source.scene);
		const releaseDepth = watchSurfaceDepth(scene, source);
		source.markMounted(true);
		invalidate();
		return () => {
			releaseDepth();
			source.markMounted(false);
			Object.assign(scene, previous);
			gl.toneMapping = mapping;
			gl.toneMappingExposure = exposure;
		};
	}, [source, frameRef, readStage]);
	useFrame(({ scene }) => {
		seekStage(source, frameRef.current);
		syncStage(scene, source.scene);
	});
	return <primitive object={source.scene} dispose={null} />;
}
