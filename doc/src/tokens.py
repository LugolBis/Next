def read_string_literal(s: str, start: int) -> tuple[str, int]:
    assert s[start] == '"', f"expected '\"', got {s[start]!r}"
    i, buf = start + 1, []
    while i < len(s):
        c = s[i]
        if c == "\\":
            nxt = s[i + 1] if i + 1 < len(s) else ""
            m = {
                "n": "\n",
                "t": "\t",
                "r": "\r",
                '"': '"',
                "\\": "\\",
                "$": "$",
                "'": "'",
            }
            if nxt in m:
                buf.append(m[nxt])
                i += 2
                continue
            if nxt == "u" and i + 6 <= len(s):
                buf.append(chr(int(s[i + 2 : i + 6], 16)))
                i += 6
                continue
            buf.append(nxt)
            i += 2
            continue
        if c == '"':
            return "".join(buf), i + 1
        buf.append(c)
        i += 1
    raise ValueError("Littéral chaîne non terminé")


def strip_comments(src: str, path: str) -> str:
    out, i, n = [], 0, len(src)
    while i < n:
        if src[i] == '"':
            try:
                _, j = read_string_literal(src, i)
                out.append(src[i:j])
                i = j
                continue
            except Exception:  # noqa: BLE001
                print(f"\n\nError [{path}] at index={i} : read_string_literal failed\n")
                i = len(src) - 1
                continue
        if src[i : i + 2] == "//":
            j = src.find("\n", i)
            i = n if j == -1 else j
            continue
        if src[i : i + 2] == "/*":
            j = src.find("*/", i + 2)
            i = n if j == -1 else j + 2
            continue
        out.append(src[i])
        i += 1
    return "".join(out)


def find_matching(s: str, start: int, oc: str, cc: str) -> int:
    assert s[start] == oc
    depth, i = 0, start
    while i < len(s):
        c = s[i]
        if c == '"':
            _, i = read_string_literal(s, i)
            continue
        if c == oc:
            depth += 1
        elif c == cc:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError(f"Pas de {cc!r} correspondant à l'index {start}")


def split_top_level(s: str, sep: str = ",") -> list[str]:
    parts, cur, depth, i = [], [], 0, 0
    while i < len(s):
        c = s[i]
        if c == '"':
            j = read_string_literal(s, i)[1]
            cur.append(s[i:j])
            i = j
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        if c == sep and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(c)
        i += 1
    if cur:
        parts.append("".join(cur))
    return parts
