#!/usr/bin/env python3
"""Extract the vector files under tests/vectors from the published upstream files.

Standard library only; always run as `python3 -I`.

  extract.py --format <name> --input <upstream file> --group <tgId> --ids <a,b,...>
      print one extract to standard output

  extract.py --check <SOURCE.toml> [--offline] [--upstream-dir <dir>]
      verify one SOURCE.toml: offline, every file beside it has an entry and matches
      its sha256; otherwise also regenerate from the upstream files in <dir> and
      compare byte for byte. Prints one line per problem, exits 1 if there is any
  extract.py --list-urls <SOURCE.toml>
      print "<upstream_sha256> <url>" per entry

  extract.py --regenerate <SOURCE.toml> --upstream-dir <dir> --out-dir <dir>
      write every file of one SOURCE.toml from upstream files already downloaded
      into <dir> under the names <upstream_sha256>; exit non-zero if one is missing
      or its SHA-256 differs

Output is deterministic: a `#` header line (format, upstream directory, group), then
per test case in ascending id a `# tcId <n>` comment, `name = hex` lines in a fixed
order, lowercase hex, a blank line between cases and one trailing newline.
"""
import argparse
import hashlib
import json
import os
import re
import sys
import tomllib


def hexl(value):
    return str(value).lower()


def acvp_groups(doc):
    return {str(g["tgId"]): g for g in doc["testGroups"]}


def acvp_cases(doc, group, ids):
    groups = acvp_groups(doc)
    if str(group) not in groups:
        raise SystemExit(f"no group {group} upstream")
    by_id = {str(t["tcId"]): t for t in groups[str(group)]["tests"]}
    out = []
    for i in sorted({int(x) for x in ids}):
        if str(i) not in by_id:
            raise SystemExit(f"no test case {i} in group {group} upstream")
        out.append(by_id[str(i)])
    return groups[str(group)], out


def mldsa_keygen(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [f"# ACVP ML-DSA-keyGen-FIPS204 tgId {group} ({g['parameterSet']})", ""]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}")
        lines.append(f"seed = {hexl(t['seed'])}")
        lines.append(f"pk = {hexl(t['pk'])}")
        lines.append("")
    return lines


def mldsa_sigver(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP ML-DSA-sigVer-FIPS204 tgId {group} ({g['signatureInterface']}, {g['preHash']})",
        "# ok=01 must verify, ok=00 must not. ctx is the vector's context.",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}: {t['reason']}")
        lines.append(f"pk = {hexl(t['pk'])}")
        lines.append(f"msg = {hexl(t['message'])}")
        lines.append(f"ctx = {hexl(t['context'])}")
        lines.append(f"sig = {hexl(t['signature'])}")
        lines.append(f"ok = {'01' if t['testPassed'] else '00'}")
        lines.append("")
    return lines


def slhdsa_keygen(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP SLH-DSA-keyGen-FIPS205 tgId {group} ({g['parameterSet']})",
        "# seed = skSeed || skPrf || pkSeed",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}")
        lines.append(f"seed = {hexl(t['skSeed'])}{hexl(t['skPrf'])}{hexl(t['pkSeed'])}")
        lines.append(f"pk = {hexl(t['pk'])}")
        lines.append(f"sk = {hexl(t['sk'])}")
        lines.append("")
    return lines


def slhdsa_sigver(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP SLH-DSA-sigVer-FIPS205 tgId {group} ({g['parameterSet']}, {g['signatureInterface']}, {g['preHash']})",
        "# ok=01 must verify, ok=00 must not.",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}: {t['reason']}")
        lines.append(f"pk = {hexl(t['pk'])}")
        lines.append(f"msg = {hexl(t['message'])}")
        lines.append(f"ctx = {hexl(t['context'])}")
        lines.append(f"sig = {hexl(t['signature'])}")
        lines.append(f"ok = {'01' if t['testPassed'] else '00'}")
        lines.append("")
    return lines


def mlkem_keygen(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [f"# ACVP ML-KEM-keyGen-FIPS203 tgId {group} ({g['parameterSet']})", ""]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}")
        for name in ("d", "z", "ek", "dk"):
            lines.append(f"{name} = {hexl(t[name])}")
        lines.append("")
    return lines


