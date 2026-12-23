"""
Génère un Skill Agent (format SKILL.md d'Anthropic) à partir des ServiceSpec.

Arborescence produite :
    <out_dir>/<name>/
    ├── SKILL.md                      frontmatter + workflow + format d'une étape + index
    ├── references/services/<id>.md   une fiche par service (lue à la demande)
    ├── assets/services.json          catalogue machine-readable (lu par le validateur)
    └── scripts/validate_steps.py     validateur de JSON d'étapes (copié depuis ce dossier)

Entrypoint : write_skill(services, "build/skills")
"""

from __future__ import annotations

import json
import re
import shutil
import warnings
from pathlib import Path

from src.models import ParamSpec, ServiceSpec

SKILL_NAME = "next-activity-steps"

# Contraintes du format Agent Skills.
MAX_NAME = 64
MAX_DESCRIPTION = 1024
MAX_SKILL_LINES = 500
MAX_REFERENCE_LINES = 300
RESERVED_WORDS = ("anthropic", "claude")
_NAME_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")

_DESCRIPTION_HEAD = (
    "Génère et valide des étapes JSON (id, serviceId, params, outputVariable, slots) "
    "pour les activities de l'application Next (Android et navigateur), à partir du catalogue de "
    "services Next. À utiliser dès que l'utilisateur veut créer, modifier, compléter "
    "ou vérifier une activity, une étape ou un enchaînement d'étapes Next, même "
    "s'il ne nomme aucun service."
)


# Helpers de mise en forme Markdown
def _cell(text: str) -> str:
    """Rend un texte sûr pour une cellule de tableau (pas de saut de ligne ni de `|`)."""
    return " ".join(str(text).split()).replace("|", "\\|") or "—"


def _code(text: str) -> str:
    """Code inline, robuste aux backticks présents dans le texte."""
    fence = "``" if "`" in text else "`"
    pad = " " if text.startswith("`") or text.endswith("`") else ""
    return f"{fence}{pad}{text}{pad}{fence}"


def _flatten_headings(text: str) -> str:
    """Transforme les titres d'un KDoc en gras pour ne pas casser la hiérarchie de la fiche."""
    out, in_code = [], False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            in_code = not in_code
        elif not in_code and re.match(r"^#{1,6}\s+", line):
            out += [re.sub(r"^#{1,6}\s+(.*)$", r"**\1**", line), ""]
            continue
        out.append(line)
    return "\n".join(out)


def _summary(svc: ServiceSpec, limit: int = 160) -> str:
    """Résumé d'une ligne pour l'index : première phrase de description (ou du KDoc)."""
    text = " ".join((svc.description or svc.kdoc).split())
    match = re.match(r"(.+?[.!?])(\s|$)", text)
    sentence = match.group(1) if match else text
    if len(sentence) > limit:
        sentence = sentence[: limit - 1].rstrip() + "…"
    return sentence


def _slug(service_id: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]", "_", service_id)


def _yes_no(value: bool) -> str:
    return "oui" if value else "non"


# Exemple d'étape
def _placeholder(p: ParamSpec) -> str:
    if p.variable_list:
        # Les valeurs de `params` sont toujours des chaînes : le tableau est sérialisé.
        return json.dumps(["$VAR_1", "$VAR_2"])
    if p.expression:
        return "<expression>"
    return {
        "INT": "<int>",
        "DECIMAL": "<decimal>",
        "BOOLEAN": "<true|false>",
    }.get(p.type, f"<{p.name}>")


def build_example(svc: ServiceSpec) -> dict:
    params = {}
    for p in svc.parameters:
        if p.required and p.default is None:
            params[p.name] = _placeholder(p)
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


