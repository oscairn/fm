#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Shared plumbing for the release scripts: read release.conf, hash files."""
import hashlib
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, '..', '..'))


def conf(path=None):
    """Parse a release.conf's KEY=VALUE lines (the same file the sh scripts source)."""
    target = os.path.join(HERE, 'release.conf') if path is None else (
        path if os.path.isabs(path) else os.path.join(REPO, path))
    out = {}
    with open(target, encoding='utf-8') as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith('#'):
                continue
            key, _, value = line.partition('=')
            out[key] = value.strip().strip('"')
    return out


def asset_parts(c=None):
    """Parse ASSET_PARTS: semicolon-separated '<id> <version> <folder> [name]' entries."""
    c = conf() if c is None else c
    raw = c.get('ASSET_PARTS', '').strip()
    if not raw:
        return []
    out = []
    for entry in raw.split(';'):
        entry = entry.strip()
        if not entry:
            continue
        parts = entry.split(None, 3)
        if len(parts) < 3:
            raise SystemExit(f'release_conf: ASSET_PARTS entry {entry!r} must be "<id> <version> <folder> [name]"')
        asset_id, version, folder = parts[0], parts[1], parts[2]
        name = parts[3] if len(parts) == 4 else f"{c['PACKAGE_NAME']} {folder.lower()}"
        out.append({'id': asset_id, 'version': version, 'folder': folder, 'name': name,
                    'file': f'{asset_id}-{version}.zip'})
    return out


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()
