import { Matrix4, Quaternion, Vector3 } from "three";

const turn = new Quaternion(), restTurn = new Quaternion(), place = new Vector3(), back = new Matrix4();

/**
 * An object with a path stands on that path, also when the scene's code moves it: the motion that takes the code's own
 * travel out again, in the frame of the object's record. What the code does with the limbs stays, and so does its height
 * (a step, a jump), unless the path goes up or down itself. With "Face travel" the path also says where the front is.
 * `rest` is where the code first put the object, { position, quaternion }; `at` where it has it now.
 */
export function onRoute(path, at, rest, out = new Matrix4()) {
	out.identity();
	if (!path) return out;
	place.copy(at.position).sub(rest.position);
	const climbs = path.points.some(point => Math.abs(point.y - path.points[0].y) > 1e-3);
	if (path.faceTravel !== false) {
		turn.copy(at.quaternion).multiply(restTurn.copy(rest.quaternion).invert());
		turn.set(0, turn.y, 0, turn.w);
		// Upside down there is no telling which way it faces.
		if (turn.lengthSq() > 1e-6) out.makeRotationFromQuaternion(turn.normalize().invert());
	}
	out.multiply(back.makeTranslation(-place.x, -place.y, -place.z));
	if (!climbs) out.premultiply(back.makeTranslation(0, place.y, 0));
	return out;
}
