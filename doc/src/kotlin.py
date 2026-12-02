import re
import sys

from src.constants import make_resolver
from src.models import ParamSpec, ServiceSpec, SlotSpec
from src.tokens import (
    find_matching,
    read_string_literal,
    split_top_level,
)


def parse_type(v: str) -> str:
    m = re.search(r"(\w+)\s*$", v.strip())
    return m.group(1) if m else v.strip()


def parse_named_arg(a: str) -> tuple[str | None, str]:
    m = re.match(r"([A-Za-z_]\w*)\s*=(?!=)\s*(.*)$", a, re.DOTALL)
    if m:
        return m.group(1), m.group(2)
    return None, a


def parse_param_call(call: str, resolver) -> ParamSpec:
    open_idx = call.index("(")
    close_idx = find_matching(call, open_idx, "(", ")")
    args = split_top_level(call[open_idx + 1 : close_idx])
    ps = ParamSpec(name="")
    positional = []
    for a in args:
        a = a.strip()
        if not a:
            continue
        name, val = parse_named_arg(a)
        if name is None:
            positional.append(val)
            continue
        if name == "name":
            ps.name = resolver(val)
        elif name == "type":
            ps.type = parse_type(val)
        elif name == "required":
            ps.required = resolver(val) is True
        elif name == "defaultValue":
            ps.default = resolver(val)
        elif name == "description":
            ps.description = resolver(val)
        elif name == "variableList":
            ps.variable_list = resolver(val) is True
        elif name == "expression":
            ps.expression = resolver(val) is True
    if positional:
        ps.name = resolver(positional[0])
        if len(positional) > 1:
            ps.type = parse_type(positional[1])
        if len(positional) > 2:
            ps.required = resolver(positional[2]) is True
        if len(positional) > 3:
            ps.default = resolver(positional[3])
        if len(positional) > 4:
            ps.description = resolver(positional[4])
    return ps


def parse_param_entries(inner: str, resolver) -> list[ParamSpec]:
    result = []
    for entry in split_top_level(inner):
        entry = entry.strip()
        if entry.startswith("ParamSpec"):
            result.append(parse_param_call(entry, resolver))
    return result


