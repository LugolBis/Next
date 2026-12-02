import re
import sys

from src.tokens import find_matching, read_string_literal

_CONST_RE = re.compile(
    r'\b(?:const\s+)?val\s+(\w+)\s*(?::\s*[\w<>?., ]+\s*)?=\s*"((?:\\.|[^"\\])*)"'
)

# Regex tolérante : match `val X = <expr>` en début de ligne ou après `{`, `}`, `;`,
# avec préfixes `override`, `const`, `private`, `internal`… ; `[^\n=]+` pour le type.
_VAL_RE = re.compile(
    r"(?:^|[;{}\n])\s*(?:[a-z]+\s+)*val\s+(\w+)\s*(?::[^\n=]+)?=\s*([^\n;]+)",
    re.MULTILINE,
)


def collect_raw_constants(clean_src: str) -> dict[str, str]:
    """Toutes les `val NAME = <expr brute>` d'un fichier (valeur non résolue)."""
    return {m.group(1): m.group(2).strip() for m in _VAL_RE.finditer(clean_src)}


def build_global_constants(
    clean_sources: dict,
) -> tuple[dict[str, str], dict[str, str]]:
    """
    Index global des constantes, en deux vues :

      global_raw       : `NAME` -> expr brute (top-level, ou fallback depuis un objet)
      global_qualified : `Obj.NAME` -> expr brute (constantes d'un `object`/`class`,
                         y compris `companion object` — préfixées par la classe externe,
                         ce qui correspond à l'accès Kotlin `Outer.CONST`).
    """
    raw, qualified = {}, {}
    for src in clean_sources.values():
        # 1) Top-level
        for name, expr in collect_raw_constants(src).items():
            raw.setdefault(name, expr)

        # 2) Membres d'un object/class (y compris via companion object)
        for m in re.finditer(r"\b(object|class)\s+(\w+)\b[^{]*\{", src):
            obj = m.group(2)
            try:
                end = find_matching(src, m.end() - 1, "{", "}")
            except ValueError:
                continue
            body = src[m.end() : end]

            def _harvest(inner: str) -> None:
                for vm in _VAL_RE.finditer(inner):
                    name, expr = vm.group(1), vm.group(2).strip()
                    qualified.setdefault(f"{obj}.{name}", expr)  # noqa: B023
                    raw.setdefault(name, expr)

            _harvest(body)
            # `companion object [Name] { ... }` : les constantes sont accessibles via Outer.CONST
            for cm in re.finditer(r"\bcompanion\s+object\b[^{]*\{", body):
                try:
                    cend = find_matching(body, cm.end() - 1, "{", "}")
                except ValueError:
                    continue
                _harvest(body[cm.end() : cend])
    return raw, qualified


def make_resolver(
    clean_src: str,
    global_raw: dict[str, str],
    global_qualified: dict[str, str],
    warn_prefix: str = "",
):
    """
    Retourne `resolve(expr) -> str | bool | None`.
    Résout les chaînes de références (`PARAM` → `BiNames.PARAM_VARIABLES` → `"variables_a_stocker"`).
    Émet un warning si une référence qualifiée n'est pas trouvée (fichier absent de `--src`).
    """
    local = collect_raw_constants(clean_src)
    warned: set[str] = set()

    def resolve(v: str, depth: int = 0):
        if depth > 15:
            return v
        v = v.strip().rstrip(";").strip()
        if not v:
            return v
        if v == "true":
            return True
        if v == "false":
            return False
        if v == "null":
            return None
        if v.startswith('"'):
            try:
                return read_string_literal(v, 0)[0]
            except ValueError:
                return v

        if not re.fullmatch(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*", v):
            return v  # expression quelconque : laisser tel quel

        key = v
        if key in local:  # 1. constante locale
            return resolve(local[key], depth + 1)
        if key in global_qualified:  # 2. `Obj.NAME` global
            return resolve(global_qualified[key], depth + 1)
        if "." not in key and key in global_raw:  # 3. `NAME` non qualifié global
            return resolve(global_raw[key], depth + 1)
        if "." in key:  # 4. fallback sur le dernier segment
            short = key.rsplit(".", 1)[-1]
            if short in local:
                return resolve(local[short], depth + 1)
            if short in global_raw:
                return resolve(global_raw[short], depth + 1)

        if warn_prefix and key not in warned:  # 5. non résolu → warning explicite
            print(
                f"⚠  {warn_prefix}: référence non résolue « {key} » "
                f"— ajoutez le fichier qui la déclare via --src",
                file=sys.stderr,
            )
            warned.add(key)
        return key

    return resolve
