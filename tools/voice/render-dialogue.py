#!/usr/bin/env python3
"""Build content-addressed, offline Rose voice clips."""
import argparse
from dataclasses import dataclass, field
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

FFMPEG_ARGS = '-f f32le -ar 24000 -ac 1 -i pipe:0 -map_metadata -1 -c:a libmp3lame -b:a 48k -ar 24000 -ac 1 -threads 1 -write_xing 0 -id3v2_version 0 -write_id3v1 0 -f mp3'.split()
MAX_CLIP = 256 * 1024
MAX_TOTAL = 28 * 1024 * 1024

@dataclass(frozen=True)
class CloneReference:
    audio: Path = field(repr=False)
    text: str = field(repr=False)
    audio_sha256: str
    text_sha256: str

@dataclass(frozen=True)
class VoiceProfile:
    model: str
    revision: str
    instruct: str | None
    seed: int
    runtime: tuple[str, str, str, str]
    clone: CloneReference | None = None

def clip_identity(text, address, profile):
    recipe, source = 'rose-voice-v1', profile.instruct
    if profile.clone is not None:
        recipe = 'rose-voice-clone-v1'
        source = [profile.clone.audio_sha256, profile.clone.text_sha256]
    parts = [recipe, text, address, profile.model, profile.revision, source, profile.seed, list(profile.runtime), 'Vietnamese', FFMPEG_ARGS]
    digest = hashlib.sha256(json.dumps(parts, ensure_ascii=False, separators=(',', ':')).encode('utf-8')).digest()
    return digest.hex(), int.from_bytes(digest[:8], 'big') & ((1 << 63) - 1)

def probe(path):
    if not path.is_file() or path.is_symlink() or not 0 < path.stat().st_size <= MAX_CLIP:
        raise ValueError(f'invalid clip size or file: {path}')
    result = subprocess.run(['ffprobe', '-v', 'error', '-show_entries', 'stream=codec_name,sample_rate,channels,bit_rate', '-of', 'json', str(path)], check=True, capture_output=True, text=True)
    streams = json.loads(result.stdout)['streams']
    if len(streams) != 1 or any(str(streams[0].get(k)) != v for k, v in {'codec_name':'mp3', 'sample_rate':'24000', 'channels':'1', 'bit_rate':'48000'}.items()):
        raise ValueError(f'invalid MP3: {path}')
    return path.stat().st_size

def lines(data):
    for key, entries in data['lines'].items():
        for entry in entries:
            yield key, entry

def expected(text, address, profile):
    rendered = text.replace('{goi}', address).replace('{Goi}', address.capitalize())
    identity, seed = clip_identity(rendered, address, profile)
    return rendered, seed, f"voice/{'anh' if address == 'anh' else 'chi'}/{identity}.mp3"

def atomic_write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, name = tempfile.mkstemp(dir=path.parent, prefix='.rose-', suffix='.tmp')
    try:
        with os.fdopen(fd, 'wb') as f:
            f.write(content)
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)

def check(dialogue_path, out_dir, profile):
    data = json.loads(dialogue_path.read_text(encoding='utf-8'))
    seen = set()
    for _, entry in lines(data):
        text = entry['text']
        if '{ten}' in text:
            if 'audio' in entry: raise ValueError('named line has audio')
            continue
        refs = {a: expected(text, a, profile)[2] for a in ('anh', 'chị')}
        if entry.get('audio') != refs: raise ValueError('audio references do not match profile')
        seen.update(refs.values())
    if sum(probe(out_dir / ref) for ref in seen) > MAX_TOTAL: raise ValueError('audio exceeds total limit')

