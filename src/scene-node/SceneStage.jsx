import { useLayoutEffect, useMemo } from "react";
import { useFrame, useThree } from "@react-three/fiber";

export function SceneRoot({ instances, binding, id }) {
	const entry = useMemo(() => instances.instance(binding, id), [instances, binding, id]);
	useLayoutEffect(() => entry.mount(), [entry]);
	return <primitive object={entry.content} dispose={null} />;
}

// The Studio renders both cameras (and the recorder) against one scene.
// Keep the renderer on that path, including during a context restoration.
export default function SceneStage({ source, frameRef }) {
	const readStage = useThree(state => state.get);
	useLayoutEffect(() => {
		const { scene, gl, invalidate } = readStage();
		const previous = { background: scene.background, fog: scene.fog, environment: scene.environment };
		const exposure = gl.toneMappingExposure, mapping = gl.toneMapping;
		for (const field of Object.keys(previous)) scene[field] = source.scene[field];
		gl.toneMapping = source.renderer.toneMapping ?? mapping;
		gl.toneMappingExposure = source.renderer.toneMappingExposure ?? exposure;
		source.seek(frameRef.current);
		source.markMounted(true);
		invalidate();
		return () => {
			source.markMounted(false);
			Object.assign(scene, previous);
			gl.toneMapping = mapping;
			gl.toneMappingExposure = exposure;
		};
	}, [source, frameRef, readStage]);
	useFrame(() => source.seek(frameRef.current));
	return <primitive object={source.scene} dispose={null} />;
}
