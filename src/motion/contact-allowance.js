// Contact tolerances are shared by manual drags and motion checks.
export const allowance = (allow, part, obj) => {
	for (const a of allow ?? []) if (part.startsWith(a.part) && (a.object === obj || (a.object.endsWith("*") && obj.startsWith(a.object.slice(0, -1))))) return a.depth;
	return null;
};