def mlkem_decap(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP ML-KEM-encapDecap-FIPS203 tgId {group} ({g['parameterSet']}, {g['function']})",
        "# dk is the expanded decapsulation key",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}: {t['reason']}")
        for name in ("dk", "c", "k"):
            lines.append(f"{name} = {hexl(t[name])}")
        lines.append("")
    return lines


def mldsa_siggen(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP ML-DSA-sigGen-FIPS204 tgId {group} ({g['parameterSet']}, {g['signatureInterface']}, {g['preHash']}, deterministic={str(g['deterministic']).lower()})",
        "# sk is the expanded signing key; ctx is empty in the cases chosen.",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}")
        lines.append(f"pk = {hexl(t['pk'])}")
        lines.append(f"sk = {hexl(t['sk'])}")
        lines.append(f"msg = {hexl(t['message'])}")
        lines.append(f"ctx = {hexl(t['context'])}")
        lines.append(f"sig = {hexl(t['signature'])}")
        lines.append("")
    return lines


def mlkem_encap(doc, group, ids):
    g, cases = acvp_cases(doc, group, ids)
    lines = [
        f"# ACVP ML-KEM-encapDecap-FIPS203 tgId {group} ({g['parameterSet']}, {g['function']})",
        "# m is the 32-byte encapsulation randomness",
        "",
    ]
    for t in cases:
        lines.append(f"# tcId {t['tcId']}")
        for name in ("ek", "m", "c", "k"):
            lines.append(f"{name} = {hexl(t[name])}")
        lines.append("")
    return lines


def wycheproof_aes_gcm(raw, group, ids):
    """Project Wycheproof aes_gcm_test.json; the group is "<keySize>-<ivSize>-<tagSize>"."""
    doc = json.loads(raw)
    key_size, iv_size, tag_size = (int(x) for x in str(group).split("-"))
    groups = [
        g
        for g in doc["testGroups"]
        if (g["keySize"], g["ivSize"], g["tagSize"]) == (key_size, iv_size, tag_size)
    ]
    if len(groups) != 1:
        raise SystemExit(f"expected one group {group} upstream, found {len(groups)}")
    by_id = {int(t["tcId"]): t for t in groups[0]["tests"]}
    lines = [
        f"# Project Wycheproof {doc['algorithm']} group {group} (key, IV and tag sizes in bits)",
        "# ok=01 must decrypt to msg and encrypt to ct || tag; ok=00 must fail to decrypt.",
        "",
    ]
    for i in sorted({int(x) for x in ids}):
        if i not in by_id:
            raise SystemExit(f"no test case {i} in group {group} upstream")
        t = by_id[i]
        if t["result"] not in ("valid", "invalid"):
            raise SystemExit(f"test case {i} is neither valid nor invalid")
        comment = t["comment"] or ", ".join(t["flags"])
        lines.append(f"# tcId {i}: {comment}")
        for name in ("key", "iv", "aad", "msg", "ct", "tag"):
            lines.append(f"{name} = {hexl(t[name])}")
        lines.append(f"ok = {'01' if t['result'] == 'valid' else '00'}")
        lines.append("")
    return lines


# ---- RFC text formats ----------------------------------------------------------

HEX_LINE = re.compile(r"^[0-9a-fA-F]+$")
HEADING = re.compile(r"^[A-Z0-9]+(\.[0-9]+)+\.  \S")
PAGE_LINE = re.compile(r"^(RFC \d+ .*\d{4}|\S.*\[Page \d+\])\s*$")


def rfc_section(raw, number):
    """The lines of one RFC section, without page breaks, running headers and footers."""
    text = raw.decode("ascii").replace("\x0c", "")
    lines = text.split("\n")
    start = None
    for i, line in enumerate(lines):
        if re.match(r"^" + re.escape(number) + r"\.  \S", line):
            start = i
            break
    if start is None:
        raise SystemExit(f"no section {number} in the RFC text")
    out = []
    for line in lines[start + 1 :]:
        if HEADING.match(line):
            break
        if PAGE_LINE.match(line):
            continue
        out.append(line.rstrip())
    return out


def hex_after(lines, i):
    """The hex of the consecutive hex-only lines after line i (blank lines skipped)."""
    out = []
    for line in lines[i + 1 :]:
        t = line.strip()
        if not t:
            continue
        if not HEX_LINE.match(t):
            break
        out.append(t)
    return "".join(out).lower()


