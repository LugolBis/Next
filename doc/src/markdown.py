import json

from src.models import ServiceSpec


def build_example(svc: ServiceSpec) -> dict:
    params = {}
    for p in svc.parameters:
        if p.required and p.default is None:
            ph = {
                "INT": "<int>",
                "DECIMAL": "<decimal>",
                "BOOLEAN": "<true|false>",
            }.get(p.type, f"<{p.name}>")
            params[p.name] = ph
        elif p.default is not None:
            params[p.name] = p.default
    step = {
        "id": "<uuid-v4>",
        "serviceId": svc.id,
        "params": params,
        "outputVariable": f"<{svc.id.upper()}_OUTPUT>" if svc.has_output else None,
    }
    if svc.slots:
        step["slots"] = {s.name: [] for s in svc.slots}
    return step


def render_service(svc: ServiceSpec) -> list[str]:
    out = [f"### `{svc.id}` — {svc.display_name}", ""]
    desc = svc.kdoc or svc.description
    if desc:
        out.append(desc.strip())
        out.append("")
    out.append(
        f"- **requiresForeground** : {'oui' if svc.requires_foreground else 'non'}"
    )
    if svc.required_permissions:
        out.append(
            f"- **Permissions Android** : "
            f"{', '.join(f'`{p}`' for p in svc.required_permissions)}"
        )
    out.append(
        f"- **Produit une sortie** : "
        f"{'oui — la stocker via `outputVariable`' if svc.has_output else 'non'}"
    )
    out.append("")

    if svc.parameters:
        out.append("| Paramètre | Type | Obligatoire | Défaut | Description |")
        out.append("|-----------|------|-------------|--------|-------------|")
        for p in svc.parameters:
            flags = ""
            if p.variable_list:
                flags += " *(liste de variables)*"
            if p.expression:
                flags += " *(expression)*"
            desc_p = (p.description + flags).strip() or "—"
            default = f"`{p.default}`" if p.default is not None else "—"
            out.append(
                f"| `{p.name}` | {p.type} | {'oui' if p.required else 'non'} "
                f"| {default} | {desc_p} |"
            )
        out.append("")
    else:
        out.append("*Aucun paramètre.*")
        out.append("")

    if svc.slots:
        out.append("**Slots (étapes imbriquées)** :")
        out.append("")
        for s in svc.slots:
            line = f"- `{s.name}` — {s.label}"
            if s.description:
                line += f" : {s.description}"
            out.append(line)
        out.append("")

    out.append("**Exemple :**")
    out.append("")
    out.append("```json")
    out.append(json.dumps(build_example(svc), ensure_ascii=False, indent=2))
    out.append("```")
    out.append("")
    return out


def render_markdown(services: list[ServiceSpec]) -> str:
    lines = [
        "# Skill — Générer des étapes JSON pour les services Next",
        "",
        (
            "Ce document décrit l'API de chaque service Next. Il est destiné à une IA "
            "(ou un développeur) qui doit produire des fichiers JSON valides représentant "
            "une étape d'activity."
        ),
        "",
        "## Format d'une étape",
        "",
        "```json",
        "{",
        '  "id": "<uuid v4 unique, généré aléatoirement par étape>",',
        '  "serviceId": "<identifiant du service>",',
        '  "params": { "<nom>": "<valeur texte>", "...": "..." },',
        '  "outputVariable": "<nom de variable>" | null,',
        '  "slots": { "<slot>": [<étapes>] }  // UNIQUEMENT services « bloc »',
        "}",
        "```",
        "",
        "**Règles :**",
        "- `params` : toutes les valeurs sont des **chaînes** (même pour INT / DECIMAL / BOOLEAN).",
        '  - entier `"5"`, décimal `"0.5"`, booléen `"true"` / `"false"`.',
        "- `$NOM` dans une valeur référence la variable `NOM` (substituée avant l'exécution).",
        "- `id` : **UUID v4 unique** — généré aléatoirement, jamais réutilisé entre étapes.",
        (
            "- `outputVariable` : si non `null` **et** si le service produit une sortie, "
            "elle y est stockée."
        ),
        (
            "- Paramètre **variableList** : valeur = tableau JSON de noms de variables "
            '(ex. `["$T0", "$T1"]`).'
        ),
        (
            "- Paramètre **expression** : valeur = expression Kotlin-like à analyser "
            '(ex. `"$I >= 5 && time($T1) - time($T0) < 3000"`).'
        ),
        "",
        "## Services disponibles",
        "",
    ]
    for svc in services:
        lines.extend(render_service(svc))
    return "\n".join(lines)
