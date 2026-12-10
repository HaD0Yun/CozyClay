// For the browser QA scripts: where the page's kernel view draws each prop now, read in the page through the viewport
// session's `measure.world` (the matrixWorld of the group the stage mounts for the record, at the playhead; crate
// cc-measure page.rs), as { [id]: { x, y, z, quat: { x, y, z, w } } }: the place and turn of that matrix (its scale
// left out). A prop the session does not draw (or no open session) is left out.
//   propWorldExpression(ids) -> the page expression (ids: the record ids; null: every record of window.__cozyclay)

export function propWorldExpression(ids = null) {
	return `(async () => {
		const k = window.__cozyclayKernelView;
		if (!k?.kernel || typeof k.name !== "string" || !k.info?.().opened) return {};
		const { Matrix4, Quaternion, Vector3 } = await import("/test/fixtures/three-math.mjs");
		const ids = ${ids ? JSON.stringify(ids) : "(window.__cozyclay?.objects ?? []).map((o) => o.id)"};
		const out = {};
		for (const id of ids) {
			let elements = null;
			try { elements = k.kernel.view("measure.world", { view: k.name, id }); } catch { elements = null; }
			if (!elements) continue;
			const m = new Matrix4(), p = new Vector3(), q = new Quaternion(), s = new Vector3();
			m.elements = Array.from(elements);
			m.decompose(p, q, s);
			out[id] = { x: p.x, y: p.y, z: p.z, quat: { x: q.x, y: q.y, z: q.z, w: q.w } };
		}
		return out;
	})()`;
}