def p256_sha256(raw, group, ids):
    lines = rfc_section(raw, group)
    values = {}
    for name in ("x", "Ux", "Uy"):
        hits = [l for l in lines if re.match(r"^\s+" + name + r" = [0-9A-Fa-f]+$", l)]
        if len(hits) != 1:
            raise SystemExit(f"expected one {name} in {group}, found {len(hits)}")
        values[name] = hits[0].split("=")[1].strip().lower()
    uy_odd = int(values["Uy"], 16) & 1
    pk = ("03" if uy_odd else "02") + values["Ux"]
    out = [
        f"# RFC 6979 {group}, P-256, SHA-256. pk is the 33-byte compressed form of (Ux, Uy).",
        "# r and s are as published; the test normalises s to low-S.",
        "",
    ]
    for mid in ids:
        want = f'With SHA-256, message = "{mid}":'
        at = [i for i, l in enumerate(lines) if l.strip() == want]
        if len(at) != 1:
            raise SystemExit(f"expected one SHA-256 entry for {mid!r}, found {len(at)}")
        rs = {}
        for line in lines[at[0] + 1 : at[0] + 5]:
            m = re.match(r"^\s+([krs]) = ([0-9A-Fa-f]+)$", line)
            if m:
                rs[m.group(1)] = m.group(2).lower()
        out.append(f"# message {mid!r}")
        out.append(f"sk = {values['x']}")
        out.append(f"pk = {pk}")
        out.append(f"msg = {mid.encode('ascii').hex()}")
        out.append(f"r = {rs['r']}")
        out.append(f"s = {rs['s']}")
        out.append("")
    return out


def rfc_value(lines, name):
    """The hex of `   name = <hex>` and any hex-only continuation lines after it."""
    at = [i for i, l in enumerate(lines) if re.match(r"^\s+" + re.escape(name) + r" = [0-9A-Fa-f]+$", l)]
    if len(at) != 1:
        raise SystemExit(f"expected one {name}, found {len(at)}")
    out = [lines[at[0]].split("=")[1].strip()]
    for line in lines[at[0] + 1 :]:
        t = line.strip()
        if not t:
            continue
        if not HEX_LINE.match(t):
            break
        out.append(t)
    return "".join(out).lower()


def p384_sha384(raw, group, ids):
    lines = rfc_section(raw, group)
    x = rfc_value(lines, "x")
    ux = rfc_value(lines, "Ux")
    uy = rfc_value(lines, "Uy")
    for name, v in (("x", x), ("Ux", ux), ("Uy", uy)):
        if len(v) != 96:
            raise SystemExit(f"{name} in {group} is {len(v) // 2} bytes, expected 48")
    pk = ("03" if int(uy, 16) & 1 else "02") + ux
    out = [
        f"# RFC 6979 {group}, P-384, SHA-384. pk is the 49-byte compressed form of (Ux, Uy).",
        "# r and s are as published; the published s may be high-S, the test normalizes it.",
        "",
    ]
    for mid in ids:
        want = f'With SHA-384, message = "{mid}":'
        at = [i for i, l in enumerate(lines) if l.strip() == want]
        if len(at) != 1:
            raise SystemExit(f"expected one SHA-384 entry for {mid!r}, found {len(at)}")
        window = []
        for line in lines[at[0] + 1 :]:
            if line.strip().startswith("With SHA-"):
                break
            window.append(line)
        r = rfc_value(window, "r")
        s = rfc_value(window, "s")
        if len(r) != 96 or len(s) != 96:
            raise SystemExit(f"r or s of {mid!r} is not 48 bytes")
        out.append(f"# message {mid!r}")
        out.append(f"sk = {x}")
        out.append(f"pk = {pk}")
        out.append(f"msg = {mid.encode('ascii').hex()}")
        out.append(f"r = {r}")
        out.append(f"s = {s}")
        out.append("")
    return out


