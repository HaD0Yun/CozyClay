// Generates Markdown twins (<path>/index.md) and dist/site/llms-full.txt from built HTML
// listed in dist/site/sitemap.xml. Uses only Node built-ins so the build adds zero deps.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const ORIGIN = "https://cozyclay.org";
const DIST = resolve(import.meta.dirname, "..", "dist", "site");
const LLMS_FULL_PATHS = [
	"/",
	"/studio/",
	"/ai-video-canvas/",
	"/compare/",
	"/greybox-to-video/",
	"/previs-software/",
	"/seedance-camera-control/",
	"/ai-camera-control/",
	"/tools/ai-video-cost-calculator/",
];

const ENTITIES = {
	amp: "&",
	lt: "<",
	gt: ">",
	quot: "\"",
	apos: "'",
	nbsp: " ",
	mdash: "—",
	ndash: "–",
	middot: "·",
	hellip: "…",
	rsquo: "’",
	lsquo: "‘",
	rdquo: "”",
	ldquo: "“",
	times: "×",
};

function decodeEntities(text) {
	return text.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (match, code) => {
		if (code[0] === "#") {
			const num = code[1].toLowerCase() === "x"
				? Number.parseInt(code.slice(2), 16)
				: Number.parseInt(code.slice(1), 10);
			return Number.isNaN(num) ? match : String.fromCodePoint(num);
		}
		return ENTITIES[code.toLowerCase()] ?? match;
	});
}

function cleanText(html) {
	return decodeEntities(html.replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();
}

function inlineToMd(html) {
	let out = html
		.replace(/<br\s*\/?>/gi, "\n")
		.replace(/<code\b[^>]*>([\s\S]*?)<\/code>/gi, (_, inner) => `\`${cleanText(inner)}\``)
		.replace(/<(strong|b)\b[^>]*>([\s\S]*?)<\/\1>/gi, (_, _tag, inner) => {
			const text = inlineToMd(inner).trim();
			return text ? `**${text}**` : "";
		})
		.replace(/<(em|i)\b[^>]*>([\s\S]*?)<\/\1>/gi, (_, _tag, inner) => {
			const text = inlineToMd(inner).trim();
			return text ? `*${text}*` : "";
		})
		.replace(/<a\b[^>]*href=["']([^"']+)["'][^>]*>([\s\S]*?)<\/a>/gi, (_, href, inner) => {
			const label = cleanText(inner);
			if (!label) return "";
			const url = href.startsWith("/") ? `${ORIGIN}${href}` : href;
			return `[${label}](${url})`;
		});
	out = decodeEntities(out.replace(/<[^>]+>/g, ""));
	return out.replace(/[ \t]+\n/g, "\n").replace(/[ \t]{2,}/g, " ").trim();
}

function tableToMd(tableHtml) {
	const rows = [];
	for (const rowMatch of tableHtml.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr>/gi)) {
		const cells = [];
		for (const cellMatch of rowMatch[1].matchAll(/<(th|td)\b[^>]*>([\s\S]*?)<\/\1>/gi)) {
			cells.push(inlineToMd(cellMatch[2]).replaceAll("|", "\\|").replace(/\s+/g, " ").trim());
		}
		if (cells.length) rows.push(cells);
	}
	if (!rows.length) return "";
	const width = Math.max(...rows.map((r) => r.length));
	const pad = (r) => Array.from({ length: width }, (_, i) => r[i] ?? "");
	const header = pad(rows[0]);
	const sep = Array.from({ length: width }, () => "---");
	const lines = [
		`| ${header.join(" | ")} |`,
		`| ${sep.join(" | ")} |`,
		...rows.slice(1).map((r) => `| ${pad(r).join(" | ")} |`),
	];
	return `\n\n${lines.join("\n")}\n\n`;
}

function listToMd(listHtml, ordered) {
	const items = [];
	let index = 1;
	for (const itemMatch of listHtml.matchAll(/<li\b[^>]*>([\s\S]*?)<\/li>/gi)) {
		const text = inlineToMd(itemMatch[1]).replace(/\s+/g, " ").trim();
		if (!text) continue;
		items.push(ordered ? `${index++}. ${text}` : `- ${text}`);
	}
	return items.length ? `\n\n${items.join("\n")}\n\n` : "";
}

function detailsToMd(detailsHtml) {
	const sumMatch = detailsHtml.match(/<summary\b[^>]*>([\s\S]*?)<\/summary>/i);
	const question = sumMatch ? cleanText(sumMatch[1]) : "";
	const rest = sumMatch ? detailsHtml.replace(sumMatch[0], "") : detailsHtml;
	const answer = htmlToMd(rest);
	return `\n\n### ${question}\n\n${answer}\n\n`;
}

