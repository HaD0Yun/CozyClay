const movie = document.getElementById("launch-film");
const film = document.querySelector(".film");
const back = document.querySelector(".back-to-steps");
// Fetch only the visible workflow clip, independently of the full launch film.
const steps = document.querySelectorAll(".steps button");
const figure = document.querySelector(".walkthrough figure");
const toggle = figure.querySelector(".preview-toggle");
const motion = matchMedia("(prefers-reduced-motion: reduce)");
let preview = figure.querySelector("video[loop]:not([hidden])");
let visible = false;
let enabled = !motion.matches;
function updateButton() {
	toggle.classList.toggle("playing", !preview.paused);
	toggle.setAttribute("aria-label", preview.paused ? "Play preview" : "Pause preview");
}
function syncPreview() {
	if (!enabled || !visible || document.hidden || !movie.hidden) {
		preview.pause();
		return;
	}
	if (!preview.hasAttribute("src")) preview.src = preview.poster.replace(/\.webp$/, ".mp4");
	preview.muted = true;
	preview.play().catch(updateButton);
}
for (const clip of figure.querySelectorAll("video[loop]")) {
	clip.addEventListener("play", updateButton);
	clip.addEventListener("pause", updateButton);
}
toggle.hidden = false;
toggle.addEventListener("click", () => {
	enabled = preview.paused;
	syncPreview();
});
new IntersectionObserver(([entry]) => {
	const wasVisible = visible;
	visible = entry.intersectionRatio >= 0.2;
	if (wasVisible && !visible && !movie.hidden && !document.fullscreenElement && !movie.webkitDisplayingFullscreen) movie.pause();
	syncPreview();
}, { threshold: 0.2 }).observe(figure);
motion.addEventListener("change", () => {
	enabled = !motion.matches;
	syncPreview();
});
document.addEventListener("visibilitychange", syncPreview);
// Call play within the gesture (including on iOS), not after smooth scrolling.
film.addEventListener("click", (event) => {
	if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
	event.preventDefault();
	preview.pause();
	preview.hidden = toggle.hidden = true;
	for (const item of steps) item.setAttribute("aria-pressed", "false");
	movie.hidden = back.hidden = false;
	if (!movie.hasAttribute("src")) movie.src = film.href;
	if (movie.ended) movie.currentTime = 0;
	movie.play().catch(() => {}); // Native controls remain available.
	movie.focus({ preventScroll: true });
	movie.scrollIntoView({ block: "center", behavior: motion.matches ? "instant" : "smooth" });
});
function selectStep(step) {
	if (step.getAttribute("aria-pressed") === "true") return;
	movie.pause();
	movie.hidden = back.hidden = true;
	preview.pause();
	preview.hidden = true;
	for (const item of steps) item.setAttribute("aria-pressed", String(item === step));
	preview = document.getElementById(step.getAttribute("aria-controls"));
	preview.hidden = toggle.hidden = false;
	updateButton();
	syncPreview();
}
back.addEventListener("click", () => {
	selectStep(Array.from(steps).find((step) => step.getAttribute("aria-controls") === preview.id));
	toggle.focus({ preventScroll: true });
});
for (const step of steps) step.addEventListener("click", () => selectStep(step));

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
