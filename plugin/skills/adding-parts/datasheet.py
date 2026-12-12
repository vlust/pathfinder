"""Keep a part's datasheet in its library, converted so it can be read and
grepped.

    python3 -I datasheet.py <url-or-file> --into <library> --mpn <mpn> [--family <family>] [--pages 3,7]

writes `<library>/<family>/<mpn>/datasheets/` with --family. Without it,
reuse a unique existing part folder or use `<library>/datasheets/<mpn>/`.

- the original: `source.pdf`, `source.html` for a product page, or
  `rows.json` for the rows a browser recipe read (`browser/*.js`);
- `source.md`, the original as markdown (markitdown, or a table of the rows);
- `layout.txt` for a PDF, `pdftotext -layout`, which keeps wide tables'
  columns apart where markdown runs them together;
- `pages/page-N.png` for each page `--pages` names: drawings, which no text
  tool reads;
- `source.json`: the url, the day it was fetched, the original's sha256,
  the mpn, the tools and their versions.

The folder is named by the part's `mpn`, so a tool that has the part finds
its datasheet. Run again with only `--pages` to render more pages of the
kept PDF; run on the same document again to convert it anew; a different
document replaces the kept one only with `--replace`.

Works on a local file with no network: pass the link it came from as
`--url`, since a type's `Datasheet(...)` needs one.

What is downloaded is untrusted data. Nothing here runs anything from it:
the converters parse it, in an empty working directory, and Python is run
isolated (`-I` for this script, PYTHONSAFEPATH for markitdown) so no file
beside the data is imported as code. A decision in #52: this is a script
beside the skill, not a `pf` command, because it drives Python and poppler
tools that the kernel has no business depending on.
"""

import argparse
import datetime
import hashlib
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import urllib.parse

# Pinned, so a conversion can be made again and come out the same;
# `source.json` records it. Raise it on purpose, and reconvert.
MARKITDOWN = "markitdown[pdf]==0.1.10"

# The skill's folder holds code only, and may be a read-only plugin cache.
sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location("vendors", pathlib.Path(__file__).with_name("vendors.py"))
vendors = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(vendors)


class Failure(Exception):
    pass


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0],
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("source", nargs="?",
                        help="an http(s) link, or a local file: a PDF, an HTML page or a recipe's rows.json; "
                             "left out, the kept original is used")
    parser.add_argument("--into", required=True, type=pathlib.Path,
                        help="the library's directory, which holds its pathfinder.json")
    parser.add_argument("--mpn", required=True, help="the part's mpn exactly as its type states it")
    parser.add_argument("--family", help="family folder containing <family>.star, for example beckhoff")
    parser.add_argument("--pages", default="", help="pages to render as images, \"3,7\" or \"3-5\"")
    parser.add_argument("--url", help="the link a local file came from")
    parser.add_argument("--header", action="append", default=[],
                        help="\"Name: value\" sent with the request and never stored, "
                             "such as the cookie a browser got for a challenge")
    parser.add_argument("--replace", action="store_true", help="replace a kept original that differs")
    args = parser.parse_args()
    try:
        folder = intake(args)
    except (Failure, vendors.Refused, OSError, ValueError) as error:
        sys.exit("datasheet.py: %s" % error)
    print(folder)
    for path in sorted(folder.rglob("*")):
        if path.is_file():
            print("  %s  %s" % (path.relative_to(folder), _size(path.stat().st_size)))
    _warn_lfs(args.into)


def _destination(library, mpn, family):
    name = _folder_name(mpn)
    legacy = library / "datasheets" / name
    def package(path):
        return (not path.name.startswith(".") and not path.is_symlink()
                and (path / (path.name + ".star")).is_file())

    if family is not None:
        if not family or "/" in family or "\\" in family or not package(library / family):
            raise Failure("--family must name a family directory containing <family>.star")
        candidates = [library / family / name]
    else:
        candidates = [p / name for p in library.iterdir() if package(p) and (p / name).is_dir()]
        if legacy.is_dir():
            candidates = [p for p in candidates if (p / "datasheets").is_dir()]
            if candidates:
                raise Failure("multiple datasheets for %s; select one with --family" % mpn)
        if not candidates:
            return legacy
        if len(candidates) > 1:
            raise Failure("multiple part folders for %s; select one with --family" % mpn)
    part = candidates[0]
    if part.is_symlink() or (part / "datasheets").is_symlink():
        raise Failure("cannot store datasheets through a symbolic link")
    return part / "datasheets"


