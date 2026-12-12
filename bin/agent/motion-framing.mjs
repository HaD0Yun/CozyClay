// Studio runs a model message's tools in order. A shot of the entire cast can
// follow motion_result in that message even when the writer creates the ids.
// Only the direct tool gets the reference. Scripts and the editor still take
// explicit ids, so receipt, verification and undo see the ordinary command.
export function linkMotionFraming(tools, sceneOf) {
	const shot = tools.find(tool => tool.name === "frame_shot");
	const fields = shot?.parameters?.properties;
	if (!fields?.subjectIds) return tools;
	const subjectIds = { anyOf: [fields.subjectIds, { type: "string", const: "motion" }] };
	const linked = {
		description: shot.description + ' For a shot of everyone the motion animates, call motion_result then frame_shot with subjectIds: "motion" in the SAME message. This refers only to the immediately preceding installed result. For a subset, use explicit ids.',
		parameters: { ...shot.parameters, properties: { ...fields, subjectIds } },
	};
	let previous = null;
	return tools.map(tool => ({
		...tool, ...(tool === shot ? linked : {}),
		handler: async (args, call) => {
			const prior = previous;
			previous = null;
			if (tool === shot && args?.subjectIds === "motion") {
				if (!prior || prior.scene !== sceneOf()) {
					throw Object.assign(new Error("No motion was just installed here. Collect motion_result first or give explicit subjectIds."), { code: "NO_MOTION_CAST" });
				}
				return tool.handler({ ...args, subjectIds: prior.ids }, call);
			}
			const collecting = tool.name === "motion_result";
			const scene = collecting && sceneOf();
			const result = await tool.handler(args, call);
			if (collecting && result?.ok && result.installed === true && !result.draft && !call?.signal?.aborted && scene === sceneOf()) {
				const ids = result.characters;
				if (Array.isArray(ids) && ids.length && ids.every(id => typeof id === "string" && id)) previous = { ids: [...ids], scene };
			}
			return result;
		},
	}));
}
