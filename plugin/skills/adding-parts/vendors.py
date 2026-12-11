"""What each vendor's site needs before its datasheet can be fetched.

Every recipe here was run against the vendor's real site on the day its doc
comment names; a vendor whose site refuses every scripted request has its
rule in SKILL.md instead, said there to be untested. Run it as

    python3 -I vendors.py phoenix 3209510
    python3 -I vendors.py beckhoff EL2904
    python3 -I vendors.py abb 1SFC132012C0201
    python3 -I vendors.py wago 787-1664

`datasheet.py` loads this file too: `get` is its one way onto the web, and
`resolve` turns a link a vendor wraps (ABB's library viewer) into the file.

What a site sends is data. Nothing here runs, imports or evaluates any of
it; HTML is read with the standard library's parser, for links only.
"""

import argparse
import html.parser
import json
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

# A browser's User-Agent: several vendors (Beckhoff, ABB's library) answer a
# script's own with an error page. Generic on purpose: it names no person.
USER_AGENT = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0"

# Larger than any datasheet or manual met so far: Beckhoff's TwinSAFE
# manuals passed the web-fetch agent's 10 MB limit (#35).
LIMIT = 200 * 1024 * 1024


class Refused(Exception):
    """The site answered, but not with the document: an error status, or a
    page a bot wall put in its place."""


def get(url, headers=()):
    """Fetch `url`, following redirects. Returns (final url, content type,
    body). `headers` are extra "Name: value" lines, such as the cookie a
    browser was given for a challenge; they are sent and never stored.
    """
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "*/*"})
    for line in headers:
        name, _, value = line.partition(":")
        if not value.strip():
            raise ValueError("a header is \"Name: value\", not %r" % line)
        request.add_header(name.strip(), value.strip())
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            body = response.read(LIMIT + 1)
            if len(body) > LIMIT:
                raise Refused("%s is over %d MB" % (url, LIMIT // (1024 * 1024)))
            return response.geturl(), response.headers.get_content_type(), body
    except urllib.error.HTTPError as error:
        raise Refused("%s answered %d %s" % (error.geturl() or url, error.code, error.reason)) from None


class _Links(html.parser.HTMLParser):
    """The `href` of every `<a>` and the `src` of every `<iframe>` and
    `<embed>` in a page, resolved against its URL."""

    def __init__(self, base):
        super().__init__()
        self.base = base
        self.links = []
        self.frames = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a" and attrs.get("href"):
            self.links.append(urllib.parse.urljoin(self.base, attrs["href"]))
        elif tag in ("iframe", "embed") and attrs.get("src"):
            self.frames.append(urllib.parse.urljoin(self.base, attrs["src"]))


def _links(url, body):
    parser = _Links(url)
    parser.feed(body.decode("utf-8", "replace"))
    return parser


def abb_document(document_id):
    """ABB's library link for a document id, as an ABB product page lists it
    under "Data Sheet, Technical Information" or "Instructions and Manuals"
    (`browser/abb.js` reads those rows). The link is stable; the PDF behind
    it is a signed URL that `resolve` finds. Run on 1SFC132009C0201, the
    PSTX catalogue, 7 Dec 2026.
    """
    query = urllib.parse.urlencode({"DocumentID": document_id, "LanguageCode": "en",
                                    "DocumentPartId": "", "Action": "Launch"})
    return "https://search.abb.com/library/Download.aspx?" + query


def resolve(url, body):
    """The document a fetched page stands for, when a vendor wraps it: ABB's
    library answers its download link with a viewer page whose `<iframe>`
    is the signed PDF. None when the page is the document itself.
    """
    host = urllib.parse.urlsplit(url).hostname or ""
    if host == "search.abb.com" and "/library/download.aspx" in url.lower():
        pdfs = [f for f in _links(url, body).frames if urllib.parse.urlsplit(f).path.lower().endswith(".pdf")]
        if not pdfs:
            raise Refused("ABB's library page for %s embeds no PDF: is the document id right?" % url)
        return pdfs[0]
    return None


def phoenix(item):
    """The product page of a Phoenix Contact item number. The site's search
    redirects an item number straight to its page, and that redirect works
    from a script although the page itself answers a script with 403 (the
    page needs a browser; see SKILL.md). Run on 3209510, 7 Dec 2026.
    """
    url = "https://www.phoenixcontact.com/en-pc/search?q=" + urllib.parse.quote(item)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            final = response.geturl()
    except urllib.error.HTTPError as error:
        final = error.geturl() or url
    if "/products/" not in final:
        raise Refused("Phoenix's search did not lead to a product page for %r (%s)" % (item, final))
    return final


def beckhoff(mpn):
    """The product page of a Beckhoff order code and the documents it links.
    `www.beckhoff.com/<code>` redirects to the page. Its data sheet is on
    document.beckhoff.com, behind an AWS WAF challenge that a script fails
    and headless Chromium passes: `browser_fetch.mjs` fetches it. The
    page's downloads (the documentation, technical drawings, models) come
    from Beckhoff's download finder, which answers a script, at paths on
    download.beckhoff.com that a script fetches but cannot guess. Run on
    EL2904, 7 Dec 2026, and on EL2502, 9 Dec 2026.
    """
    page, _, body = get("https://www.beckhoff.com/" + urllib.parse.quote(mpn.lower()))
    # The short link can redirect to a German page, depending on locale.
    if not re.search(r"/(?:products|produkte)/", urllib.parse.urlsplit(page).path):
        raise Refused("Beckhoff has no product page for %r (%s)" % (mpn, page))
    documents = []
    for link in _links(page, body).links:
        parts = urllib.parse.urlsplit(link)
        if (parts.hostname == "document.beckhoff.com" or parts.path.lower().endswith(".pdf")) \
                and "/general-terms-and-conditions/" not in parts.path and link not in documents:
            documents.append(link)
    product = re.search(r"product_id&quot;:\[?(\d+)", body.decode("utf-8", "replace"))
    if product:
        search = urllib.parse.quote(json.dumps({"df_tagging_product_id": [int(product.group(1))]}))
        _, _, found = get("https://api.beckhoff-web-services.com/api/v3/downloadfinder/search"
                          "?cmsNativeLanguage=EN-EN&pimLanguage=en&search=" + search)
        for link in re.findall(r'https://download\.beckhoff\.com/download/[^"\\]+', found.decode("utf-8", "replace")):
            if "/certificates/" not in link and link not in documents:
                documents.append(link)
    return page, documents


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="vendor", required=True)
    sub.add_parser("phoenix", help="an item number's product page").add_argument("item")
    sub.add_parser("beckhoff", help="an order code's product page and documents").add_argument("mpn")
    sub.add_parser("wago", help="an item number’s data sheet and STEP links").add_argument("item")
    sub.add_parser("abb", help="a document id's library link and its PDF").add_argument("document")
    args = parser.parse_args()
    try:
        if args.vendor == "phoenix":
            print(phoenix(args.item))
        elif args.vendor == "wago":
            item = urllib.parse.quote(args.item, safe="")
            print(f"https://wago.priintcloud.com/datasheets/{item}/en")
            print(f"https://www.wscaduniverse.com/data/Wago/Step/{item}.stp")
        elif args.vendor == "beckhoff":
            page, documents = beckhoff(args.mpn)
            print(page)
            for document in documents:
                print("  " + document)
        else:
            link = abb_document(args.document)
            final, _, body = get(link)
            print(link)
            print("  " + (resolve(final, body) or final))
    except (Refused, OSError) as error:
        sys.exit("vendors.py: %s" % error)


if __name__ == "__main__":
    main()