# Fiche d'un service  ->  references/services/<id>.md
def render_service_page(svc: ServiceSpec) -> str:
    title = _code(svc.id) + (f" — {svc.display_name}" if svc.display_name else "")
    out = [f"# {title}", ""]

    desc = svc.kdoc or svc.description
    if desc.strip():
        out += [_flatten_headings(desc.strip()), ""]

    out += ["## Caractéristiques", ""]
    out.append(f"- **requiresForeground** : {_yes_no(svc.requires_foreground)}")
    if svc.required_permissions:
        perms = ", ".join(_code(p) for p in svc.required_permissions)
        out.append(f"- **Permissions** : {perms}")
    if svc.has_output:
        out.append("- **Produit une sortie** : oui — la stocker via `outputVariable`")
    else:
        out.append("- **Produit une sortie** : non — laisser `outputVariable` à `null`")
    out.append("")

    out += ["## Paramètres", ""]
    if svc.parameters:
        out.append("| Paramètre | Type | Obligatoire | Défaut | Description |")
        out.append("|-----------|------|-------------|--------|-------------|")
        for p in svc.parameters:
            flags = ""
            if p.variable_list:
                flags += " *(liste de variables)*"
            if p.expression:
                flags += " *(expression)*"
            if p.default is None:
                default = "—"
            else:
                default = _cell(_code(p.default) if p.default != "" else '`""`')
            out.append(
                f"| {_code(p.name)} | {_cell(p.type)} | {_yes_no(p.required)} "
                f"| {default} | {_cell(p.description + flags)} |"
            )
    else:
        out.append('Aucun paramètre : utiliser `"params": {}`.')
    out.append("")

    if svc.slots:
        out += [
            "## Slots (étapes imbriquées)",
            "",
            "Chaque slot contient une liste d'étapes, au même format que l'étape parente.",
            "",
        ]
        for s in svc.slots:
            line = f"- {_code(s.name)} — {s.label}"
            if s.description:
                line += f" : {s.description}"
            out.append(line)
        out.append("")

    out += [
        "## Exemple",
        "",
        "```json",
        json.dumps(build_example(svc), ensure_ascii=False, indent=2),
        "```",
        "",
    ]
    return "\n".join(out)


# SKILL.md
def build_description(services: list[ServiceSpec]) -> str:
    """Description du frontmatter : quoi + quand, complétée des ids de services (≤ 1024 car.)."""
    suffix = " Services couverts : "
    budget = MAX_DESCRIPTION - len(_DESCRIPTION_HEAD) - len(suffix) - 2
    shown, used = [], 0
    for svc in services:
        cost = len(svc.id) + (2 if shown else 0)
        if used + cost > budget:
            break
        shown.append(svc.id)
        used += cost
    if not shown:
        return _DESCRIPTION_HEAD
    tail = ", ".join(shown) + ("…" if len(shown) < len(services) else ".")
    return _DESCRIPTION_HEAD + suffix + tail