function htmlToMd(fragment) {
	let html = fragment
		.replace(/<!--[\s\S]*?-->/g, "")
		.replace(/<(script|style|noscript|svg|template)\b[^>]*>[\s\S]*?<\/\1>/gi, "")
		.replace(/<details\b[^>]*>([\s\S]*?)<\/details>/gi, (_, inner) => detailsToMd(inner))
		.replace(/<table\b[^>]*>([\s\S]*?)<\/table>/gi, (_, inner) => tableToMd(inner))
		.replace(/<ol\b[^>]*>([\s\S]*?)<\/ol>/gi, (_, inner) => listToMd(inner, true))
		.replace(/<ul\b[^>]*>([\s\S]*?)<\/ul>/gi, (_, inner) => listToMd(inner, false))
		.replace(/<pre\b[^>]*>([\s\S]*?)<\/pre>/gi, (_, inner) => `\n\n\`\`\`\n${decodeEntities(inner.replace(/<[^>]+>/g, "")).trim()}\n\`\`\`\n\n`)
		.replace(/<h([1-4])\b[^>]*>([\s\S]*?)<\/h\1>/gi, (_, level, inner) => {
			const text = cleanText(inner);
			return text ? `\n\n${"#".repeat(Number(level))} ${text}\n\n` : "";
		})
		.replace(/<blockquote\b[^>]*>([\s\S]*?)<\/blockquote>/gi, (_, inner) => {
			const text = inlineToMd(inner).replace(/\s+/g, " ").trim();
			return text ? `\n\n> ${text}\n\n` : "";
		})
		.replace(/<(p|figcaption)\b[^>]*>([\s\S]*?)<\/\1>/gi, (_, _tag, inner) => {
			const text = inlineToMd(inner).replace(/\s+/g, " ").trim();
			return text ? `\n\n${text}\n\n` : "";
		});
	html = decodeEntities(html.replace(/<[^>]+>/g, ""));
	return html
		.split("\n")
		.map((line) => line.trimEnd())
		.join("\n")
		.replace(/\n{3,}/g, "\n\n")
		.trim();
}

function attrFromTag(html, pattern) {
	const m = html.match(pattern);
	return m ? decodeEntities(m[1]).trim() : "";
}

function yamlStr(value) {
	return JSON.stringify(value);
}

function parsePage(pagePath) {
	const relHtml = pagePath === "/" ? "index.html" : `${pagePath.replace(/^\//, "")}index.html`;
	const htmlPath = resolve(DIST, relHtml);
	const html = readFileSync(htmlPath, "utf8");
	const title = cleanText((html.match(/<title\b[^>]*>([\s\S]*?)<\/title>/i) ?? [])[1] ?? "");
	const description = attrFromTag(html, /<meta\b[^>]*name=["']description["'][^>]*content=["']([^"']*)["']/i)
		|| attrFromTag(html, /<meta\b[^>]*content=["']([^"']*)["'][^>]*name=["']description["']/i);
	const canonical = attrFromTag(html, /<link\b[^>]*rel=["']canonical["'][^>]*href=["']([^"']*)["']/i)
		|| `${ORIGIN}${pagePath}`;
	const mdLink = attrFromTag(html, /<link\b[^>]*rel=["']alternate["'][^>]*type=["']text\/markdown["'][^>]*href=["']([^"']*)["']/i)
		|| attrFromTag(html, /<link\b[^>]*type=["']text\/markdown["'][^>]*href=["']([^"']*)["']/i);
	const mainMatch = html.match(/<main\b[^>]*>([\s\S]*?)<\/main>/i)
		?? html.match(/<body\b[^>]*>([\s\S]*?)<\/body>/i);
	const body = htmlToMd(mainMatch ? mainMatch[1] : html);
	const frontmatter = [
		"---",
		`title: ${yamlStr(title)}`,
		`description: ${yamlStr(description)}`,
		`url: ${yamlStr(canonical)}`,
		"---",
	].join("\n");
	return { pagePath, title, description, canonical, mdLink, body, markdown: `${frontmatter}\n\n${body}\n` };
}

const sitemapPath = resolve(DIST, "sitemap.xml");
const sitemap = readFileSync(sitemapPath, "utf8");
const pagePaths = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => {
	const url = m[1].trim();
	return url.startsWith(ORIGIN) ? url.slice(ORIGIN.length) || "/" : url;
});

const parsed = new Map();
let written = 0;

for (const pagePath of pagePaths) {
	const page = parsePage(pagePath);
	parsed.set(pagePath, page);
	const shouldWriteTwin = pagePath === "/studio/"
		|| (page.mdLink.startsWith(`${ORIGIN}/`) && page.mdLink.endsWith("/index.md"));
	if (!shouldWriteTwin) continue;
	const targetRel = pagePath === "/studio/"
		? "studio/index.md"
		: page.mdLink.slice(`${ORIGIN}/`.length);
	const targetPath = resolve(DIST, targetRel);
	mkdirSync(dirname(targetPath), { recursive: true });
	writeFileSync(targetPath, page.markdown);
	written += 1;
}

const llmsBase = existsSync(resolve(DIST, "llms.txt"))
	? readFileSync(resolve(DIST, "llms.txt"), "utf8").trim()
	: "";

const sections = LLMS_FULL_PATHS
	.map((p) => parsed.get(p))
	.filter(Boolean)
	.map((p) => `## ${p.title}\n\nURL: ${p.canonical}\n\n${p.body}`);

const fullText = `${llmsBase}\n\n---\n\n${sections.join("\n\n---\n\n")}\n`;
writeFileSync(resolve(DIST, "llms-full.txt"), fullText);
console.log(`llm-markdown: ${written} index.md files + dist/site/llms-full.txt (${pagePaths.length} sitemap pages)`);
