import { SCENE_NODE } from "./mode.js";

// 16px line icons, matching the viewport tools. Keep each control's
// translated name in the accessibility tree, including when it changes.
const icons = {
	chevron: "M5.75 3.5 10.25 8l-4.5 4.5",
	cut: "M6 11.2 14 3M6 4.8 14 13M6.3 4.2a2.15 2.15 0 1 1-4.3 0 2.15 2.15 0 0 1 4.3 0Zm0 7.6a2.15 2.15 0 1 1-4.3 0 2.15 2.15 0 0 1 4.3 0Z",
	copy: "M6.5 6h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1ZM3 10H2V3a1 1 0 0 1 1-1h7v1.5",
	remove: "M2.5 4h11M6 4V2h4v2M4 4l.65 9a1 1 0 0 0 1 1h4.7a1 1 0 0 0 1-1L12 4M6.7 7l.15 4M9.3 7l-.15 4",
	reset: "M2.5 2.5v4h4M2.5 6.5a5.7 5.7 0 1 1 .3 3.9",
	minus: "M14 8A6 6 0 1 1 2 8a6 6 0 1 1 12 0ZM5.5 8h5",
	track: "M2 2.5h12V6H2zM2 9h4v4H2zM11.5 8.5v5M9 11h5",
	camera: "M2.5 4H9a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H2.5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1ZM10 7l4.5-2.5v7L10 9",
	preview: "M3 2.5H1.5v11H3m10-11h1.5v11H13M6 4.5l5.5 3.5L6 11.5Z",
	stop: "M3.5 3.5h9v9h-9z",
	settings: "M2 5h3m4 0h5M2 11h6m4 0h2M9 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm3 6a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z",
	height: "M8 2v12M5 5l3-3 3 3m-6 6 3 3 3-3",
	pin: "M8 1.5 13 7l-5 5.5L3 7zM8 12.5v2",
	animation: "M1.5 3h13v10h-13zM4.5 3v10m7-10v10m-10-7h3m7 0h3m-13 4h3m7 0h3",
	assets: "M2 2h5v5H2zm7 0h5v5H9zm-7 7h5v5H2zm7 0h5v5H9z",
	focus: "M2 6V2h4m4 0h4v4m0 4v4h-4m-4 0H2v-4M10 8a2 2 0 1 1-4 0 2 2 0 1 1 4 0Z",
	path: "M4.5 12.5c5.5 0 1.5-9 7-9M4.5 12.5a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0ZM14.5 3.5a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0Z",
	edit: "M3 10.5 11.5 2 14 4.5 5.5 13 2 14zM9.5 4l2.5 2.5",
	back: "M7 3 2 8l5 5M2 8h12",
	cancel: "M3.5 3.5l9 9M12.5 3.5l-9 9",
	loop: "M12 2l2 2-2 2M14 4H5a3 3 0 0 0-3 3M4 10l-2 2 2 2M2 12h9a3 3 0 0 0 3-3",
	forward: "M2 8h12M10 4l4 4-4 4M6.5 4v1M6.5 11v1",
	facing: "M8 2l5.5 12L8 11l-5.5 3z",
};

export default function ToolLabel({ icon, children }) {
	if (!SCENE_NODE) return children;
	return <>
		<svg className="scene-tool-icon" aria-hidden="true" width="16" height="16" viewBox="0 0 16 16">
			<path d={icons[icon]} />
		</svg>
		{children && <span className="scene-tool-name">{children}</span>}
	</>;
}