def render_skill_md(services: list[ServiceSpec], name: str = SKILL_NAME) -> str:
    description = build_description(services)
    lines = [
        "---",
        f"name: {name}",
        f"description: {json.dumps(description, ensure_ascii=False)}",
        "---",
        "",
        "# Étapes JSON pour les services Next",
        "",
        (
            "Une *activity* Next est une suite d'étapes ; chaque étape appelle un service avec "
            "des paramètres. Ce skill donne le format d'une étape et une fiche par service."
        ),
        "",
        "## Workflow",
        "",
        "1. Repérer dans l'[index des services](#index-des-services) ceux dont l'activity a besoin.",
        (
            "2. Lire la fiche de chaque service retenu **avant** d'écrire son étape : les noms, "
            "types et paramètres obligatoires y sont définis, et les deviner produit des étapes invalides."
        ),
        "3. Écrire les étapes au format ci-dessous.",
        (
            "4. Si l'exécution de code est disponible, valider le résultat avec "
            "`python scripts/validate_steps.py <fichier.json>` et corriger jusqu'à zéro erreur."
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
        "",
        (
            "- `params` : toutes les valeurs sont des **chaînes**, même pour INT / DECIMAL / BOOLEAN "
            '(entier `"5"`, décimal `"0.5"`, booléen `"true"` / `"false"`). '
            "Un paramètre facultatif sans défaut peut être omis."
        ),
        (
            "- `$NOM` dans une valeur référence la variable `NOM` (substituée avant l'exécution). "
            "`outputVariable` est le nom nu : `NOM`, sans `$`."
        ),
        (
            "- `id` : **UUID v4 unique** dans toute l'activity, étapes imbriquées comprises, jamais "
            "réutilisé. Les UUID écrits à la main se répètent ou sont invalides : les générer avec "
            'du code (`python -c "import uuid; print(uuid.uuid4())"`) quand c\'est possible.'
        ),
        (
            "- `outputVariable` : si non `null` **et** si le service produit une sortie, "
            "elle y est stockée. Sinon, laisser `null`."
        ),
        (
            "- Paramètre **variableList** : valeur = chaîne contenant un tableau JSON de **noms** de "
            'variables (ex. `"[\\"$T0\\", \\"$T1\\"]"`). Le moteur ne les substitue pas : le service '
            "lit leurs valeurs dans le contexte d'exécution."
        ),
        (
            "- Paramètre **expression** : valeur = expression du petit langage de Next à analyser "
            '(ex. `"$I >= 5 && time($T1) - time($T0) < 3000"`).'
        ),
        (
            "- `slots` : chaque slot est une liste d'étapes du même format (récursif). "
            "Omettre `slots` pour les services sans slot."
        ),
        "",
        "## Index des services",
        "",
        "Ouvrir la fiche d'un service pour connaître ses paramètres, ses slots et un exemple.",
        "",
        "| Service | Nom | Rôle | Sortie | Slots |",
        "|---------|-----|------|--------|-------|",
    ]
    for svc in services:
        slots = ", ".join(_code(s.name) for s in svc.slots) or "—"
        lines.append(
            f"| [{_code(svc.id)}](references/services/{_slug(svc.id)}.md) "
            f"| {_cell(svc.display_name)} | {_cell(_summary(svc))} "
            f"| {_yes_no(svc.has_output)} | {_cell(slots)} |"
        )
    lines.append("")
    return "\n".join(lines)


# Catalogue machine-readable (pour le validateur)
def render_catalog(services: list[ServiceSpec]) -> str:
    catalog = [
        {
            "id": svc.id,
            "has_output": svc.has_output,
            "parameters": [
                {
                    "name": p.name,
                    "type": p.type,
                    "required": p.required,
                    "default": p.default,
                    "variable_list": p.variable_list,
                    "expression": p.expression,
                }
                for p in svc.parameters
            ],
            "slots": [{"name": s.name} for s in svc.slots],
        }
        for svc in services
    ]
    return json.dumps(catalog, ensure_ascii=False, indent=2) + "\n"


# Assemblage, validation, écriture
def render_skill(services: list[ServiceSpec], name: str = SKILL_NAME) -> dict[str, str]:
    """Retourne {chemin relatif: contenu} pour tout le skill, sauf le script de validation."""
    services = sorted(services, key=lambda s: s.id)
    files = {
        "SKILL.md": render_skill_md(services, name),
        "assets/services.json": render_catalog(services),
    }
    for svc in services:
        files[f"references/services/{_slug(svc.id)}.md"] = render_service_page(svc)
    _validate(files, services, name)
    return files


def _validate(files: dict[str, str], services: list[ServiceSpec], name: str) -> None:
    """Refuse ce que le format interdit (erreur) et signale ce qui s'en approche (warning)."""
    if len(name) > MAX_NAME or not _NAME_RE.match(name):
        raise ValueError(
            f"name invalide {name!r} : 1-{MAX_NAME} caractères, minuscules/chiffres/tirets, "
            "sans tiret en début, en fin ou doublé"
        )
    if any(word in name for word in RESERVED_WORDS):
        raise ValueError(f"name {name!r} contient un mot réservé {RESERVED_WORDS}")

    description = build_description(services)
    if not description or len(description) > MAX_DESCRIPTION:
        raise ValueError(f"description vide ou > {MAX_DESCRIPTION} caractères")
    if re.search(r"[<>]", description):
        raise ValueError("la description ne doit pas contenir de balises XML (< ou >)")

    ids = [s.id for s in services]
    if len(set(ids)) != len(ids):
        dup = sorted({i for i in ids if ids.count(i) > 1})
        raise ValueError(f"serviceId en double : {dup}")
    slugs = [_slug(i) for i in ids]
    if len(set(slugs)) != len(slugs):
        raise ValueError("deux serviceId donnent le même nom de fichier de fiche")

    n_lines = files["SKILL.md"].count("\n") + 1
    if n_lines > MAX_SKILL_LINES:
        warnings.warn(
            f"SKILL.md fait {n_lines} lignes (> {MAX_SKILL_LINES}) : "
            "regrouper l'index par catégorie dans references/",
            stacklevel=2,
        )
    for path, content in files.items():
        if (
            path.startswith("references/")
            and content.count("\n") + 1 > MAX_REFERENCE_LINES
        ):
            warnings.warn(
                f"{path} dépasse {MAX_REFERENCE_LINES} lignes : ajouter une table des matières"
            )


def write_skill(
    services: list[ServiceSpec], out_dir: str | Path, name: str = SKILL_NAME
) -> Path:
    """Écrit le skill dans <out_dir>/<name>/ et retourne ce dossier.

    `references/services/` est vidé avant écriture pour ne pas garder les fiches
    de services supprimés du code source.
    """
    files = render_skill(services, name)
    root = Path(out_dir) / name
    shutil.rmtree(root / "references" / "services", ignore_errors=True)
    for rel, content in files.items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8", newline="\n")

    # SKILL.md dit à l'agent de lancer `scripts/validate_steps.py` : il faut donc l'y mettre.
    scripts = root / "scripts"
    scripts.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(Path(__file__).resolve().parent / "validate_steps.py", scripts / "validate_steps.py")

    return root
