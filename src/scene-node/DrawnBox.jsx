import { useRef } from "react";
import { useFrame } from "@react-three/fiber";
import { BoxGeometry, EdgesGeometry, Quaternion, Vector3 } from "three";
import { GIZMO_LAYER } from "../dualview.jsx";

const edges = new EdgesGeometry(new BoxGeometry(1, 1, 1));
const centre = new Vector3(), size = new Vector3(), upright = new Quaternion();

/** The selection cage around what a module's code draws on this frame, in the world: its record has no size. */
export default function DrawnBox({ boxOf, id }) {
	const cage = useRef(null);
	useFrame(() => {
		const box = boxOf(id);
		cage.current.visible = !!box;
		if (box) cage.current.matrixWorld.compose(box.getCenter(centre), upright, box.getSize(size).multiplyScalar(1.02));
	});
	return (
		<lineSegments ref={line => { cage.current = line; line?.layers.set(GIZMO_LAYER); }} geometry={edges} renderOrder={998}
			matrixAutoUpdate={false} matrixWorldAutoUpdate={false} frustumCulled={false}>
			<lineBasicMaterial color="#e7b557" transparent opacity={0.95} depthTest={false} depthWrite={false} />
		</lineSegments>
	);
}
