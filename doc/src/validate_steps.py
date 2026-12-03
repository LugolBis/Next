#!/usr/bin/env python3
"""Valide un fichier JSON d'étapes Next contre assets/services.json.

Usage : python scripts/validate_steps.py <fichier.json>

Le fichier contient une étape (objet) ou une liste d'étapes. Les étapes imbriquées
dans les slots sont vérifiées récursivement.
Code retour : 0 = valide (warnings possibles), 1 = erreurs, 2 = fichier illisible.
"""

from __future__ import annotations

import json
import re
import sys
import uuid
from pathlib import Path

CATALOG = Path(__file__).resolve().parent.parent / "assets" / "services.json"
STEP_KEYS = {"id", "serviceId", "params", "outputVariable", "slots"}
PLACEHOLDER = re.compile(r"^<[A-Za-z0-9_|-]+>$")


def is_uuid4(value: object) -> bool:
    if not isinstance(value, str):
        return False
    try:
        parsed = uuid.UUID(value)
    except ValueError:
        return False
    return parsed.version == 4 and str(parsed) == value.lower()


def validate_step(step, catalog, path, seen_ids, errors, warnings) -> None:
    if not isinstance(step, dict):
        errors.append(f"{path}: l'étape doit être un objet JSON")
        return

    for key in sorted(set(step) - STEP_KEYS):
        warnings.append(f"{path}: clé inconnue '{key}'")

    step_id = step.get("id")
    if not is_uuid4(step_id):
        errors.append(f"{path}.id: UUID v4 attendu (reçu {step_id!r})")
    elif step_id.lower() in seen_ids:
        errors.append(f"{path}.id: UUID déjà utilisé ({step_id})")
    else:
        seen_ids.add(step_id.lower())

    service_id = step.get("serviceId")
    svc = catalog.get(service_id)
    if svc is None:
        errors.append(f"{path}.serviceId: service inconnu {service_id!r}")
        return

    params = step.get("params")
    if not isinstance(params, dict):
        errors.append(
            f"{path}.params: objet attendu (utiliser {{}} si aucun paramètre)"
        )
        params = {}
    known = {p["name"]: p for p in svc["parameters"]}
    for name, value in params.items():
        where = f"{path}.params.{name}"
        if name not in known:
            errors.append(f"{where}: paramètre inconnu pour le service '{service_id}'")
        if not isinstance(value, str):
            errors.append(
                f"{where}: les valeurs doivent être des chaînes (reçu {type(value).__name__})"
            )
        elif PLACEHOLDER.match(value):
            errors.append(f"{where}: placeholder non remplacé ({value})")
    for name, p in known.items():
        if p["required"] and p["default"] is None and name not in params:
            errors.append(f"{path}.params: paramètre obligatoire manquant '{name}'")

    out_var = step.get("outputVariable")
    if out_var is not None:
        if not isinstance(out_var, str):
            errors.append(f"{path}.outputVariable: chaîne ou null attendu")
        elif PLACEHOLDER.match(out_var):
            errors.append(
                f"{path}.outputVariable: placeholder non remplacé ({out_var})"
            )
        else:
            if out_var.startswith("$"):
                warnings.append(
                    f"{path}.outputVariable: nom sans '$' attendu (reçu {out_var!r})"
                )
            if not svc["has_output"]:
                warnings.append(
                    f"{path}.outputVariable: '{service_id}' ne produit pas de sortie"
                )

    slots = step.get("slots")
    if slots is None:
        return
    if not isinstance(slots, dict):
        errors.append(f"{path}.slots: objet attendu")
        return
    declared = {s["name"] for s in svc["slots"]}
    for slot_name, children in slots.items():
        where = f"{path}.slots.{slot_name}"
        if slot_name not in declared:
            errors.append(
                f"{where}: slot inconnu pour '{service_id}' (attendus : {sorted(declared)})"
            )
        elif not isinstance(children, list):
            errors.append(f"{where}: liste d'étapes attendue")
        else:
            for i, child in enumerate(children):
                validate_step(
                    child, catalog, f"{where}[{i}]", seen_ids, errors, warnings
                )


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__)
        return 2
    try:
        data = json.loads(Path(argv[1]).read_text(encoding="utf-8"))
        catalog = {s["id"]: s for s in json.loads(CATALOG.read_text(encoding="utf-8"))}
    except (OSError, json.JSONDecodeError) as exc:
        print(f"Lecture impossible : {exc}")
        return 2

    steps = data if isinstance(data, list) else [data]
    errors: list[str] = []
    warnings: list[str] = []
    seen_ids: set[str] = set()
    for i, step in enumerate(steps):
        label = f"steps[{i}]" if isinstance(data, list) else "step"
        validate_step(step, catalog, label, seen_ids, errors, warnings)

    for message in errors:
        print(f"ERREUR  {message}")
    for message in warnings:
        print(f"WARNING {message}")
    print(f"{len(errors)} erreur(s), {len(warnings)} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
