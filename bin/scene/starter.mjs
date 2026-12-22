// The scene a new file starts with, and the view the editor opens it in. The view is not in the module: agents copied
// that line with a place of their own, and the big view then opened behind a wall of their set.
export const starterCamera = [-2.8, 1.8, 3.8];
export const starterView = { position: [3.6, 2.6, 4.8], target: [0, 0.5, 0] };

export const starter = `// One editable Three.js module. Use a stable root.userData.cozyId for renamable objects.
export default function build({ THREE: T }) {
	const scene = new T.Scene();
	scene.background = new T.Color(0x232428);
	const camera = new T.PerspectiveCamera(38, 16 / 9, 0.1, 300);
	camera.position.set(${starterCamera.join(", ")});
	camera.lookAt(0, 0.5, 0);
	const shape = new T.Mesh(new T.BoxGeometry(), new T.MeshStandardMaterial({ color: 0xced2d8 }));
	shape.name = "Cube";
	shape.userData.cozyId = "cube";
	shape.position.y = 0.5;
	const sun = new T.DirectionalLight(0xffffff, 2);
	sun.position.set(4, 6, 3);
	scene.add(shape, sun, new T.HemisphereLight(0xffffff, 0x555555, 1));
	return {
		id: "main", title: "Scene", scene, camera, frames: 240, fps: 24, grid: true, select: "none",
		cuts: [],
	};
}
`;
