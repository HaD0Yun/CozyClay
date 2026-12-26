import { useMemo, useState } from "react";

/** The bodies the scene's code is made of, posed like a character. The last one picked is the one the lane and the handles are for. */
export function useFigures(source, sceneObjects, characters) {
	const figures = useMemo(() => source?.figures.list.filter(figure => sceneObjects.some(object => object.id === figure.owner && !object.hidden)) ?? [], [source, sceneObjects]);
	const [figureId, setFigureId] = useState(null);
	return { figures, setFigureId, activeFigure: figures.find(figure => figure.id === figureId) ?? (characters.length ? null : figures[0] ?? null) };
}
