#!/usr/bin/env python3
"""Check Rose's coverage and content, using the pack validator for the schema."""
import argparse
import base64
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unicodedata

from rose_pack_staging import stage_clips

ROOT = Path(__file__).resolve().parent.parent
WEBP = base64.b64decode('UklGRhoAAABXRUJQVlA4TA0AAAAvAUAAEAcQERGIiP4HAA==')


def required_counts(manifest: dict) -> dict[str, int]:
    counts = {f'greet.{x}': 8 for x in ('morning', 'forenoon', 'noon', 'afternoon', 'evening')}
    counts.update({'greet.comeback': 10, 'idle.chat': 80, 'idle.night': 15,
                   'click.busy': 12, 'click.burst': 12, 'drag.start': 8, 'drag.drop': 8,
                   'dock.enter': 8, 'invite.game': 6, 'work.start': 20, 'work.thinking': 25,
                   'work.success': 25, 'work.failure': 20, 'work.long': 10, 'work.multi': 8})
    counts.update({f'work.tool.{x}': 8 for x in ('read', 'code_edit', 'search', 'shell', 'test', 'mcp', 'subagent', 'other')})
    counts.update({f'care.{x}': 10 for x in ('late-night', 'stuck', 'sit')})
    interactions = manifest.get('interactions', {})
    counts.update({f"click.{x['id']}": 12 for x in interactions.get('zones', [])})
    counts.update({f"menu.{x['id']}": 4 if x['id'] == 'lion-dance' else 12 for x in interactions.get('menu', [])})
    counts.update({f'festival.{pose}': 5 for entry in interactions.get('calendar', []) for pose in entry['poses']})
    return counts


def normalize(text):
    return ' '.join(unicodedata.normalize('NFC', text).casefold().split())


def check_content(manifest: dict, dialogue: dict, blocked: list[str]) -> list[str]:
    errors = []
    if dialogue.get('address') != {'default': 'anh', 'choices': ['anh', 'chị']}:
        errors.append('address: expected default anh and choices [anh, chị]')
    lines = dialogue.get('lines', {})
    for key, minimum in required_counts(manifest).items():
        if len(lines.get(key, [])) < minimum:
            errors.append(f'{key}: requires {minimum} lines, found {len(lines.get(key, []))}')
    seen = {}
    patterns = [(word, re.compile(r'(?<!\w)' + re.escape(normalize(word)) + r'(?!\w)')) for word in blocked if word.strip()]
    pronoun = re.compile(r'(?<!\w)(?:tôi|mình|tớ|tao|(?<!người )(?<!chúng )ta)(?!\w)')
    for key, entries in lines.items():
        for index, line in enumerate(entries, 1):
            text = line['text']
            norm = normalize(text)
            location = f'{key}[{index}]'
            if norm in seen:
                errors.append(f'{location}: duplicate of {seen[norm]}')
            else:
                seen[norm] = location
            for word, pattern in patterns:
                if pattern.search(norm):
                    errors.append(f'{location}: blocked phrase {word}')
            match = pronoun.search(norm)
            if match:
                errors.append(f'{location}: wrong first-person pronoun {match.group()}')
    return errors


def stage_motion(manifest: dict, source: Path, pack: Path):
    motion = manifest.get('motion') or {}
    assets = {clip['sheet'] for clip in motion.get('clips', {}).values()}
    for layer in (motion.get('rig') or {}).get('layers', []):
        assets.add(layer['asset'])
        assets.update(layer.get('variants', {}).values())
    source = source.resolve()
    for asset in assets:
        path = Path(asset)
        src = source / path
        if path.is_absolute() or '..' in path.parts or src.resolve() != src or not src.is_file():
            raise ValueError(f'unsafe motion asset path: {asset}')
        target = pack / path
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, target)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--pack-cli', required=True)
    parser.add_argument('manifest', type=Path)
    parser.add_argument('dialogue', type=Path)
    args = parser.parse_args()
    try:
        manifest = json.loads(args.manifest.read_text(encoding='utf-8'))
        dialogue = json.loads(args.dialogue.read_text(encoding='utf-8'))
        blocked = (ROOT / 'tools/rose-dialogue-blocklist.txt').read_text(encoding='utf-8').splitlines()
        with tempfile.TemporaryDirectory() as tmp:
            pack = Path(tmp)
            if 'dialogue' not in manifest:
                manifest['dialogue'] = {'file': 'dialogue.vi.json', 'lang': 'vi'}
            name = manifest['dialogue']['file']
            parts = name.split('/')
            if (name == 'manifest.json' or not name.endswith('.json') or
                    any(not part or part.startswith('.') or '..' in part or ':' in part or '\\' in part for part in parts)):
                raise ValueError(f'unsafe dialogue path: {name}')
            (pack / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False), encoding='utf-8')
            dialogue_path = pack.joinpath(*parts)
            dialogue_path.parent.mkdir(parents=True, exist_ok=True)
            dialogue_path.write_bytes(args.dialogue.read_bytes())
            assets = {v['asset'] for v in [*manifest['states'].values(), *manifest.get('poses', {}).values()]}
            png = (ROOT / 'characters/test-pack/poses/idle.png').read_bytes()
            for asset in assets:
                path = Path(asset)
                if path.is_absolute() or '..' in path.parts:
                    raise ValueError(f'unsafe asset path: {asset}')
                target = pack / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(WEBP if path.suffix.lower() == '.webp' else png)
            stage_motion(manifest, args.manifest.parent, pack)
            stage_clips(dialogue, args.dialogue.absolute().parent, pack)
            result = subprocess.run([args.pack_cli, 'validate', str(pack)], capture_output=True, text=True)
            if result.returncode:
                print(result.stderr, file=sys.stderr, end='')
                return 1
        errors = check_content(manifest, dialogue, blocked)
        for error in errors:
            print(error, file=sys.stderr)
        return bool(errors)
    except (OSError, ValueError, KeyError, TypeError) as exc:
        print(f'checker: {exc}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
