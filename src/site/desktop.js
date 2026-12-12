const dialog = document.querySelector("dialog");
const movie = dialog.querySelector("video");
const film = document.querySelector(".film");
film.addEventListener("click", (event) => {
	if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || !dialog.showModal) return;
	event.preventDefault();
	dialog.showModal();
	syncPreview();
	movie.src = film.href;
	// Native controls stay available if the browser blocks playback.
	movie.play().catch(() => {});
});
dialog.querySelector("button").addEventListener("click", () => dialog.close());
dialog.addEventListener("click", (event) => {
	if (event.target === dialog) dialog.close();
});
dialog.addEventListener("close", () => {
	movie.pause();
	movie.removeAttribute("src");
	movie.load();
});

// Fetch only the visible workflow clip, independently of the full launch film.
const steps = document.querySelectorAll(".steps button");
const figure = document.querySelector(".walkthrough figure");
const toggle = figure.querySelector(".preview-toggle");
const motion = matchMedia("(prefers-reduced-motion: reduce)");
let preview = figure.querySelector("video:not([hidden])");
let visible = false;
let enabled = !motion.matches;
function updateButton() {
	toggle.classList.toggle("playing", !preview.paused);
	toggle.setAttribute("aria-label", preview.paused ? "Play preview" : "Pause preview");
}
function syncPreview() {
	if (!enabled || !visible || document.hidden || dialog.open) {
		preview.pause();
		return;
	}
	if (!preview.hasAttribute("src")) preview.src = preview.poster.replace(/\.webp$/, ".mp4");
	preview.muted = true;
	preview.play().catch(updateButton);
}
for (const clip of figure.querySelectorAll("video")) {
	clip.addEventListener("play", updateButton);
	clip.addEventListener("pause", updateButton);
}
toggle.hidden = false;
toggle.addEventListener("click", () => {
	enabled = preview.paused;
	syncPreview();
});
new IntersectionObserver(([entry]) => {
	visible = entry.intersectionRatio >= 0.2;
	syncPreview();
}, { threshold: 0.2 }).observe(figure);
motion.addEventListener("change", () => {
	enabled = !motion.matches;
	syncPreview();
});
document.addEventListener("visibilitychange", syncPreview);
dialog.addEventListener("close", syncPreview);
for (const step of steps) {
	step.addEventListener("click", () => {
		if (step.getAttribute("aria-pressed") === "true") return;
		preview.pause();
		for (const item of steps) {
			item.setAttribute("aria-pressed", String(item === step));
			document.getElementById(item.getAttribute("aria-controls")).hidden = item !== step;
		}
		preview = document.getElementById(step.getAttribute("aria-controls"));
		updateButton();
		syncPreview();
	});
}

const menu = document.querySelector(".menu");
const nav = document.querySelector("#navigation");
function setMenu(open) {
	menu.setAttribute("aria-expanded", String(open));
	nav.classList.toggle("open", open);
}
menu.addEventListener("click", () => setMenu(!nav.classList.contains("open")));
document.addEventListener("click", (event) => {
	if (!menu.contains(event.target)) setMenu(false);
});
document.addEventListener("keydown", (event) => {
	if (event.key === "Escape" && nav.classList.contains("open")) {
		setMenu(false);
		menu.focus();
	}
});
