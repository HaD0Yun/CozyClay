// Writes dist/site/sitemap.xml after `vite build`. lastmod comes from the last git
// commit that touched each page's source, so Google sees real change dates
// instead of a hand-edited constant it learns to ignore. changefreq/priority
// are omitted on purpose: Google does not read them.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const ORIGIN = "https://cozyclay.org";
const PAGES = [
	{ path: "/", sources: ["index.html", "src/site", "public/media"] },
	{ path: "/studio/", sources: ["studio/index.html", "src/install.js"] },
	{ path: "/ai-video-canvas/", sources: ["ai-video-canvas/index.html"] },
	{ path: "/compare/", sources: ["compare/index.html"] },
	{ path: "/compare/cozyclay-vs-higgsfield/", sources: ["compare/cozyclay-vs-higgsfield/index.html"] },
	{ path: "/compare/cozyclay-vs-krea/", sources: ["compare/cozyclay-vs-krea/index.html"] },
	{ path: "/compare/cozyclay-vs-flora/", sources: ["compare/cozyclay-vs-flora/index.html"] },
	{ path: "/compare/cozyclay-vs-nomi/", sources: ["compare/cozyclay-vs-nomi/index.html"] },
	{ path: "/compare/cozyclay-vs-blender-for-previs/", sources: ["compare/cozyclay-vs-blender-for-previs/index.html"] },
	{ path: "/compare/cozyclay-vs-previs-pro/", sources: ["compare/cozyclay-vs-previs-pro/index.html"] },
	{ path: "/tools/ai-video-cost-calculator/", sources: ["tools/ai-video-cost-calculator/index.html"] },
	{ path: "/greybox-to-video/", sources: ["greybox-to-video/index.html"] },
	{ path: "/previs-software/", sources: ["previs-software/index.html"] },
	{ path: "/seedance-camera-control/", sources: ["seedance-camera-control/index.html"] },
	{ path: "/ai-camera-control/", sources: ["ai-camera-control/index.html"] },
	{ path: "/privacy/", sources: ["privacy/index.html"] },
];

function lastCommitDate(paths) {
	try {
		const out = execFileSync("git", ["log", "-1", "--format=%cs", "--", ...paths], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
		if (/^\d{4}-\d{2}-\d{2}$/.test(out)) return out;
	} catch {
		/* shallow clone or no git: fall through */
	}
	return new Date().toISOString().slice(0, 10);
}

const entries = PAGES.map(({ path, sources }) => `  <url>\n    <loc>${ORIGIN}${path}</loc>\n    <lastmod>${lastCommitDate(sources)}</lastmod>\n  </url>`);
const xml = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries.join("\n")}\n</urlset>\n`;
const dist = resolve(import.meta.dirname, "..", "dist", "site");
mkdirSync(dist, { recursive: true });
writeFileSync(resolve(dist, "sitemap.xml"), xml);
console.log(`sitemap: ${PAGES.length} urls`);