def intake(args):
    library = args.into.resolve()
    if not (library / "pathfinder.json").is_file():
        raise Failure("%s is not a library: it has no pathfinder.json" % library)
    folder = _destination(library, args.mpn, args.family)
    pages = _pages(args.pages)
    kept = _read_json(folder / "source.json") if folder.is_dir() else None

    if args.source is None:
        if kept is None:
            raise Failure("nothing is kept for %s yet: give a link or a file" % args.mpn)
        original = folder / kept["file"]
        record = dict(kept)
        body = original.read_bytes()
    else:
        body, record = _load(args)
        if kept is not None and kept["sha256"] != record["sha256"] and not args.replace:
            raise Failure("%s already keeps a different document (%s, fetched %s, sha256 %s…); "
                          "--replace replaces it" % (folder, kept.get("url"), kept.get("fetched"), kept["sha256"][:12]))
        if kept is not None and kept["sha256"] == record["sha256"]:
            # The same document: keep the day it was first fetched.
            record["fetched"] = kept["fetched"]
            pages |= set(kept.get("pages", []))
    if args.source is None:
        pages |= set(kept.get("pages", []))

    folder.parent.mkdir(parents=True, exist_ok=True)
    work = pathlib.Path(tempfile.mkdtemp(prefix=".%s." % folder.name, dir=folder.parent))
    try:
        original = work / record["file"]
        original.write_bytes(body)
        record["tools"] = {}
        _convert(original, record, work, pages)
        (work / "source.json").write_text(json.dumps(record, indent=2, ensure_ascii=False) + "\n")
        if folder.exists():
            shutil.rmtree(folder)
        work.rename(folder)
    finally:
        if work.exists():
            shutil.rmtree(work)
    return folder


def _load(args):
    """The original's bytes and what source.json says of it."""
    if args.source.startswith(("http://", "https://")):
        url = args.source
        final, content_type, body = vendors.get(url, args.header)
        wrapped = vendors.resolve(final, body) if _kind(body, content_type) == "html" else None
        if wrapped:
            final, content_type, body = vendors.get(wrapped, args.header)
        origin = {"url": url}
        if final != url:
            # A signed or redirected link is where the bytes came from, not a
            # link to cite: the type's Datasheet keeps `url`.
            origin["fetched_from"] = _without_query(final)
    else:
        path = pathlib.Path(args.source)
        body = path.read_bytes()
        content_type = None
        url = args.url
        origin = {"url": url, "file": path.name}
    kind = _kind(body, content_type)
    if kind is None:
        raise Failure("%s is neither a PDF, an HTML page nor a recipe's rows" % args.source)
    if kind == "html" and urllib.parse.urlsplit(url or "").path.lower().endswith(".pdf"):
        raise Failure("%s should be a PDF and is an HTML page: the site put a challenge or an error "
                      "in its place (see the vendor's rule in SKILL.md)" % url)
    if kind == "rows":
        url = url or json.loads(body).get("url")
        origin["url"] = url
    if url is None:
        print("datasheet.py: no --url: a type's Datasheet(...) needs the link this came from", file=sys.stderr)
    record = dict(origin)
    record.update({
        "mpn": args.mpn,
        "file": {"pdf": "source.pdf", "html": "source.html", "rows": "rows.json"}[kind],
        "fetched": datetime.date.today().isoformat(),
        "sha256": hashlib.sha256(body).hexdigest(),
        "bytes": len(body),
    })
    return body, record


def _kind(body, content_type):
    head = body[:1024].lstrip()
    if body.startswith(b"%PDF-"):
        return "pdf"
    if head.startswith(b"{"):
        try:
            rows = json.loads(body)
        except ValueError:
            return None
        if isinstance(rows, dict) and isinstance(rows.get("rows"), list):
            return "rows"
        return None
    if content_type in ("text/html", "application/xhtml+xml") or head[:1] == b"<":
        return "html"
    return None


def _convert(original, record, work, pages):
    """Derive the text and the page images from `original`, in `work`."""
    tools = record["tools"]
    if record["file"] == "rows.json":
        (work / "source.md").write_text(_rows_markdown(json.loads(original.read_bytes())))
        tools["rows"] = "datasheet.py"
        return
    tools["markitdown"] = MARKITDOWN.split("==")[1]
    _markitdown(original, work / "source.md")
    if record["file"] != "source.pdf":
        if pages:
            raise Failure("--pages renders pages of a PDF; %s is a page" % record["file"])
        return
    count = _page_count(original)
    record["page_count"] = count
    tools["pdftotext"] = _poppler_version("pdftotext")
    _run(["pdftotext", "-layout", original.name, "layout.txt"], cwd=work)
    if pages:
        outside = sorted(p for p in pages if p > count)
        if outside:
            raise Failure("the PDF has %d pages; there is no page %s" % (count, ", ".join(map(str, outside))))
        tools["pdftoppm"] = _poppler_version("pdftoppm")
        (work / "pages").mkdir()
        for page in sorted(pages):
            _run(["pdftoppm", "-png", "-r", "150", "-f", str(page), "-l", str(page), "-singlefile",
                  original.name, "pages/page-%d" % page], cwd=work)
        record["pages"] = sorted(pages)
    else:
        record.pop("pages", None)


