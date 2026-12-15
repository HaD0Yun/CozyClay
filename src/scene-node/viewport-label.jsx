// Floor-plan and drag labels must work without a font server. Use the OS's
// fallback for arbitrary object names, including Hangul, in the offline node.
import { useEffect, useMemo } from "react";
import { Text as StudioText } from "@react-three/drei";
import { CanvasTexture, SRGBColorSpace } from "three";
import { SCENE_NODE } from "./mode.js";

function paint(text, fill, outline, stroke, opacity) {
	const canvas = document.createElement("canvas");
	const ctx = canvas.getContext("2d");
	const font = "500 64px system-ui, sans-serif";
	ctx.font = font;
	canvas.width = Math.min(2048, Math.ceil(ctx.measureText(text).width) + 48);
	canvas.height = 112;
	ctx.font = font;
	ctx.textAlign = "center";
	ctx.textBaseline = "middle";
	ctx.lineJoin = "round";
	if (stroke) {
		ctx.strokeStyle = outline;
		ctx.lineWidth = 128 * stroke;
		ctx.globalAlpha = opacity;
		ctx.strokeText(text, canvas.width / 2, 56, canvas.width - 48);
	}
	ctx.globalAlpha = 1;
	ctx.fillStyle = fill;
	ctx.fillText(text, canvas.width / 2, 56, canvas.width - 48);
	const map = new CanvasTexture(canvas);
	map.colorSpace = SRGBColorSpace;
	return map;
}

function OfflineLabel({ ref, position, rotation, fontSize, anchorY, color, children, renderOrder,
	outlineWidth = 0, outlineColor, outlineOpacity = 1, depthOffset = 0, "material-depthTest": depthTest = true }) {
	const text = String(children), width = outlineWidth / fontSize;
	const map = useMemo(() => paint(text, color, outlineColor, width, outlineOpacity), [text, color, outlineColor, width, outlineOpacity]);
	useEffect(() => () => map.dispose(), [map]);
	const size = fontSize / 64;
	return (
		<group ref={ref} position={position} rotation={rotation}>
			<mesh renderOrder={renderOrder} position-y={anchorY === "bottom" ? fontSize / 2 : 0}>
				<planeGeometry args={[map.image.width * size, map.image.height * size]} />
				<meshBasicMaterial map={map} transparent depthTest={depthTest} depthWrite={false} toneMapped={false}
					polygonOffset={Boolean(depthOffset)} polygonOffsetUnits={depthOffset} polygonOffsetFactor={depthOffset} />
			</mesh>
		</group>
	);
}

export const Text = SCENE_NODE ? OfflineLabel : StudioText;
