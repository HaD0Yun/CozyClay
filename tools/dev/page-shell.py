#!/usr/bin/env python3
"""Regenerates the root article pages (<slug>/index.html) from tools/dev/pages.

Each page is plain static HTML (no bundle) so it stays crawlable and cheap.
The shell (head, nav, footer, shared CSS link) lives here; the body of each
page is authored in tools/dev/pages/<slug>.html and inlined.
Run: python3 tools/dev/page-shell.py
"""
import json, os, re, sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
PAGES_DIR = os.path.join(os.path.dirname(__file__), "pages")

NAV = """        <nav>
          <a href="/studio/">3D Studio</a>
          <a href="/ai-video-canvas/">Desktop Canvas</a>
          <a href="/compare/">Compare</a>
          <a href="/greybox-to-video/">Guides</a>
          <a href="https://github.com/HaD0Yun/CozyClay">GitHub</a>
        </nav>"""

FOOTER = """    <footer class="site">
      <div class="wrap">
        <p>
          <a href="/">Desktop</a> ·
          <a href="/studio/">3D Studio</a> ·
          <a href="/compare/">Compare</a> ·
          <a href="/tools/ai-video-cost-calculator/">Cost calculator</a> ·
          <a href="/privacy/">Privacy</a> ·
          <a href="https://github.com/HaD0Yun/CozyClay">GitHub</a> ·
          <a href="https://www.npmjs.com/package/cozyclay">npm</a>
        </p>
        <p>CozyClay is not affiliated with or endorsed by NVIDIA, ByteDance, Kuaishou, Google, Runway, Higgsfield, Krea, FLORA, Blender Foundation or Previs Pro.</p>
      </div>
    </footer>"""

ORG_ID = "https://cozyclay.org/#organization"
ORG_NODE = {
    "@type": "Organization",
    "@id": ORG_ID,
    "name": "CozyClay",
    "url": "https://cozyclay.org/",
    "logo": {
        "@type": "ImageObject",
        "url": "https://cozyclay.org/media/cozyclay-logo.png",
    },
    "sameAs": [
        "https://github.com/HaD0Yun/CozyClay",
        "https://www.npmjs.com/package/cozyclay",
        "https://discord.gg/CDKmnABgMk",
        "https://x.com/Yun_HDY",
        "https://www.threads.net/@d0yunha",
    ],
}

SECTION_CRUMBS = {
    "compare": ("Compare", "https://cozyclay.org/compare/"),
}


def build_breadcrumbs(meta, url):
    segments = [s for s in meta["path"].strip("/").split("/") if s]
    items = [
        {"@type": "ListItem", "position": 1, "name": "Home", "item": "https://cozyclay.org/"}
    ]
    pos = 2
    if len(segments) > 1 and segments[0] in SECTION_CRUMBS:
        sec_name, sec_url = SECTION_CRUMBS[segments[0]]
        items.append({"@type": "ListItem", "position": pos, "name": sec_name, "item": sec_url})
        pos += 1
    leaf_name = meta.get("breadcrumb", meta["headline"])
    items.append({"@type": "ListItem", "position": pos, "name": leaf_name, "item": url})
    return {
        "@type": "BreadcrumbList",
        "itemListElement": items,
    }


def shell(meta, body):
    url = "https://cozyclay.org" + meta["path"]
    md_url = url + "index.md"
    image = meta.get("image", "https://cozyclay.org/media/cozyclay-demo-poster.jpg")
    image_width = meta.get("image_width", 1920)
    image_height = meta.get("image_height", 1080)
    page_type = meta.get("type", "Article")
    default_og_type = "website" if page_type in ("WebPage", "WebApplication") else "article"
    og_type = meta.get("og_type", default_og_type)
    modified = meta.get("modified", meta["published"])

    if page_type == "WebPage":
        main_node = {
            "@type": "WebPage",
            "name": meta["headline"],
            "description": meta["description"],
            "url": url,
            "image": image,
            "datePublished": meta["published"],
            "dateModified": modified,
            "publisher": {"@id": ORG_ID},
        }
    elif page_type == "WebApplication":
        main_node = {
            "@type": "WebApplication",
            "name": meta["headline"],
            "description": meta["description"],
            "url": url,
            "image": image,
            "applicationCategory": "UtilitiesApplication",
            "operatingSystem": "Any",
            "isAccessibleForFree": True,
            "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
            "datePublished": meta["published"],
            "dateModified": modified,
            "publisher": {"@id": ORG_ID},
        }
    else:
        main_node = {
            "@type": page_type,
            "headline": meta["headline"],
            "description": meta["description"],
            "image": image,
            "mainEntityOfPage": url,
            "datePublished": meta["published"],
            "dateModified": modified,
            "author": {"@id": ORG_ID},
            "publisher": {"@id": ORG_ID},
        }

    ld = {
        "@context": "https://schema.org",
        "@graph": [
            ORG_NODE,
            build_breadcrumbs(meta, url),
            main_node,
        ],
    }

    return f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
    <meta name="description" content="{meta['description']}" />
    <meta name="theme-color" content="#232323" />
    <link rel="canonical" href="{url}" />
    <link rel="alternate" type="text/markdown" href="{md_url}" />
    <link rel="icon" type="image/png" sizes="192x192" href="/icons/icon-192.png" />
    <link rel="icon" href="/favicon.ico" sizes="48x48 96x96 192x192" />
    <link rel="apple-touch-icon" href="/icons/apple-touch-icon.png" />
    <link rel="stylesheet" href="/site.css" />

    <meta property="og:type" content="{og_type}" />
    <meta property="og:site_name" content="CozyClay" />
    <meta property="og:title" content="{meta['og_title']}" />
    <meta property="og:description" content="{meta['description']}" />
    <meta property="og:url" content="{url}" />
    <meta property="og:image" content="{image}" />
    <meta property="og:image:width" content="{image_width}" />
    <meta property="og:image:height" content="{image_height}" />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="{meta['og_title']}" />
    <meta name="twitter:description" content="{meta['description']}" />
    <meta name="twitter:image" content="{image}" />

    <title>{meta['title']}</title>
    <script defer src="https://static.cloudflareinsights.com/beacon.min.js" data-cf-beacon='{{"token": "6a4384d1375d4ffc8a30a6346a8ad1a0"}}'></script>
    <script type="application/ld+json">
{json.dumps(ld, indent=6, ensure_ascii=False)}
    </script>
  </head>
  <body>
    <header class="site">
      <div class="wrap">
        <a class="brand" href="/">CozyClay</a>
{NAV}
      </div>
    </header>

    <main class="wrap article">
{body}
    </main>

{FOOTER}
  </body>
</html>
"""


def main():
    for name in sorted(os.listdir(PAGES_DIR)):
        if not name.endswith(".html"):
            continue
        src = open(os.path.join(PAGES_DIR, name), encoding="utf-8").read()
        head, body = src.split("\n---\n", 1)
        meta = json.loads(head)
        parts = [p for p in meta["path"].strip("/").split("/") if p]
        out_dir = os.path.join(ROOT, *parts)
        os.makedirs(out_dir, exist_ok=True)
        with open(os.path.join(out_dir, "index.html"), "w", encoding="utf-8") as f:
            f.write(shell(meta, body.rstrip("\n")))
        print("wrote", meta["path"])


if __name__ == "__main__":
    main()
