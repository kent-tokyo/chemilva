#!/usr/bin/env python3
"""Refuse to publish to PyPI over files of another commit.

``skip-existing: true`` skips any file PyPI already has. After a partly failed
run and a moved tag that would keep wheels of the old commit while the new run
and the GitHub Release name the new one (``formal/tla/Release.tla`` shows the
trace). PyPI records no commit of its own, but a file uploaded by trusted
publishing has a PEP 740 attestation whose Sigstore certificate names the commit
(Fulcio extension 1.3.6.1.4.1.57264.1.3 or .13, "source repository digest").

For every file PyPI already holds for ``--version``, this reads that commit and
requires ``--commit``. A file without an attestation, another commit, or a
registry error fails. Nothing published yet is fine. The attestation is not
verified here; PyPI verifies it at upload and serves only verified ones.
"""

from __future__ import annotations

import argparse
import base64
import json
import re
import sys
import urllib.error
import urllib.request
from typing import Callable

SHA = re.compile(r"[0-9a-f]{40}\Z")
# Fulcio: source repository digest (.13) and the older GitHub workflow SHA (.3).
OIDS = {
    bytes.fromhex("2b06010401" + "83bf30" + "010d"): "digest",
    bytes.fromhex("2b06010401" + "83bf30" + "0103"): "workflow sha",
}


class Mismatch(RuntimeError):
    pass


def fetch(url: str) -> tuple[int, str]:
    request = urllib.request.Request(url, headers={"Cache-Control": "no-cache"})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, response.read().decode("utf-8")
    except urllib.error.HTTPError as error:
        return error.code, ""


def certificate_commits(der: bytes) -> set[str]:
    """Commit digests in the Fulcio extensions of a DER certificate."""
    found = set()
    for oid in OIDS:
        start = 0
        while (at := der.find(b"\x06" + bytes([len(oid)]) + oid, start)) != -1:
            start = at + 1
            pos = at + 2 + len(oid)
            if der[pos : pos + 1] == b"\x01":  # critical flag
                pos += 3
            if der[pos : pos + 1] != b"\x04":
                continue
            length = der[pos + 1]
            value = der[pos + 2 : pos + 2 + length]
            if value[:1] == b"\x0c":  # UTF8String inside the OCTET STRING
                value = value[2:]
            text = value.decode("ascii", "replace")
            if SHA.match(text):
                found.add(text)
    return found


def provenance_commits(document: str) -> set[str]:
    commits = set()
    for bundle in json.loads(document).get("attestation_bundles", []):
        for attestation in bundle.get("attestations", []):
            cert = attestation.get("verification_material", {}).get("certificate")
            if cert:
                commits |= certificate_commits(base64.b64decode(cert))
    return commits


def check(
    version: str,
    commit: str,
    get: Callable[[str], tuple[int, str]] = fetch,
    project: str = "chemilva",
) -> list[str]:
    """Names of the files already published; raises if one is not from ``commit``."""
    code, body = get(f"https://pypi.org/pypi/{project}/{version}/json")
    if code == 404:
        return []
    if code != 200:
        raise Mismatch(f"{project} {version}: registry lookup failed (HTTP {code})")
    names = [entry["filename"] for entry in json.loads(body)["urls"]]
    for name in names:
        code, body = get(f"https://pypi.org/integrity/{project}/{version}/{name}/provenance")
        if code != 200:
            raise Mismatch(f"{name} is published without a recorded commit (HTTP {code})")
        commits = provenance_commits(body)
        if commits != {commit}:
            raise Mismatch(
                f"{name} is already published from {', '.join(sorted(commits)) or 'an unrecorded commit'}, "
                f"not from {commit}; release a new version"
            )
    return names


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()
    if not SHA.match(args.commit):
        print("::error::--commit must be a full commit SHA", file=sys.stderr)
        return 1
    try:
        names = check(args.version, args.commit)
    except (Mismatch, ValueError, KeyError) as error:
        print(f"::error::{error}", file=sys.stderr)
        return 1
    print(f"{len(names)} file(s) already on PyPI, all from {args.commit}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