def _markitdown(source, target):
    """markitdown from a pinned release, through uvx. Offline first, from
    uv's cache; the network only when the cache does not have it yet."""
    command = ["uvx", "--from", MARKITDOWN, "markitdown", str(source), "-o", str(target)]
    with tempfile.TemporaryDirectory() as empty:
        env = dict(os.environ, PYTHONSAFEPATH="1")
        offline = subprocess.run(command, cwd=empty, env=dict(env, UV_OFFLINE="1"), capture_output=True, text=True)
        if offline.returncode == 0:
            return
        _run(command, cwd=empty, env=env)


def _rows_markdown(rows):
    def cell(text):
        return str(text).replace("\\", "\\\\").replace("|", "\\|").replace("\n", " ")
    lines = ["# %s" % (rows.get("title") or rows.get("url") or "rows"), "",
             "Read from %s." % rows.get("url"), "", "| Name | Value |", "| --- | --- |"]
    for row in rows["rows"]:
        lines.append("| %s | %s |" % (cell(row.get("name", "")), cell(row.get("value", ""))))
    return "\n".join(lines) + "\n"


def _page_count(pdf):
    out = _run(["pdfinfo", pdf.name], cwd=pdf.parent)
    for line in out.splitlines():
        if line.startswith("Pages:"):
            return int(line.split()[1])
    raise Failure("pdfinfo gives no page count for %s" % pdf)


def _poppler_version(tool):
    done = subprocess.run([tool, "-v"], capture_output=True, text=True)
    words = (done.stderr or done.stdout).split()
    return words[2] if len(words) > 2 else "unknown"


def _run(command, cwd, env=None):
    if shutil.which(command[0]) is None:
        raise Failure("%s is not installed (the flake's dev shell has it)" % command[0])
    done = subprocess.run(command, cwd=cwd, env=env, capture_output=True, text=True)
    if done.returncode != 0:
        raise Failure("%s failed: %s" % (command[0], (done.stderr or done.stdout).strip()[-2000:]))
    return done.stdout


def _folder_name(mpn):
    """The mpn as a folder name, or why it cannot be one."""
    if not mpn.strip() or mpn != mpn.strip():
        raise Failure("--mpn %r: an mpn has no leading or trailing space" % mpn)
    if "/" in mpn or "\\" in mpn or "\0" in mpn:
        raise Failure("--mpn %r has a path separator, so it cannot name a folder (#55)" % mpn)
    if mpn.startswith("."):
        raise Failure("--mpn %r starts with a dot, so it cannot name a folder" % mpn)
    return mpn


def _pages(text):
    pages = set()
    for part in filter(None, (p.strip() for p in text.split(","))):
        first, _, last = part.partition("-")
        if not first.isdigit() or (last and not last.isdigit()):
            raise Failure("--pages is \"3,7\" or \"3-5\", not %r" % text)
        first, last = int(first), int(last or first)
        if first < 1 or last < first:
            raise Failure("--pages %r: pages count from 1, lowest first" % text)
        pages.update(range(first, last + 1))
    return pages


def _read_json(path):
    try:
        return json.loads(path.read_text())
    except (OSError, ValueError) as error:
        raise Failure("%s cannot be read (%s); --replace with the document starts it anew" % (path, error))


def _without_query(url):
    parts = urllib.parse.urlsplit(url)
    return urllib.parse.urlunsplit((parts.scheme, parts.netloc, parts.path, "", ""))


def _size(n):
    return "%d B" % n if n < 1024 else "%.0f kB" % (n / 1024) if n < 1024 * 1024 else "%.1f MB" % (n / 1024 / 1024)


def _warn_lfs(library):
    attributes = library / ".gitattributes"
    if attributes.is_file() and "filter=lfs" in attributes.read_text():
        if subprocess.run(["git", "lfs", "version"], capture_output=True).returncode != 0:
            print("datasheet.py: %s keeps PDFs and images in Git LFS, and git-lfs is not installed: "
                  "commit only from the flake's dev shell" % library.name, file=sys.stderr)


if __name__ == "__main__":
    main()