def render(dialogue_path, out_dir, profile, encode, *, samples=None):
    dialogue_path, out_dir = Path(dialogue_path), Path(out_dir).resolve()
    if samples is None:
        if out_dir != dialogue_path.parent.resolve():
            raise ValueError('bulk output must be dialogue parent')
        if out_dir.parent == out_dir:
            raise ValueError('voice ownership record must be outside the pack')
        dialogue_path = out_dir / dialogue_path.name
    data = json.loads(dialogue_path.read_text(encoding='utf-8'))
    if any((out_dir / directory).is_symlink() for directory in ('voice', 'voice/anh', 'voice/chi')):
        raise ValueError('voice output directories must not be symlinks')
    ownership_path = out_dir.parent / f'.{out_dir.name}-voice-owned.json'
    tool_dir = Path(__file__).resolve().parent
    repo = tool_dir.parent.parent
    canonical_rose = repo / 'characters' / 'rose-chibi'
    legacy_records = [out_dir / 'voice' / '.rose-voice-owned.json']
    output = str(out_dir)
    if out_dir == canonical_rose:
        # The checked-in Rose inventory is portable, but only for this checkout's pack.
        output = canonical_rose.relative_to(repo).as_posix()
        legacy_records.append(tool_dir / 'rose-voice-owned.json')

    def write_ownership(refs):
        record = {'output': output, 'clips': sorted(refs)}
        atomic_write(ownership_path, (json.dumps(record, indent=2) + '\n').encode())

    owned = set()
    if samples is None:
        for record in (ownership_path, *legacy_records):
            if not record.is_symlink() and record.exists():
                recorded = json.loads(record.read_text(encoding='utf-8'))
                if record == ownership_path:
                    # Old alias-keyed lists have no verifiable target. Keep their clips.
                    if not isinstance(recorded, dict) or recorded.get('output') != output:
                        continue
                    recorded = recorded.get('clips')
                if not isinstance(recorded, list) or any(not isinstance(ref, str) or not re.fullmatch(r'voice/(anh|chi)/[0-9a-f]{64}\.mp3', ref) for ref in recorded):
                    raise ValueError('invalid voice ownership record')
                owned.update(recorded)
    entries = [(key, entry) for key, entry in lines(data) if '{ten}' not in entry['text']]
    if samples is not None:
        if samples <= 0: raise ValueError('samples must be positive')
        # Round-robin keys so an audition spans the dialogue corpus.
        groups = {}
        for key, entry in entries: groups.setdefault(key, []).append(entry)
        entries = []
        while groups and len(entries) < samples:
            for key in list(groups):
                entries.append((key, groups[key].pop(0)))
                if not groups[key]: del groups[key]
                if len(entries) == samples: break
        if len(entries) < samples: raise ValueError('not enough sample lines')
    else:
        for _, entry in lines(data):
            if '{ten}' in entry['text']: entry.pop('audio', None)
    seen = set()
    index = []
    out_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.rose-', dir=out_dir) as staging:
        pending = {}
        total = 0
        for key, entry in entries:
            refs = {}
            for address in ('anh', 'chị'):
                text, seed, ref = expected(entry['text'], address, profile)
                path = out_dir / ref
                refs[address] = ref
                if ref not in seen:
                    try:
                        size = probe(path)
                    except (ValueError, OSError, subprocess.SubprocessError, KeyError, json.JSONDecodeError):
                        temp = Path(staging) / f'{len(pending)}.mp3'
                        encode(text, profile, seed, temp)
                        size = probe(temp)
                        pending[ref] = temp
                    total += size
                    if total > MAX_TOTAL: raise ValueError('audio exceeds total limit')
                    seen.add(ref)
                if samples is not None: index.append({'key': key, 'text': text, 'address': address, 'path': ref})
            entry['audio'] = refs
        if samples is None:
            # Existing unowned files are not ours until replacement succeeds.
            owned.update(ref for ref in pending if not os.path.lexists(out_dir / ref))
            write_ownership(owned)
            for record in legacy_records:
                record.unlink(missing_ok=True)
        for ref, temp in pending.items():
            path = out_dir / ref
            path.parent.mkdir(parents=True, exist_ok=True)
            os.replace(temp, path)
            if samples is None and ref not in owned:
                owned.add(ref)
                write_ownership(owned)
    if samples is not None:
        atomic_write(out_dir / 'index.json', (json.dumps(index, ensure_ascii=False, indent=2) + '\n').encode())
    else:
        atomic_write(dialogue_path, (json.dumps(data, ensure_ascii=False, indent=2) + '\n').encode())
        for ref in owned - seen:
            (out_dir / ref).unlink(missing_ok=True)
        write_ownership(owned & seen)

