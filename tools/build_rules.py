#!/usr/bin/env python3
"""Build data/rules.tsv from the raw source files.

usage: python3 -I tools/build_rules.py <raw-dir> <output.tsv>

<raw-dir> holds (downloaded, never executed):
  geonames/countryInfo.txt   https://download.geonames.org/export/dump/countryInfo.txt   (CC BY 4.0)
  lai/c/<ISO>.json           https://chromium-i18n.appspot.com/ssl-address/data/<ISO>   (CC BY 4.0, libaddressinput)

Columns of the output (tab separated):
  iso, name, pattern, template, examples, source
An empty pattern means the country has no postal code system.
"""
import glob
import json
import os
import sys

raw, out = sys.argv[1], sys.argv[2]

# Dissolved or retired GeoNames entries.
SKIP = {"CS", "AN"}

# Countries where the sources disagree and the reviewed answer is "no postal code system".
NO_POSTCODES = {
    "AE": "no national system (the GeoNames value is a placeholder)",
    "CD": "no system", "DJ": "no system", "GA": "no system", "GY": "no system",
    "HK": "no system", "KI": "no system", "KN": "no system", "KP": "no system",
    "LC": "no system", "MO": "no system", "MW": "no system", "NR": "no system",
    "NU": "no system", "PA": "no system", "TF": "no system", "TL": "no system",
    "UG": "no system", "WS": "no system",
}

# Hand corrections: iso -> dict(pattern=..., template=..., examples=...). They replace the merged value.
MANUAL = {
    # Eircode: routing key (A65, D6W) plus four characters. The GeoNames regex is unanchored at the end and
    # libaddressinput accepts any alphanumerics.
    "IE": dict(pattern=r"(?:D6W|[AC-FHKNPRTV-Y]\d{2}) ?[AC-FHKNPRTV-Y0-9]{4}", template="*** ****",
               examples="A65 F4E2,D02 X285,D6W 1234"),
    # Old four digit codes are still in wide use next to the CPA code.
    "AR": dict(pattern=r"[A-HJ-NP-Z]\d{4}[A-Z]{3}|\d{4}", template="@####@@@|####",
               examples="C1070AAM,B1000TBU,1425"),
    "LU": dict(pattern=r"(?:L-?)?\d{4}", template="L-####", examples="L-2520,1009"),
    "GH": dict(pattern=r"[A-Z]{2}-\d{3}(?:-\d{4})?", template="@@-###-####|@@-###", examples="GA-123-4567,AK-039"),
    "MS": dict(pattern=r"(?:MSR ?)?1[1-3]\d{2}", template="MSR####", examples="MSR1110,MSR1350"),
    "PS": dict(pattern=r"P\d{3}(?:\d{4})?", template="P###|P#######", examples="P300,P1234567"),
    "NL": dict(pattern=r"[1-9]\d{3} ?(?:[A-RT-Z][A-Z]|S[BCE-RT-Z])", template="#### @@", examples="1234 AB,2490 AA"),
    "CA": dict(pattern=r"[ABCEGHJKLMNPRSTVXY]\d[ABCEGHJ-NPRSTV-Z] ?\d[ABCEGHJ-NPRSTV-Z]\d", template="@#@ #@#",
               examples="K1A 0B1,H3Z 2Y7,V8X 3X4"),
    # Only the three Cayman islands, KY1 (Grand Cayman), KY2 (Cayman Brac) and KY3 (Little Cayman), exist.
    "KY": dict(pattern=r"KY[1-3]-?\d{4}", template="KY#-####", examples="KY1-1100,KY1-1702,KY2-2101"),
    "SO": dict(template="@@ #####"),
    "SV": dict(template="####"),
    "KZ": dict(template="######"),
    "EG": dict(template="#####"),
    "TW": dict(template="#####"),
    "CR": dict(template="#####"),
    "IL": dict(template="#######|#####"),
    "PT": dict(pattern=r"\d{4}-?\d{3}", template="####-###"),
    "IR": dict(template="#####-#####"),
}

