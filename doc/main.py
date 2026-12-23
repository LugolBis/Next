"""
main.py — Génère un « skill » (documentation API) à partir du catalogue des services Next,
destiné à une IA qui doit produire des étapes JSON.

Le catalogue vient du binaire `next-catalog`, qui interroge les services eux-mêmes :

    cargo run -q -p next-docs --bin next-catalog > catalog.json
    python3 doc/main.py --catalog catalog.json --src crates/next-services/src --out doc/skills

Les faits (paramètres, types, valeurs par défaut, slots, permissions, sortie) ne sont donc jamais
devinés ; seules les explications longues sont lues dans les commentaires `///` des sources.
"""

import argparse
import json
import subprocess
import sys
import tempfile
from dataclasses import asdict
from pathlib import Path

from src.catalog import load_services
from src.markdown import write_skill
from src.models import ServiceSpec


def _catalog_path(args: argparse.Namespace) -> Path:
    """Le JSON du catalogue : celui fourni, ou celui que produit le binaire."""
    if args.catalog:
        return Path(args.catalog)
    out = Path(tempfile.mkdtemp(prefix="next-catalog-")) / "catalog.json"
    print("• cargo run -p next-docs --bin next-catalog", file=sys.stderr)
    result = subprocess.run(
        ["cargo", "run", "-q", "-p", "next-docs", "--bin", "next-catalog"],
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        print(result.stderr, file=sys.stderr)
        raise SystemExit("✗ le binaire next-catalog a échoué")
    out.write_text(result.stdout, encoding="utf-8")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument(
        "--catalog",
        default=None,
        help="JSON produit par `next-catalog` ; sans lui, le binaire est lancé.",
    )
    ap.add_argument(
        "--src",
        action="append",
        default=None,
        help="Fichier .rs ou dossier où lire les explications longues (répétable).",
    )
    ap.add_argument("--out", default="skill.md", help="Dossier de sortie du skill.")
    ap.add_argument(
        "--json",
        dest="json_out",
        default=None,
        help="Chemin du JSON structuré de sortie (optionnel).",
    )
    args = ap.parse_args()

    sources: list[Path] = []
    for src in args.src or ["crates/next-services/src"]:
        path = Path(src)
        if path.is_file() and path.suffix == ".rs":
            sources.append(path)
        elif path.is_dir():
            sources.extend(sorted(path.rglob("*.rs")))
        else:
            print(f"⚠  ignoré : {src}", file=sys.stderr)

    services: list[ServiceSpec] = load_services(_catalog_path(args), sources)
    if not services:
        print("⚠  catalogue vide : aucun service.", file=sys.stderr)
        return 1

    missing = [service.id for service in services if not service.kdoc]
    if missing:
        print(
            "⚠  sans explication longue (commentaire /// absent) : " + ", ".join(missing),
            file=sys.stderr,
        )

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

    skills_out = Path(args.out)
    skills_out.parent.mkdir(parents=True, exist_ok=True)
    write_skill(services, skills_out)
    print(f"✓ {skills_out} ({len(services)} services)")
    print("  services : " + ", ".join(s.id for s in services))
    return 0


if __name__ == "__main__":
    sys.exit(main())
