"""Authored prose, read the way it was written."""

def clean(raw):
    """Authored prose as it was written: the common indentation of a
    triple-quoted string's continuation lines and its surrounding blank lines
    dropped, interior breaks kept. None for text that says nothing.

    Args:
      raw: the text, or None.

    Examples:

    ```python
    doc = clean(doc)
    ```
    """
    if raw == None:
        return None
    if type(raw) != "string":
        fail("documentation must be a string")
    lines = raw.split("\n")
    rest = lines[1:]
    indents = [len(line) - len(line.lstrip()) for line in rest if line.strip()]
    indent = min(indents) if indents else 0
    out = [lines[0].strip()] + [line[indent:].rstrip() if len(line) > indent else "" for line in rest]
    kept = [i for i, line in enumerate(out) if line]
    return "\n".join(out[kept[0]:kept[-1] + 1]) if kept else None