def parse_param_list(
    src: str, start_after_equals: int, extra: dict, filename: str, resolver
) -> list[ParamSpec]:
    i = start_after_equals
    while i < len(src) and src[i].isspace():
        i += 1
    if not src.startswith("listOf", i):
        return []
    i += len("listOf")
    while i < len(src) and src[i].isspace():
        i += 1
    if i >= len(src) or src[i] != "(":
        return []
    end = find_matching(src, i, "(", ")")
    params = parse_param_entries(src[i + 1 : end], resolver)
    i = end + 1
    while True:
        while i < len(src) and src[i].isspace():
            i += 1
        if i >= len(src) or src[i] != "+":
            break
        i += 1
        while i < len(src) and src[i].isspace():
            i += 1
        m = re.match(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+", src[i:])
        if not m:
            break
        ref = m.group(0)
        i += len(ref)
        if ref in extra:
            params.extend(extra[ref])
        else:
            print(
                f"⚠  {filename}: référence non résolue « {ref} » "
                f"(fournir le fichier qui la déclare via --src)",
                file=sys.stderr,
            )
    return params


def parse_slot_list(src: str, start_after_equals: int, resolver) -> list[SlotSpec]:
    i = start_after_equals
    while i < len(src) and src[i].isspace():
        i += 1
    if not src.startswith("listOf", i):
        return []
    i += len("listOf")
    while i < len(src) and src[i].isspace():
        i += 1
    if i >= len(src) or src[i] != "(":
        return []
    end = find_matching(src, i, "(", ")")
    slots = []
    for entry in split_top_level(src[i + 1 : end]):
        entry = entry.strip()
        if not entry.startswith("SlotSpec"):
            continue
        oi = entry.index("(")
        ci = find_matching(entry, oi, "(", ")")
        args = split_top_level(entry[oi + 1 : ci])
        slot = SlotSpec(name="", label="")
        positional = []
        for a in args:
            name, val = parse_named_arg(a.strip())
            if name is None:
                positional.append(val)
            elif name == "name":
                slot.name = resolver(val)
            elif name == "label":
                slot.label = resolver(val)
            elif name == "description":
                slot.description = resolver(val)
        if positional:
            slot.name = resolver(positional[0])
            if len(positional) > 1:
                slot.label = resolver(positional[1])
            if len(positional) > 2:
                slot.description = resolver(positional[2])
        slots.append(slot)
    return slots


def detect_output(body: str) -> bool:
    for m in re.finditer(r"ServiceResult\.Success\s*\(", body):
        open_idx = m.end() - 1
        end = find_matching(body, open_idx, "(", ")")
        inner = body[open_idx + 1 : end].strip()
        if not inner:
            continue
        if inner.startswith("output"):
            if "=" in inner:
                val = inner.split("=", 1)[1].strip()
                if val and val != "null":
                    return True
        elif inner != "null":
            return True
    return False


def parse_service_body(
    body: str, class_name: str, filename: str, extra: dict, resolver
) -> ServiceSpec | None:
    # id : littéral, `= ID` (constante du companion), ou `: String = …`
    id_m = re.search(r"override\s+val\s+id(?:\s*:\s*\w+)?\s*=\s*([^\n;]+)", body)
    if not id_m:
        return None
    id_val = resolver(id_m.group(1))
    if not isinstance(id_val, str) or not id_val:
        return None

    svc = ServiceSpec(id=id_val, class_name=class_name, source_file=filename)

    for re_name, attr in (
        ("displayName", "display_name"),
        ("description", "description"),
    ):
        m = re.search(
            rf"override\s+val\s+{re_name}(?:\s*:\s*\w+)?\s*=\s*([^\n;]+)", body
        )
        if m:
            v = resolver(m.group(1))
            if isinstance(v, str):
                setattr(svc, attr, v)

    pm = re.search(r"override\s+val\s+parameters\s*=\s*", body)
    if pm:
        svc.parameters = parse_param_list(body, pm.end(), extra, filename, resolver)

    permm = re.search(r"override\s+val\s+requiredPermissions\s*=\s*listOf\(", body)
    if permm:
        end = find_matching(body, permm.end() - 1, "(", ")")
        for p in split_top_level(body[permm.end() : end]):
            p = p.strip()
            if p:
                svc.required_permissions.append(
                    p.replace("Manifest.permission.", "android.permission.")
                )

    fg = re.search(r"override\s+val\s+requiresForeground\s*=\s*(true|false)", body)
    svc.requires_foreground = bool(fg) and fg.group(1) == "true"

    sm = re.search(r"override\s+val\s+slots\s*=\s*", body)
    if sm:
        svc.slots = parse_slot_list(body, sm.end(), resolver)

    svc.has_output = detect_output(body)
    return svc


def extract_kdoc_before(raw_src: str, pos: int) -> str:
    before = raw_src[:pos]
    end = before.rfind("*/")
    if end == -1:
        return ""
    start = before.rfind("/**", 0, end)
    if start == -1:
        return ""
    between = before[end + 2 :]
    if not re.match(r"^\s*(?:@\w+[^\n]*\n\s*)*$", between):
        return ""
    body = before[start + 3 : end]
    lines = [re.sub(r"^\s*\*\s?", "", line) for line in body.split("\n")]
    return "\n".join(lines).strip()


def find_kdoc_for_class(raw_src: str, class_name: str) -> str:
    for m in re.finditer(rf"\bclass\s+{re.escape(class_name)}\b", raw_src):
        i, depth, j = m.end(), 0, m.end()
        while j < len(raw_src):
            c = raw_src[j]
            if c == '"':
                try:
                    _, j = read_string_literal(raw_src, j)
                except ValueError:
                    break
                continue
            if c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
            elif c == "{" and depth == 0:
                header = raw_src[i:j]
                if re.search(r"\bNextService\b", header):
                    return extract_kdoc_before(raw_src, m.start())
                break
            j += 1
    return ""


def extract_services(
    clean_src: str,
    raw_src: str,
    filename: str,
    extra: dict,
    global_raw: dict,
    global_qualified: dict,
) -> list[ServiceSpec]:
    services = []
    resolver = make_resolver(
        clean_src, global_raw, global_qualified, warn_prefix=filename
    )
    for m in re.finditer(r"\bclass\s+(\w+)\b", clean_src):
        class_name = m.group(1)
        i, depth, j = m.end(), 0, m.end()
        body_start = -1
        while j < len(clean_src):
            c = clean_src[j]
            if c == '"':
                try:
                    _, j = read_string_literal(clean_src, j)
                except ValueError:
                    break
                continue
            if c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
            elif c == "{" and depth == 0:
                body_start = j
                break
            j += 1
        if body_start == -1:
            continue
        header = clean_src[i:body_start]
        if not re.search(r"\bNextService\b", header):
            continue
        try:
            body_end = find_matching(clean_src, body_start, "{", "}")
        except ValueError:
            continue
        body = clean_src[body_start + 1 : body_end]
        svc = parse_service_body(body, class_name, filename, extra, resolver)
        if svc:
            svc.kdoc = find_kdoc_for_class(raw_src, class_name)
            services.append(svc)
    return services


def scan_extra_param_lists(
    clean_sources: dict, global_raw: dict, global_qualified: dict
) -> dict:
    result = {}
    for src in clean_sources.values():
        resolver = make_resolver(src, global_raw, global_qualified)
        for m in re.finditer(r"\b(object|class)\s+(\w+)\b[^{]*\{", src):
            obj_name = m.group(2)
            try:
                end = find_matching(src, m.end() - 1, "{", "}")
            except ValueError:
                continue
            body = src[m.end() : end]
            for vm in re.finditer(r"\bval\s+(\w+)\s*=\s*listOf\(", body):
                list_open = vm.end() - 1
                try:
                    list_end = find_matching(body, list_open, "(", ")")
                except ValueError:
                    continue
                result[f"{obj_name}.{vm.group(1)}"] = parse_param_entries(
                    body[list_open + 1 : list_end], resolver
                )
    return result
