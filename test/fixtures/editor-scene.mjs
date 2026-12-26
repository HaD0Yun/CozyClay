// A low-detail version of the bundled shot layout for software rendering.
// Keep the three intervals, closely spaced marks, names and playhead. The
// default browser suite and the build test still exercise the complete scene.
export default function editorScene({ THREE: T, label }) {
	const scene = new T.Scene();
	const camera = new T.PerspectiveCamera(38, 16 / 9, 0.1, 400);
	const ship = new T.Mesh(new T.BoxGeometry(12, 2, 3), new T.MeshBasicMaterial({ color: 0xe07045 }));
	ship.name = "ship";
	ship.userData.label = label("Cargo Ship", "화물선", "货船");
	const cabin = new T.Mesh(new T.BoxGeometry(3, 3, 3), new T.MeshBasicMaterial({ color: 0xffffee }));
	cabin.position.set(-4, 2, 0);
	ship.add(cabin);
	scene.background = new T.Color(0x456690);
	scene.add(ship);
	return {
		id: "qa-sea", scene, camera, title: label("Crescent Sea", "초승달의 바다", "新月之海"),
		editor: { position: [4, 8, 29], target: [0, 4, 0], width: 30 },
		frames: 240, fps: 24, poster: 97, span: 42, focus: [0, 4, 0],
		cuts: [
			{ start: 0, name: "Voyage", keys: [26] },
			{ start: 56, name: "Emergence", keys: [68, 82, 94, 112, ...Array.from({ length: 22 }, (_, i) => 120 + i)] },
			{ start: 164, name: "Aftermath", keys: [201] },
		],
		frame(f) {
			ship.position.y = 1.5 + Math.sin(f / 18);
		},
		cameraFrame(f, cut) {
			const t = f / 100 + cut;
			camera.position.set(21 * Math.sin(t), 6 + Math.cos(3 * t), 21 * Math.cos(t));
			camera.lookAt(0, 2, 0);
		},
	};
}
