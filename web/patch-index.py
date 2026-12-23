#!/usr/bin/env python3
"""Turns the page `dx` builds into something a phone can install.

`dx bundle --platform web` writes an `index.html` that loads the WebAssembly bundle and nothing else.
What a home-screen app needs on top of that — the manifest, the icon iOS looks for, the colours of the
status bar, a viewport that survives a notch, and the service worker — is added here rather than kept
as a hand-written index, so a new version of `dx` can change its own page freely and this still works.

    python3 web/patch-index.py <the built index.html> [--build <version>]

Running it twice changes nothing the second time.
"""

import argparse
import json
import re
import sys
from pathlib import Path

MARKER = "<!-- next:pwa -->"

HEAD = """    <!-- next:pwa -->
    <link rel="manifest" href="manifest.webmanifest" />
    <meta name="theme-color" content="#3d5bb8" />
    <meta name="color-scheme" content="light dark" />
    <!-- iOS reads these, and only these, when the page is added to the home screen. -->
    <meta name="apple-mobile-web-app-capable" content="yes" />
    <meta name="mobile-web-app-capable" content="yes" />
    <meta name="apple-mobile-web-app-status-bar-style" content="default" />
    <meta name="apple-mobile-web-app-title" content="Next" />
    <link rel="apple-touch-icon" href="icons/next-180.png" />
    <!-- Le logo du design, net à toutes les tailles et accordé au thème du navigateur. Le PNG reste
         déclaré derrière lui : un navigateur qui ignore les favicons SVG prend celui-là. -->
    <link rel="icon" href="icons/next.svg" type="image/svg+xml" />
    <link rel="icon" href="icons/next-192.png" sizes="192x192" type="image/png" />
"""

VIEWPORT = (
    '<meta name="viewport" content="width=device-width, initial-scale=1, '
    'maximum-scale=1, viewport-fit=cover" />'
)

BODY = """    <script>
      // The worker is what lets Next open with no connection. A failure here is not fatal: the page
      // works, it just will not open offline.
      if ("serviceWorker" in navigator) {
        window.addEventListener("load", () => {
          navigator.serviceWorker.register("sw.js").catch((error) => {
            console.warn("service worker refusé :", error);
          });
        });
      }
    </script>
"""


def patch(html: str) -> str:
    if MARKER in html:
        return html

    # One viewport, ours: the generated one has no `viewport-fit`, and an iPhone needs it to draw
    # under the notch instead of boxing the page in.
    html, replaced = re.subn(r'<meta\s+name="viewport"[^>]*>', VIEWPORT, html, count=1, flags=re.I)
    head = HEAD if replaced else HEAD + "    " + VIEWPORT + "\n"

    if "</head>" in html:
        html = html.replace("</head>", head.lstrip() + "  </head>", 1)
    else:
        raise SystemExit("index.html has no </head>: nothing was changed.")

    if "</body>" in html:
        html = html.replace("</body>", BODY.lstrip() + "  </body>", 1)
    else:
        raise SystemExit("index.html has no </body>: nothing was changed.")
    return html


def precache_list(root: Path) -> list[str]:
    """Every file of the built page, as the service worker will ask for it.

    The page itself is listed as "./", which is the name a navigation asks for, and `index.html` too,
    because a reload asks for that one. Source maps are left out: they are large and only ever useful
    with the developer tools open, which means a network.
    """
    paths = ["./"]
    for file in sorted(root.rglob("*")):
        if not file.is_file() or file.name == "sw.js" or file.suffix in {".map"}:
            continue
        paths.append("./" + file.relative_to(root).as_posix())
    return paths


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path, help="the index.html that dx built")
    parser.add_argument("--build", default="dev", help="the version written into the service worker")
    parser.add_argument(
        "--worker",
        type=Path,
        default=None,
        help="the sw.js to stamp (defaults to sw.js next to the index)",
    )
    arguments = parser.parse_args()

    if not arguments.index.is_file():
        raise SystemExit(f"{arguments.index} does not exist.")
    arguments.index.write_text(patch(arguments.index.read_text(encoding="utf-8")), encoding="utf-8")
    print(f"{arguments.index}: manifest, icônes iOS et service worker en place")

    worker = arguments.worker or arguments.index.with_name("sw.js")
    if worker.is_file():
        files = precache_list(arguments.index.parent)
        text = worker.read_text(encoding="utf-8")
        text = text.replace("__BUILD_VERSION__", arguments.build)
        text = text.replace("__PRECACHE__", json.dumps(files, indent=2))
        worker.write_text(text, encoding="utf-8")
        print(f"{worker}: version {arguments.build}, {len(files)} fichiers mis en cache d'avance")
    else:
        print(f"{worker} absent : le service worker n'a pas été estampillé", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