def rfc5903_value(lines, label):
    """The hex under a `<label>:` line, up to the next blank line, spaces removed."""
    at = [i for i, l in enumerate(lines) if l.strip() == label + ":"]
    if len(at) != 1:
        raise SystemExit(f"expected one {label}:, found {len(at)}")
    out = []
    for line in lines[at[0] + 1 :]:
        t = line.strip()
        if not t:
            if out:
                break
            continue
        out.append(t.replace(" ", ""))
    value = "".join(out)
    if not HEX_LINE.match(value):
        raise SystemExit(f"{label} is not hex")
    return value.lower()


def ecdh_p384(raw, group, ids):
    lines = rfc_section(raw, group)
    out = [
        f"# RFC 5903 section {group}, ECDH on the 384-bit random ECP group.",
        "# i and r are private keys; (gix, giy) and (grx, gry) the public points; girx the shared secret.",
        "",
    ]
    names = ("i", "gix", "giy", "r", "grx", "gry", "girx")
    out.append("# test 1")
    for name in names:
        v = rfc5903_value(lines, name)
        if len(v) != 96:
            raise SystemExit(f"{name} is {len(v) // 2} bytes, expected 48")
        out.append(f"{name} = {v}")
    out.append("")
    return out


def ed25519_rfc8032(raw, group, ids):
    lines = rfc_section(raw, group)
    out = [f"# RFC 8032 section {group}, Ed25519 tests {', '.join(str(i) for i in ids)}.", ""]
    for n in ids:
        marks = [i for i, l in enumerate(lines) if l.strip() == f"-----TEST {n}"]
        if len(marks) != 1:
            raise SystemExit(f"expected one TEST {n}, found {len(marks)}")
        block = lines[marks[0] + 1 :]
        end = next((i for i, l in enumerate(block) if l.strip().startswith("-----TEST")), len(block))
        block = block[:end]

        def field(label):
            at = [i for i, l in enumerate(block) if l.strip().startswith(label)]
            if len(at) != 1:
                raise SystemExit(f"TEST {n}: expected one {label}, found {len(at)}")
            return at[0]

        sk = hex_after(block, field("SECRET KEY:"))
        pk = hex_after(block, field("PUBLIC KEY:"))
        mi = field("MESSAGE")
        msg = hex_after(block, mi)
        want = int(re.search(r"length (\d+) byte", block[mi]).group(1))
        if len(msg) != 2 * want:
            raise SystemExit(f"TEST {n}: message is {len(msg) // 2} bytes, the RFC says {want}")
        sig = hex_after(block, field("SIGNATURE:"))
        if len(sk) != 64 or len(pk) != 64 or len(sig) != 128:
            raise SystemExit(f"TEST {n}: a key or signature has the wrong length")
        out.append(f"# TEST {n}")
        out.append(f"sk = {sk}")
        out.append(f"pk = {pk}")
        out.append(f"msg = {msg}")
        out.append(f"sig = {sig}")
        out.append("")
    return out


def acvp(fn):
    return lambda raw, group, ids: fn(json.loads(raw), group, ids)


# format name -> function(raw upstream bytes, group, ids) -> lines. Later vector sets add rows.
FORMATS = {
    "acvp-mldsa-keygen": acvp(mldsa_keygen),
    "acvp-mldsa-sigver": acvp(mldsa_sigver),
    "acvp-slhdsa-keygen": acvp(slhdsa_keygen),
    "acvp-slhdsa-sigver": acvp(slhdsa_sigver),
    "acvp-mlkem-keygen": acvp(mlkem_keygen),
    "acvp-mlkem-decap": acvp(mlkem_decap),
    "acvp-mldsa-siggen": acvp(mldsa_siggen),
    "acvp-mlkem-encap": acvp(mlkem_encap),
    "wycheproof-aes-gcm": wycheproof_aes_gcm,
    "rfc6979-p384-sha384": p384_sha384,
    "rfc5903-ecdh-p384": ecdh_p384,
    "rfc6979-p256-sha256": p256_sha256,
    "rfc8032-ed25519": ed25519_rfc8032,
}


def render(fmt, raw, group, ids):
    if fmt not in FORMATS:
        raise SystemExit(f"unknown format {fmt}")
    lines = [l.rstrip() for l in FORMATS[fmt](raw, group, ids)]
    while lines and lines[-1] == "":
        lines.pop()
    return "\n".join(lines) + "\n"


def sha256_hex(data):
    return hashlib.sha256(data).hexdigest()