def make_encoder(profile):
    if not re.fullmatch(r'[0-9a-f]{40}', profile.revision): raise ValueError('revision must be a complete model commit')
    if profile.runtime[0] != '0.2.1': raise ValueError('v1 recipe requires OmniVoice 0.2.1')
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    os.environ['HF_HUB_OFFLINE'] = '1'
    os.environ['TRANSFORMERS_OFFLINE'] = '1'
    import torch
    import numpy as np
    from huggingface_hub import snapshot_download
    from omnivoice import OmniVoice
    torch.use_deterministic_algorithms(True)
    torch.backends.cudnn.deterministic = True
    torch.backends.cudnn.benchmark = False
    snapshot = snapshot_download(profile.model, revision=profile.revision, local_files_only=True)
    model = OmniVoice.from_pretrained(snapshot, revision=profile.revision, local_files_only=True, device_map='cuda', torch_dtype=torch.float16)
    if model.sampling_rate != 24000: raise ValueError('unexpected model sample rate')
    if profile.clone is None:
        voice = {'instruct': profile.instruct}
    else:
        ref = profile.clone
        # Do not chain errors that may contain the reference path or transcript.
        try:
            prompt = model.create_voice_clone_prompt(str(ref.audio), ref.text, preprocess_prompt=True)
        except Exception:
            raise RuntimeError('cannot prepare clone prompt; check the reference audio and transcript') from None
        try:
            audio_sha256 = hashlib.sha256(ref.audio.read_bytes()).hexdigest()
        except OSError:
            raise ValueError('cannot re-read --ref-audio after preparing the clone prompt') from None
        if audio_sha256 != ref.audio_sha256:
            raise ValueError('reference audio changed while preparing the clone prompt')
        voice = {'voice_clone_prompt': prompt}
    def encode(text, profile, seed, path):
        torch.manual_seed(seed)
        audio = model.generate(text=text, language='Vietnamese', speed=1.0, normalize_text=True, **voice)[0]
        pcm = np.asarray(audio, dtype='<f4')
        if pcm.ndim != 1 or not np.isfinite(pcm).all(): raise ValueError('invalid model waveform')
        subprocess.run(['ffmpeg', '-v', 'error', '-y', *FFMPEG_ARGS, str(path)], input=np.ascontiguousarray(pcm).tobytes(), check=True)
    return encode

def main():
    parser = argparse.ArgumentParser()
    for flag in ('dialogue', 'out', 'model', 'revision', 'seed'): parser.add_argument('--' + flag, required=True, type=int if flag == 'seed' else str)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('--instruct')
    source.add_argument('--ref-audio', type=Path)
    parser.add_argument('--ref-text-file', type=Path, help='UTF-8 transcript; required with --ref-audio only')
    parser.add_argument('--samples', type=int)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    if (args.ref_audio is None) != (args.ref_text_file is None):
        parser.error('--ref-audio and --ref-text-file must be used together')
    clone = None
    if args.ref_audio is not None:
        try:
            audio_sha256 = hashlib.sha256(args.ref_audio.read_bytes()).hexdigest()
        except OSError:
            parser.error('cannot read --ref-audio')
        try:
            transcript = args.ref_text_file.read_bytes()
            text = transcript.decode('utf-8')
        except (OSError, UnicodeError):
            parser.error('cannot read --ref-text-file as UTF-8')
        if not text.strip():
            parser.error('--ref-text-file must contain a nonempty transcript')
        clone = CloneReference(args.ref_audio, text, audio_sha256, hashlib.sha256(transcript).hexdigest())
    runtime = tuple(importlib.metadata.version(n) for n in ('omnivoice', 'torch', 'transformers')) + (subprocess.check_output(['ffmpeg', '-version'], text=True).splitlines()[0],)
    profile = VoiceProfile(args.model, args.revision, args.instruct, args.seed, runtime, clone)
    dialogue, out = Path(args.dialogue), Path(args.out)
    if args.check:
        out = out.resolve()
        if args.samples is not None or out != dialogue.parent.resolve(): parser.error('--check requires bulk output')
        check(out / dialogue.name, out, profile)
    else:
        encoder = None
        def lazy(text, p, seed, path):
            nonlocal encoder
            if encoder is None: encoder = make_encoder(p)
            encoder(text, p, seed, path)
        render(dialogue, out, profile, lazy, samples=args.samples)

if __name__ == '__main__': main()
