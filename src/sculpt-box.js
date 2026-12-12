// Box layouts use floor coordinates. Sculpt always stores part centres.
// Keep the same millimetre grid as the box script, including for stacked parts.
const mm = value => Math.round(value * 1000) / 1000;
export function boxPart(id, w, h, d, x, bottom, z, fields) {
	return { id, shape: "box", size: [mm(w), mm(h), mm(d)], position: [mm(x), mm(bottom + h / 2), mm(z)], ...fields };
}
