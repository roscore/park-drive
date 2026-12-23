#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if command -v python >/dev/null && python -c "import sys; assert sys.version_info.major == 3" 2>/dev/null; then
    runtime=python
else
    runtime=python3
fi
"$runtime" - "$@" <<'PY'
"""Scan files known to Git and non-ignored additions, including this script."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

forbidden = re.compile(
    r'^(?:claude\.md|task.*\.md|\.env(?:\..*)?|.*\.(?:pem|p12|pfx|key|js|mjs|cjs)|'
    r'id_(?:rsa|ed25519)|credentials\.json|\.npmrc)$', re.I)
rules = {
    "token": r'\b(?:gh[pousr]_[\w]{12,}|github_pat_[\w]{12,}|AKIA[A-Z0-9]{16}|'
             r'AIza[\w-]{32,}|sk-[\w-]{16,}|xox[baprs]-[\w-]{10,})',
    "bearer": r'(?i)\bbearer\s+[A-Za-z0-9_.-]{12,}',
    "private key": r'-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----',
    "secret assignment": r'''(?i)\b(?:api[_-]?key|(?:[a-z]+[_-])?secret|(?:access|auth|bearer|github|api)[_-]?token|password|passwd|token|client[_-]?secret)["']?\s*[:=]\s*["']?[^\s"'{}$]{6,}''',
    "local path": r'''(?i)(?:\b[a-z]:[\\/]|\\\\[\w.-]+\\|(?:^|[\s"'=(\x60])(?:~|/(?:home|users|root|tmp|var|opt|mnt|media|data|work|workspace|projects|private|etc|usr|srv|volumes))[/\\])''',
    "absolute URL": r'(?i)\b(?:https?|ftp|file|wss?)://',
}
patterns = {k: re.compile(v) for k, v in rules.items()}

# Only reviewed data citations. No runtime fetches.
sources = re.compile(
    r'\s*"(?:spec|radius|sales|source|colors|differential|output)_url": "https' + r'://(?:'
    r'www\.(?:auto-data\.net|kia\.com|carexpert\.com\.au|tesla\.com|byd\.com)|'
    r'(?:www|dmassets)\.hyundai\.com|cdn\.hyundai\.co\.za|bydautomotive\.com\.au|'
    r'birdsauto\.com|cleantechnica\.com|auto\.danawa\.com|www\.carisyou\.com|insightbenz\.co\.kr|carprism\.tmhub\.co\.kr|datafact\.org)/[a-zA-Z0-9./_%#?=&-]+",?')

def scan():
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"])
    errors = []
    for name in set(files.split(b"\0")) - {b""}:
        path = Path(os.fsdecode(name))
        if forbidden.match(path.name) or any(part.lower() in {".claude", ".ssh"} for part in path.parts):
            errors.append((path, "forbidden file"))
            continue
        if path.is_symlink():
            errors.append((path, "symlink"))
            continue
        if not path.exists():
            continue
        if not path.is_file():
            errors.append((path, "unexpected directory"))
            continue
        blob = path.read_bytes()
        if blob.startswith((b"GIF89a", b"GIF87a")) and path.suffix == ".gif":
            continue
        if blob.startswith(b"\x89PNG\r\n\x1a\n") and path.suffix == ".png":
            continue
        source = blob.decode("utf-8", "replace")
        if path.name == "Cargo.lock":
            # Cargo writes a fixed registry identifier on every package.
            source = source.replace('source = "registry+https' + '://github.com/rust-lang/crates.io-index"', '')
        for line_no, line in enumerate(source.splitlines(), 1):
            for label, pattern in patterns.items():
                if (label == "absolute URL" and path.as_posix() in {"data/cars/v0.2.json", "data/cars/park-drive.json"}
                        and sources.fullmatch(line)):
                    continue
                if (label == "absolute URL" and path.as_posix() == "src/game.rs"
                        and re.fullmatch(r'\s*(bay|aisle)_url: "https' + r'://www\.law\.go\.kr/LSW/lsLinkCommonInfo\.do\?chrClsCd=010202&lsJoLnkSeq=[0-9]+",', line)):
                    continue
                if pattern.search(line):
                    errors.append((path, f"{line_no}: {label}"))
    return errors

def positive_probe():
    root = Path.cwd()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            os.chdir(tmp)
            subprocess.run(["git", "init", "-q"], check=True)
            Path("tracked").write_text("gh" + "p_" + "X" * 36)
            subprocess.run(["git", "add", "tracked"], check=True)
            Path("new file").write_text("C:" + chr(92) + "Users" + chr(92) + "sample\n" + "/ho" + "me/example\n")
            Path(".env.probe").touch()
            hits = scan()
            assert {str(p) for p, _ in hits} == {"tracked", "new file", ".env.probe"} and len(hits) == 4, hits
            os.chdir(root)
    finally:
        os.chdir(root)

positive_probe()
issues = scan()
for path, reason in issues:
    print(f"{path}: {reason}", file=sys.stderr)
if issues:
    sys.exit(1)
print("Privacy check and positive probe passed")
PY
