#!/usr/bin/env python3
"""Write a G3-compatible copy of a G4 growth save or U2AC1 export. No in-place edits."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re

MAX_JSON = 65_536
MAX_CODE = 6 + 16 + 1 + 87_382


def checksum(raw):
    return hashlib.sha256(raw).hexdigest()[:16].encode()


def convert(raw, portable):
    if portable:
        match = re.fullmatch(rb'U2AC1-([0-9a-f]{16})-([A-Za-z0-9_-]+)', raw.strip())
        if not match:
            raise ValueError('invalid U2AC1 format')
        expected, payload = match.groups()
        raw = base64.urlsafe_b64decode(payload + b'=' * (-len(payload) % 4))
        if checksum(raw) != expected:
            raise ValueError('save checksum mismatch')
    if len(raw) > MAX_JSON:
        raise ValueError('save is too large')
    save = json.loads(raw.decode('utf-8'))
    if not isinstance(save, dict) or save.get('schema_version') != 1:
        raise ValueError('expected Group 3/4 growth schema version 1')
    # G3 already knows both keyword achievement IDs; only the counter is new on disk.
    save.pop('keyword_count', None)
    raw = json.dumps(save, ensure_ascii=False, separators=(',', ':'), allow_nan=False).encode()
    if len(raw) > MAX_JSON:
        raise ValueError('converted save is too large')
    if portable:
        return b'U2AC1-' + checksum(raw) + b'-' + base64.urlsafe_b64encode(raw).rstrip(b'=') + b'\n'
    return raw


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--portable', action='store_true', help='input/output are U2AC1 text files')
    parser.add_argument('original', type=Path)
    parser.add_argument('compatible_copy', type=Path)
    args = parser.parse_args()
    try:
        limit = MAX_CODE + 2 if args.portable else MAX_JSON
        with args.original.open('rb') as source:
            raw = source.read(limit + 1)
        if len(raw) > limit:
            raise ValueError('save is too large')
        converted = convert(raw, args.portable)
        os.umask(0o077)
        with args.compatible_copy.open('xb') as out:
            out.write(converted)
            out.flush()
            os.fsync(out.fileno())
    except (OSError, ValueError) as error:
        parser.exit(1, f'rollback: {error}\n')


if __name__ == '__main__':
    main()