def regenerate(source, upstream_dir, out_dir):
    with open(source, "rb") as f:
        entries = tomllib.load(f)["file"]
    if not entries:
        raise SystemExit("SOURCE.toml lists no file")
    os.makedirs(out_dir, exist_ok=True)
    for e in entries:
        path = os.path.join(upstream_dir, e["upstream_sha256"])
        if not os.path.exists(path):
            raise SystemExit(f"upstream file {e['upstream_sha256']} is missing for {e['name']}")
        with open(path, "rb") as f:
            raw = f.read()
        if sha256_hex(raw) != e["upstream_sha256"]:
            raise SystemExit(f"upstream file for {e['name']} does not match its SHA-256")
        text = render(e["format"], raw, e["group"], e["ids"])
        with open(os.path.join(out_dir, e["name"]), "w", newline="\n") as f:
            f.write(text)


def load_entries(source):
    with open(source, "rb") as f:
        return tomllib.load(f).get("file", [])


def check(source, offline, upstream_dir):
    """Return a list of "<file>: <reason>" problems for one SOURCE.toml."""
    import tempfile

    problems = []
    entries = load_entries(source)
    here = os.path.dirname(os.path.abspath(source))
    if not entries:
        return [f"{source}: lists no file"]
    listed = {e["name"] for e in entries}
    for name in sorted(os.listdir(here)):
        if name != "SOURCE.toml" and name not in listed:
            problems.append(f"{os.path.join(here, name)}: has no entry in SOURCE.toml")
    for e in entries:
        path = os.path.join(here, e["name"])
        if not os.path.isfile(path):
            problems.append(f"{path}: listed in SOURCE.toml but missing")
            continue
        with open(path, "rb") as f:
            committed = f.read()
        if sha256_hex(committed) != e["sha256"]:
            problems.append(f"{path}: sha256 differs from SOURCE.toml")
    if offline:
        return problems
    with tempfile.TemporaryDirectory() as out:
        for e in entries:
            up = os.path.join(upstream_dir, e["upstream_sha256"])
            if not os.path.isfile(up):
                problems.append(f"{e['name']}: upstream file missing")
                continue
            with open(up, "rb") as f:
                if sha256_hex(f.read()) != e["upstream_sha256"]:
                    problems.append(f"{e['name']}: upstream sha256 differs from SOURCE.toml")
                    continue
            try:
                text = render(
                    e["format"], open(up, "rb").read(), e["group"], e["ids"]
                )
            except SystemExit as exc:
                problems.append(f"{e['name']}: re-extraction failed: {exc}")
                continue
            path = os.path.join(here, e["name"])
            if os.path.isfile(path) and open(path, "rb").read() != text.encode("utf-8"):
                problems.append(f"{path}: differs from its re-extraction")
    return problems


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--format")
    p.add_argument("--input")
    p.add_argument("--group")
    p.add_argument("--ids")
    p.add_argument("--regenerate")
    p.add_argument("--check")
    p.add_argument("--list-urls")
    p.add_argument("--offline", action="store_true")
    p.add_argument("--upstream-dir")
    p.add_argument("--out-dir")
    a = p.parse_args()
    if a.list_urls:
        entries = load_entries(a.list_urls)
        if not entries:
            raise SystemExit(f"{a.list_urls}: lists no file")
        seen = set()
        for e in entries:
            if e["upstream_sha256"] not in seen:
                seen.add(e["upstream_sha256"])
                print(e["upstream_sha256"], e["url"])
        return 0
    if a.check:
        if not a.offline and not a.upstream_dir:
            p.error("--check needs --offline or --upstream-dir")
        problems = check(a.check, a.offline, a.upstream_dir)
        for line in problems:
            print(line)
        return 1 if problems else 0
    if a.regenerate:
        if not (a.upstream_dir and a.out_dir):
            p.error("--regenerate needs --upstream-dir and --out-dir")
        regenerate(a.regenerate, a.upstream_dir, a.out_dir)
        return 0
    if not (a.format and a.input and a.group and a.ids):
        p.error("give --format, --input, --group and --ids, or --regenerate")
    with open(a.input, "rb") as f:
        raw = f.read()
    sys.stdout.write(render(a.format, raw, a.group, a.ids.split(",")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
