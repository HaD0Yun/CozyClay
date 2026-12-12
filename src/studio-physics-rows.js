// Compare these rows before calling the kernel. A camera drag can reuse an unchanged
// object's fingerprint without serializing its footprint, attachments or mesh.
import { supportHeightForObject } from "./kernel/doc-store.js";
import { physicsFingerprintInput } from "./studio-agent-context.js";

export function createPhysicsRows(ports) {
	const motionStamps = new Map(), calibrationStamps = new Map();
	const stableStamp = (stamps, key) => {
		if (key === null) return 0;
		if (!stamps.has(key)) stamps.set(key, stamps.size + 1);
		return stamps.get(key);
	};
	const motionContentKey = value => {
		if (!value || typeof value !== "object") return null;
		if (typeof value.studioTakeId === "string" && value.studioTakeId) return value.studioTakeId;
		return `${value.frames ?? 0}:${value.fps ?? 0}`;
	};
	const calibrationContentKey = value => value && typeof value === "object" ? JSON.stringify(value) : null;
	return (raw, characters, tokens) => {
		return { floor: { model: "flat", y: 0 }, frameCount: raw.frameCount,
			objects: raw.objects.map(o => ({ id: o.id, renderer: o.renderer,
				position: { x: o.x, y: o.y ?? 0, z: o.z }, rotationDeg: { x: o.rotX ?? 0, y: o.rot ?? 0, z: o.rotZ ?? 0 },
				scale: { x: o.scaleX, y: o.scaleY, z: o.scaleZ }, footprint: o.footprint, height: o.height,
				supportY: o.supportY ?? null, parentId: o.parent ?? null, attachment: o.attach ?? null, path: o.path ?? null, hidden: o.hidden === true })),
			characters: raw.characters.map((c, i) => {
				const t = raw.targets.get(c.id), summary = characters[i];
				const motionKey = motionContentKey(t?.motion), calibrationKey = calibrationContentKey(t?.motion?.sceneCalibration);
				return { id: c.id, incarnation: tokens.get(c.id).incarnation, modelId: c.model ?? null,
					rigId: t?.rig?.uuid ?? null, rigReady: Boolean(t?.rig), hidden: Boolean(c.hidden),
					position: { x: c.x, y: c.y ?? 0, z: c.z }, yawDeg: c.rot ?? 0, scale: c.scale ?? 1,
					takeId: t?.motion?.studioTakeId ?? null, sessionMotionId: motionKey ? `motion-${motionKey}` : null,
					motionRevision: stableStamp(motionStamps, motionKey), calibrationRevision: stableStamp(calibrationStamps, calibrationKey),
					ikRevision: ports.ikRevision(c.id, summary.ik),
					waypoints: (c.layer?.waypoints ?? []).map(p => ({ frame: p.frame, position: { x: p.x, y: p.y ?? 0, z: p.z } })) };
			}) };
	};
}

export function fingerprintRows(input) {
	const objects = input.objects.map(row => ({ ...row, supportY: supportHeightForObject(row) }));
	return JSON.stringify(physicsFingerprintInput({ ...input, objects }));
}
