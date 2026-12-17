#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Write oscairn-release.json (the release manifest) from the files in a dist directory.

    manifest.py <tag> <distdir> [outfile]        outfile: <distdir>/oscairn-release.json

<tag> is this repo's release tag, oscairn-vX.Y.Z (upstream v* tags exist, hence the
prefix; until the packages schema adopts it, source.tag stays the real tag name).
The version comes from the tag and must equal the version the plugin itself reports
in its clap_plugin_descriptor_t (version.py) and the CMake project version. The
builds rows come from every <NAME>-<platform>.clap found in <distdir>. With INIT_FILE
in release.conf, the init library archive <distdir>/<INIT_FILE> is named in `init` and,
at the release's version, in `dependencies.packages`. With ASSET_PARTS in release.conf, each
folder is checked (model-check for Models/) and zipped deterministically as
<distdir>/<id>-<version>.zip, listed under `assets` and referenced from `plugins[0].assets`.
"""
import datetime
import json
import os
import re
import subprocess
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from release_conf import REPO, asset_parts, conf, sha256
from version import descriptor

EPOCH = (1980, 1, 1, 0, 0, 0)
PLATFORMS = {'linux-arm64', 'linux-x86_64', 'macos-arm64', 'macos-x86_64', 'windows-x86_64'}


def pack_asset_part(part, dist):
    """Zip <folder> deterministically as <dist>/<id>-<version>.zip, running model-check for Models."""
    folder = part['folder']
    root = os.path.join(REPO, folder)
    if not os.path.isdir(root):
        sys.exit(f'manifest.py: ASSET_PARTS folder {folder!r} not found in {REPO}')
    entries = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if not d.startswith('.'))
        for name in sorted(filenames):
            if name.startswith('.'):
                continue
            full = os.path.join(dirpath, name)
            rel = os.path.relpath(full, REPO).replace(os.sep, '/')
            entries.append((rel, full))
    entries.sort(key=lambda item: item[0])
    if not entries:
        sys.exit(f'manifest.py: ASSET_PARTS folder {folder!r} has no files')
    if folder == 'Models':
        jsons = [rel for rel, _ in entries if rel.endswith('.json')]
        if not jsons or len(jsons) != len(entries):
            sys.exit(f'manifest.py: {folder!r} must hold only .json model files')
        subprocess.run(['cargo', 'run', '--quiet', '--locked', '--release', '-p', 'fmbench', '--bin', 'model-check', '--'] + jsons,
                       cwd=REPO, check=True)
    out = os.path.join(dist, part['file'])
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
        for arcname, full in entries:
            info = zipfile.ZipInfo(arcname, EPOCH)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            with open(full, 'rb') as f:
                z.writestr(info, f.read())
    return {
        'id': part['id'],
        'version': part['version'],
        'name': part['name'],
        'file': part['file'],
        'sha256': sha256(out),
        'size': os.path.getsize(out),
    }


def pack_layouts(dist):
    """Zip Layouts/ deterministically as <dist>/layouts.zip with paths relative to Layouts/."""
    root = os.path.join(REPO, 'Layouts')
    if not os.path.isdir(root):
        return None
    entries = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if not d.startswith('.'))
        for name in sorted(filenames):
            if name.startswith('.'):
                continue
            full = os.path.join(dirpath, name)
            if not os.path.isfile(full):
                continue
            rel = os.path.relpath(full, root).replace(os.sep, '/')
            entries.append((rel, full))
    entries.sort(key=lambda item: item[0])
    if not entries:
        return None
    out = os.path.join(dist, 'layouts.zip')
    with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
        for arcname, full in entries:
            info = zipfile.ZipInfo(arcname, EPOCH)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            with open(full, 'rb') as f:
                z.writestr(info, f.read())
    return {
        'file': 'layouts.zip',
        'sha256': sha256(out),
        'size': os.path.getsize(out),
    }


def git(*args):
    return subprocess.run(('git', '-C', REPO) + args, capture_output=True, text=True,
                          check=True).stdout.strip()


def clap_version():
    text = open(os.path.join(REPO, conf()['CLAP_VERSION_FILE']), encoding='utf-8').read()
    v = {k: re.search(rf'#define CLAP_VERSION_{k} (\d+)', text).group(1)
         for k in ('MAJOR', 'MINOR', 'REVISION')}
    return f"{v['MAJOR']}.{v['MINOR']}.{v['REVISION']}"


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit('usage: manifest.py <tag> <distdir> [outfile]')
    c = conf()
    tag, dist = sys.argv[1], sys.argv[2]
    out = sys.argv[3] if len(sys.argv) == 4 else os.path.join(dist, 'oscairn-release.json')

    m = re.fullmatch(re.escape(c['TAG_PREFIX']) + r'v([0-9]+\.[0-9]+\.[0-9]+)', tag)
    if not m:
        sys.exit(f"manifest.py: tag {tag!r} is not {c['TAG_PREFIX']}vX.Y.Z")
    version = m.group(1)

    plugin = descriptor()
    if plugin['version'] != version:
        sys.exit(f"manifest.py: tag {tag} says {version} but the plugin "
                 f"({c['PLUGIN_VERSION_FILE']}) reports {plugin['version']}")
    cmakelists = os.path.join(REPO, 'CMakeLists.txt')
    if os.path.isfile(cmakelists):  # a cargo plugin has none: its version is the descriptor's
        cmake = re.search(r'project\(\w+ VERSION ([0-9]+\.[0-9]+\.[0-9]+)',
                          open(cmakelists, encoding='utf-8').read()).group(1)
        if cmake != version:
            sys.exit(f'manifest.py: tag says {version} but CMakeLists.txt says {cmake}')

    builds = []
    for name in sorted(os.listdir(dist)):
        m = re.fullmatch(re.escape(c['NAME']) + r'-([a-z0-9_]+-[a-z0-9_]+)\.clap', name)
        if not m:
            continue
        platform = m.group(1)
        if platform not in PLATFORMS:
            sys.exit(f'manifest.py: {name}: platform {platform!r} is not in the accepted set '
                     f'({", ".join(sorted(PLATFORMS))})')
        path = os.path.join(dist, name)
        builds.append({'platform': platform, 'file': name,
                       'sha256': sha256(path), 'size': os.path.getsize(path)})
    if not builds:
        sys.exit(f"manifest.py: no {c['NAME']}-<platform>.clap found in {dist}")

    license_files = []
    for pair in c['LICENSE_FILES'].split():
        path = os.path.join(dist, 'licenses', pair.split('=', 1)[1])
        if not os.path.isfile(path):
            sys.exit(f'manifest.py: {path} missing; run tools/release/licenses.sh first')
        license_files.append({'file': 'licenses/' + pair.split('=', 1)[1], 'sha256': sha256(path)})

    revision = git('rev-parse', 'HEAD')
    if not re.fullmatch(r'[0-9a-f]{40}', revision):
        sys.exit(f'manifest.py: HEAD is not a full commit hash: {revision!r}')
    if c.get('OSCAIRN_CLAP_SUBMODULE'):  # a submodule: the pin is the commit HEAD records for it
        oscairn_clap = git('ls-tree', 'HEAD', c['OSCAIRN_CLAP_SUBMODULE']).split()[2]
    else:
        oscairn_clap = json.load(open(os.path.join(REPO, c['OSCAIRN_CLAP_UPSTREAM']), encoding='utf-8'))['commit']

    plugin_row = {'format': 'clap', 'id': plugin['id'], 'version': plugin['version'],
                  'name': plugin['name'], 'kind': c['PLUGIN_KIND']}
    if c.get('OPENS_STATE_FROM'):
        claim_id, _, oldest = c['OPENS_STATE_FROM'].partition(' ')
        if claim_id != plugin['id']:
            sys.exit(f"manifest.py: OPENS_STATE_FROM names {claim_id!r}, the plugin is {plugin['id']!r}")
        plugin_row['opensStateFrom'] = oldest
        if c.get('SOUND_CHANGES'):
            plugin_row['soundChanges'] = c['SOUND_CHANGES']
    elif c.get('SOUND_CHANGES'):
        sys.exit('manifest.py: SOUND_CHANGES without OPENS_STATE_FROM')

    parts = asset_parts(c)
    if parts:
        plugin_row['assets'] = [{'id': p['id'], 'version': p['version']} for p in parts]

    manifest = {
        'format': 'oscairn.plugin-release',
        'version': 1,
        'package': {'id': c['PACKAGE_ID'], 'version': version, 'name': c['PACKAGE_NAME'],
                    'summary': c['PACKAGE_SUMMARY']},
        'plugins': [plugin_row],
        'builds': builds,
        'source': {'url': c['SOURCE_URL'], 'revision': revision, 'tag': tag},
        'license': c['LICENSE'],
        'licenseFiles': license_files,
        'clap': clap_version(),
        'oscairnClap': oscairn_clap,
    }
    if parts:
        manifest['assets'] = [pack_asset_part(p, dist) for p in parts]
    layouts = pack_layouts(dist)
    if layouts:
        manifest['layouts'] = layouts
    if c.get('INIT_FILE'):
        # The init library (init_library.py): a package of its own, at this release's version, and a file of the release.
        path = os.path.join(dist, c['INIT_FILE'])
        if not os.path.isfile(path):
            sys.exit(f"manifest.py: {path} missing; run tools/release/init_library.py first")
        manifest['dependencies'] = {'packages': [{'id': c['INIT_LIBRARY_ID'], 'version': version}]}
        manifest['init'] = {'library': {'file': c['INIT_FILE'], 'sha256': sha256(path), 'size': os.path.getsize(path),
                                        'license': c['INIT_LICENSE']},
                            'sound': c['INIT_SOUND']}
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(manifest, f, indent=2)
        f.write('\n')
    print(f"manifest.py: wrote {out} ({len(builds)} build(s), package {version}, "
          f"commit {revision[:12]}, built {datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d})")


if __name__ == '__main__':
    main()
