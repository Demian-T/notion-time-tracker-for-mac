#!/usr/bin/env python3
"""Fail if the repo contains a Notion token, a private page URL, or a remote webview connect-src."""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SKIP = {".git", "target", "node_modules", "gen"}
TOKEN = re.compile(r"(?:ntn_|secret_)[A-Za-z0-9]{10,}")
PAGE = re.compile(r"notion\.com/p/[0-9a-fA-F]{32}")
COLLECTION = re.compile(r"collection://[0-9a-fA-F-]{32,}")

hits = []
for path in ROOT.rglob("*"):
    if not path.is_file():
        continue
    if any(part in SKIP for part in path.parts):
        continue
    if path.suffix.lower() in {".png", ".icns", ".ico", ".woff2"}:
        continue
    text = path.read_bytes().decode("utf-8", errors="ignore")
    rel = path.relative_to(ROOT)
    for pattern in (TOKEN, PAGE, COLLECTION):
        if pattern.search(text):
            hits.append(f"{rel}: matched {pattern.pattern}")

conf = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text())
csp = conf["app"]["security"]["csp"]
connect = ""
for part in csp.split(";"):
    part = part.strip()
    if part.startswith("connect-src"):
        connect = part
hosts = re.findall(r"https?://([A-Za-z0-9.-]+)", connect)
remote = [host for host in hosts if host != "ipc.localhost"]
if remote:
    hits.append(f"connect-src lists a remote host: {remote}")
if "connect-src" not in csp:
    hits.append("CSP has no connect-src")

if hits:
    print("\n".join(hits))
    sys.exit(1)
print("secret scan ok")