# Template (display format) overrides applied on top of the GeoNames format column.
TEMPLATE_FIX = {
    "GB": "@# #@@|@## #@@|@@# #@@|@@## #@@|@#@ #@@|@@#@ #@@|GIR 0AA",
    "GG": "@# #@@|@## #@@|@@# #@@|@@## #@@|@#@ #@@|@@#@ #@@|GIR 0AA",
    "IM": "@# #@@|@## #@@|@@# #@@|@@## #@@|@#@ #@@|@@#@ #@@|GIR 0AA",
    "JE": "@# #@@|@## #@@|@@# #@@|@@## #@@|@#@ #@@|@@#@ #@@|GIR 0AA",
    "US": "#####-####|#####", "AS": "#####-####|#####", "GU": "#####-####|#####", "MH": "#####-####|#####",
    "MP": "#####-####|#####", "PR": "#####-####|#####", "VI": "#####-####|#####", "FM": "#####-####|#####",
    "PW": "#####-####|#####", "UM": "#####",
    # The pattern of libaddressinput does not write the prefix, so the canonical form does not either.
    "AZ": "####", "CU": "#####", "HT": "####", "LT": "#####", "MD": "####",
    "BM": "@@ ##", "HN": "#####", "IR": "#####-#####",
}

geo = {}
for line in open(f"{raw}/geonames/countryInfo.txt", encoding="utf-8"):
    if line.startswith("#") or not line.strip():
        continue
    p = line.rstrip("\n").split("\t")
    fmt = p[13] if len(p) > 13 else ""
    rx = p[14] if len(p) > 14 else ""
    geo[p[0]] = dict(name=p[4], fmt=fmt, rx=rx)

lai = {}
for path in glob.glob(f"{raw}/lai/c/*.json"):
    iso = os.path.basename(path)[:-5]
    lai[iso] = json.load(open(path, encoding="utf-8"))

EXTRA_NAMES = {"AC": "Ascension Island", "TA": "Tristan da Cunha"}


def strip_anchors(rx):
    rx = rx.strip()
    if rx.startswith("^"):
        rx = rx[1:]
    if rx.endswith("$"):
        rx = rx[:-1]
    return rx


def sample(template):
    first = template.split("|")[0]
    digits = iter("1234567890" * 3)
    letters = iter("ABCDEFGHIJKLMNOP")
    return "".join(next(digits) if c == "#" else next(letters) if c == "@" else c for c in first)


rows = []
for iso in sorted(set(geo) | set(lai)):
    if iso in SKIP:
        continue
    g = geo.get(iso, {})
    l = lai.get(iso, {})
    name = (g.get("name") or EXTRA_NAMES.get(iso) or l.get("name", iso).title()).strip()
    pattern = ""
    template = ""
    examples = ""
    source = ""
    if iso in NO_POSTCODES:
        rows.append((iso, name, "", "", "", "reviewed"))
        continue
    if l.get("zip"):
        pattern, examples, source = l["zip"], l.get("zipex", ""), "libaddressinput"
    elif g.get("fmt"):
        pattern, source = strip_anchors(g["rx"]) if g["rx"] and g["rx"] != g["fmt"] else "", "geonames"
        if not pattern:  # fixed-value entries such as "FIQQ 1ZZ"
            pattern = g["fmt"].replace(" ", " ?")
        examples = ""
    if g.get("fmt"):
        template = g["fmt"]
    if iso in TEMPLATE_FIX:
        template = TEMPLATE_FIX[iso]
    if iso in MANUAL:
        m = MANUAL[iso]
        pattern = m.get("pattern", pattern)
        template = m.get("template", template)
        examples = m.get("examples", examples)
        source = source + "+manual" if source else "manual"
    if pattern and not template and not any(c in pattern for c in "\\[](){}|?*+.^$"):
        template = pattern  # a fixed value such as "ASCN 1ZZ"
    if pattern and not examples and template:
        examples = sample(template)
    # libaddressinput templates for fixed values are plain strings (FIQQ 1ZZ): not a pattern of # and @.
    rows.append((iso, name, pattern, template, examples, source or "none"))

with open(out, "w", encoding="utf-8", newline="\n") as f:
    f.write("# Generated by tools/build_rules.py. See data/SOURCES.md.\n")
    f.write("# iso\tname\tpattern\ttemplate\texamples\tsource\n")
    for r in rows:
        assert all("\t" not in c and "\n" not in c for c in r), r
        f.write("\t".join(r) + "\n")
print(len(rows), "countries,", sum(1 for r in rows if r[2]), "with postal codes")
