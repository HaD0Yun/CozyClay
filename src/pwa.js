export const PWA_UPDATE_EVENT = "cozyclay:pwa-update-ready";

function announceUpdate(registration) {
	window.dispatchEvent(new CustomEvent(PWA_UPDATE_EVENT, { detail: registration }));
}

export function registerPwa() {
	if (!import.meta.env.PROD || !("serviceWorker" in navigator)) return;
	if (globalThis.__COZYCLAY_RUNTIME__?.distribution === "npm") {
		void navigator.serviceWorker.getRegistrations().then((registrations) => (
			Promise.all(registrations.map((registration) => registration.unregister()))
		));
		return;
	}

	// The first install takes control without a reload; a later takeover is an
	// update the user accepted, so reload once to run the new build.
	let hadController = Boolean(navigator.serviceWorker.controller);
	let reloading = false;
	navigator.serviceWorker.addEventListener("controllerchange", () => {
		if (!hadController) {
			hadController = true;
			return;
		}
		if (reloading) return;
		reloading = true;
		window.location.reload();
	});

	window.addEventListener("load", () => {
		const base = import.meta.env.BASE_URL;
		navigator.serviceWorker.register(`${base}sw.js`, { scope: base }).then((registration) => {
			if (registration.waiting) announceUpdate(registration);
			registration.addEventListener("updatefound", () => {
				const worker = registration.installing;
				if (!worker) return;
				worker.addEventListener("statechange", () => {
					if (worker.state === "installed" && navigator.serviceWorker.controller) announceUpdate(registration);
				});
			});
		}).catch(() => {});
	}, { once: true });
}
