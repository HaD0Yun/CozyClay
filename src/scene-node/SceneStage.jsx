import { useLayoutEffect, useMemo, useRef } from "react";
import { useFrame, useThree } from "@react-three/fiber";
import { MeshStandardMaterial } from "three";
import { autoFlat } from "../auto-flat.js";
import { seekStage } from "./source-error.js";
import { watchSurfaceDepth } from "./surface-depth.js";

/** Auto Color on the module's own meshes: a flat material in place of each, handed back when it goes off. */
function paintFlat(content, color) {
	const painted = [];
	content.traverse(node => {
		if (!node.isMesh) return;
		// a copy made while its original is painted starts from the original's own material
		const own = node.material.paintedOver ?? node.material, first = Array.isArray(own) ? own[0] : own;
		const flat = new MeshStandardMaterial({ ...autoFlat(color), side: first.side, transparent: first.transparent, opacity: first.opacity });
		flat.paintedOver = own;
		node.material = flat;
		painted.push([node, own, flat]);
	});
	return () => {
		for (const [node, own, flat] of painted) {
			if (node.material === flat) node.material = own;
			flat.dispose();
		}
	};
}

export function SceneRoot({ instances, binding, id, path = null, autoColor = null }) {
	const holder = useRef(null);
	const entry = useMemo(() => instances.instance(binding, id), [instances, binding, id]);
	useLayoutEffect(() => entry.mount(holder.current), [entry]);
	useLayoutEffect(() => entry.follow(path), [entry, path]);
	useLayoutEffect(() => (autoColor ? paintFlat(entry.content, autoColor) : undefined), [entry, autoColor]);
	return <group ref={holder} matrixAutoUpdate={false}><primitive object={entry.content} dispose={null} /></group>;
}

const stageFields = ["background", "backgroundIntensity", "backgroundRotation", "backgroundBlurriness",
	"fog", "environment", "environmentIntensity", "environmentRotation"];

export function syncStage(scene, source) {
	for (const key of stageFields) scene[key] = source[key];
}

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
