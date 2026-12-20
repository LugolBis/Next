"""Lit le catalogue des services produit par `cargo run -p next-docs --bin next-catalog`.

Les faits (identifiant, paramètres, slots, permissions, sortie) viennent du binaire : ils sont
déclarés par les services eux-mêmes, donc toujours à jour. Seule la prose longue est lue dans les
sources Rust, où elle vit en commentaire de documentation (`///`) au-dessus de chaque service.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

from src.models import ParamSpec, ServiceSpec, SlotSpec

# `pub struct XService` ou `pub struct XService {` : le début de la déclaration d'un service.
_STRUCT = re.compile(r"^pub struct (\w+)\s*[;{]", re.MULTILINE)
# Les liens de la doc Rust : [`Machin`] ou [texte](lien) → texte lisible.
_RUST_LINK = re.compile(r"\[`([^`]+)`\](?:\([^)]*\))?")
_MD_LINK = re.compile(r"\[([^\]]+)\]\((?!http)[^)]*\)")


def _doc_above(source: str, position: int) -> str:
    """La prose `///` qui précède immédiatement `position`, sans les marqueurs."""
    lines = source[:position].splitlines()
    block: list[str] = []
    for line in reversed(lines):
        stripped = line.strip()
        if stripped.startswith("///"):
            block.append(stripped[3:].removeprefix(" "))
            continue
        if stripped.startswith("#[") or stripped == "":
            # Un attribut (ou une ligne vide avant lui) n'interrompt pas la doc.
            if stripped.startswith("#["):
                continue
            break
        break
    text = "\n".join(reversed(block))
    text = _RUST_LINK.sub(r"`\1`", text)
    return _MD_LINK.sub(r"\1", text).strip()


def _prose_by_struct(sources: list[Path]) -> dict[str, tuple[str, str]]:
    """Pour chaque `XService` : sa prose et le fichier où elle est écrite."""
    found: dict[str, tuple[str, str]] = {}
    for path in sources:
        text = path.read_text(encoding="utf-8")
        for match in _STRUCT.finditer(text):
            found[match.group(1)] = (_doc_above(text, match.start()), str(path))
    return found


# Les services dont le nom de struct ne se déduit pas de l'identifiant.
_SPECIAL_STRUCTS = {"dashboard": "DashBoardService"}


def _struct_name(service_id: str) -> list[str]:
    """Les noms de struct plausibles pour un identifiant de service (`loop` → `LoopService`)."""
    camel = "".join(part.capitalize() for part in re.split(r"[_\-]", service_id))
    names = [f"{camel}Service", camel]
    if service_id in _SPECIAL_STRUCTS:
        names.insert(0, _SPECIAL_STRUCTS[service_id])
    return names


def load_services(catalog: Path, sources: list[Path]) -> list[ServiceSpec]:
    """Le catalogue JSON, enrichi de la prose lue dans les sources."""
    entries = json.loads(catalog.read_text(encoding="utf-8"))
    prose = _prose_by_struct(sources)

    services: list[ServiceSpec] = []
    for entry in entries:
        doc, source_file = "", ""
        for name in _struct_name(entry["id"]):
            if name in prose:
                doc, source_file = prose[name]
                break
        services.append(
            ServiceSpec(
                id=entry["id"],
                class_name=entry["display_name"],
                display_name=entry["display_name"],
                description=entry["description"],
                kdoc=doc,
                parameters=[
                    ParamSpec(
                        name=param["name"],
                        type=param["type"],
                        required=param["required"],
                        default=param["default"],
                        description=param["description"],
                        variable_list=param["variable_list"],
                        expression=param["expression"],
                    )
                    for param in entry["parameters"]
                ],
                required_permissions=list(entry["required_permissions"]),
                requires_foreground=entry["requires_foreground"],
                slots=[
                    SlotSpec(
                        name=slot["name"],
                        label=slot["label"],
                        description=slot["description"],
                    )
                    for slot in entry["slots"]
                ],
                has_output=entry["has_output"],
                source_file=source_file,
            )
        )
    return sorted(services, key=lambda service: service.id)
