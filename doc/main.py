"""
generate_skill.py — Génère un « skill » (documentation API) à partir des sources
Kotlin des services Next, destiné à une IA qui doit produire des étapes JSON.
"""

import argparse
import json
import sys
from dataclasses import asdict
from pathlib import Path

from src.constants import build_global_constants
from src.kotlin import extract_services, scan_extra_param_lists
from src.markdown import render_markdown
from src.models import ServiceSpec
from src.tokens import strip_comments


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument(
        "--src",
        action="append",
        required=True,
        help="Fichier .kt ou dossier à scanner (répétable).",
    )
    ap.add_argument("--out", default="skill.md", help="Chemin du markdown de sortie.")
    ap.add_argument(
        "--json",
        dest="json_out",
        default=None,
        help="Chemin du JSON structuré de sortie (optionnel).",
    )
    args = ap.parse_args()

    # Clé = chemin absolu normalisé → le même fichier ne peut être ajouté qu'une fois.
    raw_files: dict[str, str] = {}
    for src in args.src:
        p = Path(src)
        if p.is_file() and p.suffix == ".kt":
            raw_files[str(p.resolve())] = p.read_text(encoding="utf-8")
        elif p.is_dir():
            for f in sorted(p.rglob("*.kt")):
                raw_files[str(f.resolve())] = f.read_text(encoding="utf-8")
        else:
            print(f"⚠  ignoré : {src}", file=sys.stderr)

    clean_files = {path: strip_comments(src, path) for path, src in raw_files.items()}
    global_raw, global_qualified = build_global_constants(clean_files)
    extra = scan_extra_param_lists(clean_files, global_raw, global_qualified)

    services: list[ServiceSpec] = []
    for path, clean in clean_files.items():
        services.extend(
            extract_services(
                clean, raw_files[path], path, extra, global_raw, global_qualified
            )
        )

    # Dédup par `id` (ceinture + bretelles si --src contient des doublons).
    seen, deduped = set(), []
    for s in services:
        if s.id in seen:
            print(
                f"⚠  Doublon ignoré : id={s.id!r} "
                f"(class {s.class_name}, fichier {s.source_file})",
                file=sys.stderr,
            )
            continue
        seen.add(s.id)
        deduped.append(s)
    services = sorted(deduped, key=lambda s: s.id)

    if not services:
        print("⚠  Aucun service NextService détecté.", file=sys.stderr)
        return 1

    if args.json_out:
        Path(args.json_out).parent.mkdir(parents=True, exist_ok=True)
        json_services = [
            {k: v for k, v in asdict(s).items() if k != "source_file"} for s in services
        ]

        Path(args.json_out).write_text(
            json.dumps([json_services], ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        print(f"✓ {args.json_out} ({len(services)} services)")

    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.out).write_text(render_markdown(services), encoding="utf-8")
    print(f"✓ {args.out} ({len(services)} services)")
    print("  services : " + ", ".join(s.id for s in services))
    return 0


if __name__ == "__main__":
    sys.exit(main())
