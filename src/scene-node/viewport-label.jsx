// Floor-plan and drag labels must work without a font server. Use the OS's
// fallback for arbitrary object names, including Hangul, in the offline node.
import { useEffect, useMemo } from "react";
import { CanvasTexture, SRGBColorSpace } from "three";

function paint(text, fill, outline, stroke, opacity, px) {
	const canvas = document.createElement("canvas");
	const ctx = canvas.getContext("2d");
	const font = `500 ${px}px system-ui, sans-serif`, height = Math.ceil(px * 1.75), side = Math.ceil(px * 0.75);
	ctx.font = font;
	canvas.width = Math.min(2048, Math.ceil(ctx.measureText(text).width) + side);
	canvas.height = height;
	ctx.font = font;
	ctx.textAlign = "center";
	ctx.textBaseline = "middle";
	ctx.lineJoin = "round";
	if (stroke) {
		ctx.strokeStyle = outline;
		ctx.lineWidth = 2 * px * stroke;
		ctx.globalAlpha = opacity;
		ctx.strokeText(text, canvas.width / 2, height / 2, canvas.width - side);
	}
	ctx.globalAlpha = 1;
	ctx.fillStyle = fill;
	ctx.fillText(text, canvas.width / 2, height / 2, canvas.width - side);
	const map = new CanvasTexture(canvas);
	map.colorSpace = SRGBColorSpace;
	return map;
}

/** `resolution`: the height the text is painted at, in texels: near its size on the screen it stays sharp. */
function OfflineLabel({ ref, position, rotation, fontSize, resolution = 64, anchorY, color, children, renderOrder,
	outlineWidth = 0, outlineColor, outlineOpacity = 1, depthOffset = 0, "material-depthTest": depthTest = true }) {
	const text = String(children), width = outlineWidth / fontSize;
	const map = useMemo(() => paint(text, color, outlineColor, width, outlineOpacity, resolution), [text, color, outlineColor, width, outlineOpacity, resolution]);
	useEffect(() => () => map.dispose(), [map]);
	const size = fontSize / resolution;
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

export const Text = OfflineLabel;
