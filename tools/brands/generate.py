#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Write the brand-icon catalogue the @nuah/brands plugin ships (Numas ADR 0180).

The catalogue is a short, curated list of services a person may connect, taken from a pinned release of glincker/thesvg.
Only icons whose own licence allows redistribution are kept (CC0-1.0, MIT, Apache-2.0, BSD, Unlicense, PD); every other icon
is left out and the face shows a letter instead. The licence of each icon is copied from the release's registry, never guessed.

Usage:
    python3 tools/brands/generate.py                 # fetch the pinned registry and write the catalogue
    python3 tools/brands/generate.py --registry FILE # read a registry saved earlier (offline)
"""

import argparse
import json
import sys
import urllib.request
from pathlib import Path

# Pinned: thesvg@4.0.20, released 2026-11-28. Change both together when moving to a newer release, and re-read LICENSING.md.
RELEASE = "thesvg@4.0.20"
COMMIT = "114be1e454e8e90480b3f9ba8ebf7c17152c8c3f"
REGISTRY = f"https://raw.githubusercontent.com/glincker/thesvg/{COMMIT}/src/data/icons.json"

# Icons whose own licence lets the instance keep and serve the file unmodified.
ALLOWED = {"CC0-1.0", "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "Unlicense", "PD"}
# The variants the face may ask for, in the order it tries them.
VARIANTS = ["default", "mono", "light", "dark"]

# What a person can connect: chat and mail, work and code, money and shops, clouds and databases.
SLUGS = """
github gitlab bitbucket gitea codeberg sourcegraph
telegram slack discord whatsapp signal matrix imessage mastodon bluesky threads
x linkedin instagram facebook reddit tiktok pinterest snapchat youtube vimeo twitch
spotify apple-music netflix steam
medium substack ghost wordpress webflow framer
figma canva adobe sketch miro excalidraw
notion coda confluence trello jira asana clickup linear airtable
stripe shopify hubspot salesforce mailchimp intercom
dropbox zoom calendly cal-com google-meet
google gmail google-drive google-docs google-sheets google-calendar google-analytics google-cloud
microsoft microsoft-azure microsoft-outlook microsoft-onedrive microsoft-sharepoint microsoft-teams
microsoft-excel microsoft-word microsoft-powerpoint microsoft-onenote microsoft-todo
apple windows linux
anthropic claude claude-code gemini google-gemini hugging-face
docker kubernetes cloudflare vercel netlify render railway flydotio digitalocean heroku terraform
supabase postgresql mongodb mysql redis sqlite prisma elasticsearch algolia
npm pypi python deno bun go java
grafana prometheus sentry datadog posthog amplitude
postman jetbrains vim zed obsidian logseq todoist evernote feedly rss instapaper
brave firefox chrome safari
""".split()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--registry", help="a saved icons.json instead of fetching it")
    ap.add_argument("--out", default=str(Path(__file__).resolve().parents[2] / "crates/nuah-brands/catalogue.json"))
    args = ap.parse_args()

    if args.registry:
        raw = Path(args.registry).read_bytes()
    else:
        with urllib.request.urlopen(REGISTRY, timeout=60) as r:
            raw = r.read()
    registry = json.loads(raw)
    by_slug = {x["slug"]: x for x in registry}

    icons, missing, excluded = [], [], []
    for slug in dict.fromkeys(SLUGS):
        icon = by_slug.get(slug)
        if icon is None:
            missing.append(slug)
            continue
        if icon.get("license") not in ALLOWED:
            excluded.append(f"{slug} ({icon.get('license')})")
            continue
        variants = [v for v in VARIANTS if v in icon.get("variants", {})]
        if not variants:
            excluded.append(f"{slug} (no usable variant)")
            continue
        icons.append({
            "slug": slug,
            "title": icon["title"],
            "hex": icon.get("hex", ""),
            "licence": icon["license"],
            "url": icon.get("url", ""),
            "variants": variants,
        })

    if missing:
        print("not in the release: " + ", ".join(missing), file=sys.stderr)
    if excluded:
        print("left out (licence): " + ", ".join(excluded), file=sys.stderr)
    if len(icons) < 80:
        print(f"only {len(icons)} icons: refusing to write a thin catalogue", file=sys.stderr)
        return 1

    out = {
        "schema": "brands/1",
        "source": {
            "name": "thesvg",
            "address": "https://github.com/glincker/thesvg",
            "release": RELEASE,
            "commit": COMMIT,
            "licence": "The code is MIT; each icon keeps its own licence, listed here. Icons are trademarks of their owners, used only to identify the service.",
            "read": "2026-11-28",
        },
        "icons": icons,
    }
    path = Path(args.out)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
    print(f"wrote {len(icons)} icons to {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
