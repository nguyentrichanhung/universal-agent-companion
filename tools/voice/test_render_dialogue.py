import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import traceback
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

spec = importlib.util.spec_from_file_location('renderer', Path(__file__).with_name('render-dialogue.py'))
r = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = r
spec.loader.exec_module(r)

class RendererTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name) / 'pack'
        self.root.mkdir()
        self.renderer_path = patch.object(r, '__file__', str(self.root / 'render-dialogue.py'))
        self.renderer_path.start()
        self.addCleanup(self.renderer_path.stop)
        self.dialogue = self.root / 'dialogue.vi.json'
        self.profile = r.VoiceProfile('model', 'rev', 'female', 17, ('o', 't', 'x', 'f'))
        self.calls = []
        self.probe = patch.object(r, 'probe', lambda p: p.stat().st_size)
        self.probe.start()
        self.addCleanup(self.probe.stop)
    def save(self, lines):
        self.dialogue.write_text(json.dumps({'lines': {'greet': [{'text': t} for t in lines]}}, ensure_ascii=False), encoding='utf-8')
    def encode(self, text, profile, seed, path):
        self.calls.append(text)
        path.write_bytes(b'mp3')
    def render(self, **kw):
        r.render(self.dialogue, self.root, self.profile, self.encode, **kw)
    def test_ownership_record_is_outside_pack(self):
        self.save(['Chào {goi}'])
        self.render()
        self.assertTrue((self.root.parent / '.pack-voice-owned.json').is_file())
        self.assertFalse((self.root / 'voice' / '.rose-voice-owned.json').exists())

    def test_alternating_outputs_keep_ownership_separate(self):
        self.save(['{goi} old'])
        self.render()
        old = json.loads(self.dialogue.read_text())['lines']['greet'][0]['audio']['anh']
        other = self.root.parent / 'other'
        other.mkdir()
        other_dialogue = other / 'dialogue.vi.json'
        other_dialogue.write_text(json.dumps({'lines': {'greet': [{'text': '{goi} other'}]}}))
        collision = other / old
        collision.parent.mkdir(parents=True)
        collision.write_bytes(b'foreign')
        r.render(other_dialogue, other, self.profile, self.encode)
        self.assertEqual(collision.read_bytes(), b'foreign')
        self.save(['{goi} new'])
        self.render()
        self.assertFalse((self.root / old).exists())
        self.assertEqual(collision.read_bytes(), b'foreign')
        self.assertTrue((self.root.parent / '.pack-voice-owned.json').is_file())
        self.assertTrue((self.root.parent / '.other-voice-owned.json').is_file())

    def test_retargeted_output_alias_does_not_own_the_other_packs_clip(self):
        alias = self.root.parent / 'current'
        alias.symlink_to(self.root, target_is_directory=True)
        self.save(['old'])
        r.render(alias / self.dialogue.name, alias, self.profile, self.encode)
        ref = r.expected('old', 'anh', self.profile)[2]
        other = self.root.parent / 'other'
        foreign = other / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign')
        (other / self.dialogue.name).write_text(json.dumps({'lines': {'greet': [{'text': 'new'}]}}))
        alias.unlink()
        alias.symlink_to(other, target_is_directory=True)
        r.render(alias / self.dialogue.name, alias, self.profile, self.encode)
        self.assertEqual(foreign.read_bytes(), b'foreign')
        self.assertTrue((self.root / ref).is_file())

    def test_cli_dot_output_keeps_record_beside_the_pack(self):
        self.save(['hello'])
        cwd = Path.cwd()
        try:
            os.chdir(self.root)
            self.run_cli('--instruct', 'voice', '--out', '.')
        finally:
            os.chdir(cwd)
        self.assertFalse(list(self.root.glob('.*-voice-owned.json')))
        self.assertTrue((self.root.parent / '.pack-voice-owned.json').is_file())

    def test_mismatched_and_unbound_sibling_records_do_not_own_clips(self):
        self.save(['new'])
        foreign_ref = r.expected('old', 'anh', self.profile)[2]
        foreign = self.root / foreign_ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign')
        record = self.root.parent / '.pack-voice-owned.json'
        for contents in ([foreign_ref], {'output': str(self.root / 'other'), 'clips': [foreign_ref]}):
            with self.subTest(contents=contents):
                record.write_text(json.dumps(contents))
                self.render()
                self.assertEqual(foreign.read_bytes(), b'foreign')

    def test_output_alias_retargeted_during_encoding_cannot_redirect_publication(self):
        self.save(['hello'])
        alias = self.root.parent / 'current'
        alias.symlink_to(self.root, target_is_directory=True)
        other = self.root.parent / 'other'
        other.mkdir()
        def encode(text, profile, seed, path):
            if not self.calls:
                alias.unlink()
                alias.symlink_to(other, target_is_directory=True)
            self.encode(text, profile, seed, path)
        r.render(alias / self.dialogue.name, alias, self.profile, encode)
        self.assertEqual(list(other.iterdir()), [])
        self.assertEqual(len(list(self.root.rglob('*.mp3'))), 2)

    def test_legacy_ownership_migrates_and_cleans_obsolete_clips(self):
        self.save(['{goi} old'])
        self.render()
        record = self.root.parent / '.pack-voice-owned.json'
        refs = json.loads(record.read_text())['clips']
        legacy = self.root / 'voice' / '.rose-voice-owned.json'
        legacy.write_text(json.dumps(refs))
        record.unlink()
        self.save(['{goi} new'])
        self.render()
        self.assertTrue(record.is_file())
        self.assertFalse(legacy.exists())
        for ref in refs:
            self.assertFalse((self.root / ref).exists())

    def test_script_record_migrates_only_for_canonical_rose_output(self):
        repo = self.root.parent / 'repo'
        tool = repo / 'tools' / 'voice'
        tool.mkdir(parents=True)
        rose = repo / 'characters' / 'rose-chibi'
        rose.mkdir(parents=True)
        legacy = tool / 'rose-voice-owned.json'
        ref = 'voice/anh/' + 'a' * 64 + '.mp3'
        legacy.write_text(json.dumps([ref]))
        foreign = self.root / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign')
        self.save(['other'])
        with patch.object(r, '__file__', str(tool / 'render-dialogue.py')):
            self.render()
            self.assertEqual(foreign.read_bytes(), b'foreign')
            self.assertTrue(legacy.exists())
            old = rose / ref
            old.parent.mkdir(parents=True)
            old.write_bytes(b'old')
            dialogue = rose / 'dialogue.vi.json'
            dialogue.write_text(json.dumps({'lines': {'greet': [{'text': 'new'}]}}))
            record = rose.parent / '.rose-chibi-voice-owned.json'
            sibling_ref = 'voice/anh/' + 'b' * 64 + '.mp3'
            sibling_clip = rose / sibling_ref
            sibling_clip.write_bytes(b'sibling')
            record.write_text(json.dumps({'output': 'characters/rose-chibi', 'clips': [sibling_ref]}))
            r.render(dialogue, rose, self.profile, self.encode)
        self.assertFalse(old.exists())
        self.assertFalse(sibling_clip.exists())
        self.assertFalse(legacy.exists())
        self.assertTrue(record.exists())

    def test_ownership_write_failure_does_not_publish_clips(self):
        self.save(['{goi}'])
        original_dialogue = self.dialogue.read_bytes()
        record = self.root.parent / '.pack-voice-owned.json'
        real_write = r.atomic_write
        def deny_record(path, content):
            if path == record:
                raise PermissionError('read-only output parent')
            return real_write(path, content)
        with patch.object(r, 'atomic_write', side_effect=deny_record):
            with self.assertRaisesRegex(PermissionError, 'read-only output parent'):
                self.render()
        self.assertEqual(self.dialogue.read_bytes(), original_dialogue)
        self.assertFalse(record.exists())
        self.assertEqual(list(self.root.rglob('*.mp3')), [])

    def test_invalid_unowned_clip_survives_failed_install_and_later_cleanup(self):
        self.save(['{goi} old'])
        ref = r.expected('{goi} old', 'anh', self.profile)[2]
        foreign = self.root / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign invalid')
        real_replace = r.os.replace
        def probe(path):
            if path == foreign:
                raise ValueError('invalid clip')
            return path.stat().st_size
        def fail_install(src, dst):
            if Path(dst) == foreign:
                raise OSError('installation failed')
            return real_replace(src, dst)
        with patch.object(r, 'probe', side_effect=probe), patch.object(r.os, 'replace', side_effect=fail_install):
            with self.assertRaisesRegex(OSError, 'installation failed'):
                self.render()
        self.assertEqual(foreign.read_bytes(), b'foreign invalid')
        self.save(['{goi} new'])
        self.render()
        self.assertEqual(foreign.read_bytes(), b'foreign invalid')

    def test_invalid_unowned_clip_survives_failed_legacy_removal(self):
        self.save(['{goi} old'])
        ref = r.expected('{goi} old', 'anh', self.profile)[2]
        foreign = self.root / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign invalid')
        legacy = self.root / 'voice' / '.rose-voice-owned.json'
        legacy.write_text('[]')
        unlink = Path.unlink
        def deny_legacy(path, *args, **kwargs):
            if path == legacy:
                raise PermissionError('legacy removal failed')
            return unlink(path, *args, **kwargs)
        def probe(path):
            if path == foreign:
                raise ValueError('invalid clip')
            return path.stat().st_size
        with patch.object(r, 'probe', side_effect=probe), patch.object(Path, 'unlink', deny_legacy):
            with self.assertRaisesRegex(PermissionError, 'legacy removal failed'):
                self.render()
        self.save(['{goi} new'])
        self.render()
        self.assertEqual(foreign.read_bytes(), b'foreign invalid')

    def test_failed_ownership_update_keeps_replacement_unowned(self):
        self.save(['{goi} old'])
        ref = r.expected('{goi} old', 'anh', self.profile)[2]
        foreign = self.root / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign invalid')
        record = self.root.parent / '.pack-voice-owned.json'
        original_write = r.atomic_write
        writes = 0
        def fail_second_record(path, content):
            nonlocal writes
            if path == record:
                writes += 1
                if writes == 2:
                    raise OSError('ownership update failed')
            return original_write(path, content)
        def probe(path):
            if path == foreign:
                raise ValueError('invalid clip')
            return path.stat().st_size
        with patch.object(r, 'probe', side_effect=probe), patch.object(r, 'atomic_write', side_effect=fail_second_record):
            with self.assertRaisesRegex(OSError, 'ownership update failed'):
                self.render()
        self.assertEqual(foreign.read_bytes(), b'mp3')
        self.save(['{goi} new'])
        self.render()
        self.assertEqual(foreign.read_bytes(), b'mp3')

    def test_successfully_replaced_invalid_clip_is_owned(self):
        self.save(['{goi} old'])
        ref = r.expected('{goi} old', 'anh', self.profile)[2]
        foreign = self.root / ref
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign invalid')
        def probe(path):
            if path == foreign and path.read_bytes() == b'foreign invalid':
                raise ValueError('invalid clip')
            return path.stat().st_size
        with patch.object(r, 'probe', side_effect=probe):
            self.render()
        self.assertEqual(foreign.read_bytes(), b'mp3')
        self.save(['{goi} new'])
        self.render()
        self.assertFalse(foreign.exists())

    def test_read_only_tool_directory_does_not_receive_writes(self):
        tool_dir = self.root.parent / 'tool'
        tool_dir.mkdir(mode=0o555)
        self.addCleanup(tool_dir.chmod, 0o755)
        self.save(['{goi}'])
        original = r.atomic_write
        def writable_output_only(path, content):
            if Path(path).parent == tool_dir:
                raise PermissionError('read-only tool directory')
            return original(path, content)
        with patch.object(r, '__file__', str(tool_dir / 'render-dialogue.py')), patch.object(r, 'atomic_write', side_effect=writable_output_only):
            self.render()
        self.assertTrue((self.root.parent / '.pack-voice-owned.json').is_file())

    def test_incremental_per_rendered_text(self):
        self.save(['{Goi} ơi', 'Chào {goi}', 'Xin chào {ten}'])
        self.render(); self.assertEqual(self.calls, ['Anh ơi', 'Chị ơi', 'Chào anh', 'Chào chị'])
        data = json.loads(self.dialogue.read_text()); self.assertNotIn('audio', data['lines']['greet'][2])
        self.calls.clear(); self.render(); self.assertEqual(self.calls, [])
        data['lines']['greet'].reverse(); self.dialogue.write_text(json.dumps(data), encoding='utf-8'); self.render(); self.assertEqual(self.calls, [])
        data['lines']['greet'][1]['text'] = 'Mời {goi}'; self.dialogue.write_text(json.dumps(data), encoding='utf-8'); self.render(); self.assertEqual(self.calls, ['Mời anh', 'Mời chị'])
    def test_clip_identity_and_check(self):
        self.assertEqual(r.clip_identity('Anh ơi', 'anh', self.profile), ('f6cf03eabafff4e76440fad5dae195d735b6b5b848d94ab0d919ceb9cc2906dd', 8561065723349169383))
        self.save(['{goi} nhé']); self.render(); r.check(self.dialogue, self.root, self.profile)
        data = json.loads(self.dialogue.read_text()); audio = data['lines']['greet'][0]['audio']; self.assertNotEqual(Path(audio['anh']).stem, Path(audio['chị']).stem)
        audio['anh'], audio['chị'] = audio['chị'], audio['anh']; self.dialogue.write_text(json.dumps(data), encoding='utf-8')
        with self.assertRaises(ValueError): r.check(self.dialogue, self.root, self.profile)
        self.render(); data = json.loads(self.dialogue.read_text()); data['lines']['greet'][0]['text'] = 'anh nhé'; self.dialogue.write_text(json.dumps(data), encoding='utf-8'); self.calls.clear(); self.render(); self.assertEqual(self.calls, ['anh nhé'])
        for p in (r.VoiceProfile('model','other','female',17,('o','t','x','f')), r.VoiceProfile('model','rev','other',17,('o','t','x','f')), r.VoiceProfile('model','rev','female',17,('changed','t','x','f'))):
            with self.assertRaises(ValueError): r.check(self.dialogue, self.root, p)
    def run_cli(self, *flags):
        argv = ['render-dialogue.py', '--dialogue', str(self.dialogue), '--out', str(self.root),
                '--model', 'model', '--revision', 'rev', '--seed', '17', *flags]
        with patch.object(sys, 'argv', argv), patch.object(r.importlib.metadata, 'version', return_value='v'), patch.object(r.subprocess, 'check_output', return_value='ffmpeg v'), patch.object(r, 'make_encoder', return_value=self.encode):
            r.main()

    def test_cli_requires_exactly_one_complete_voice_source(self):
        for flags, message in (([], 'one of the arguments --instruct --ref-audio is required'),
                               (['--ref-audio', 'a'], '--ref-audio and --ref-text-file must be used together'),
                               (['--ref-text-file', 't'], 'one of the arguments --instruct --ref-audio is required'),
                               (['--instruct', 'voice', '--ref-text-file', 't'], '--ref-audio and --ref-text-file must be used together'),
                               (['--instruct', 'voice', '--ref-audio', 'a', '--ref-text-file', 't'], 'not allowed with argument --instruct')):
            with self.subTest(flags=flags), contextlib.redirect_stderr(io.StringIO()) as stderr:
                with self.assertRaises(SystemExit) as error:
                    self.run_cli(*flags)
                self.assertEqual(error.exception.code, 2)
                self.assertIn(message, stderr.getvalue())
        self.save(['Chào {goi}'])
        self.run_cli('--instruct', 'voice')
        self.assertEqual(self.calls, ['Chào anh', 'Chào chị'])

    def test_clone_cache_depends_on_both_references_but_not_their_paths(self):
        self.save(['Chào {goi}'])
        audio = self.root / 'reference.wav'
        transcript = self.root / 'reference.txt'
        audio.write_bytes(b'test audio')
        transcript.write_bytes('Lời mẫu\r\n'.encode('utf-8'))
        self.run_cli('--ref-audio', str(audio), '--ref-text-file', str(transcript))
        self.assertEqual(self.calls, ['Chào anh', 'Chào chị'])
        data = json.loads(self.dialogue.read_text(encoding='utf-8'))
        self.assertEqual(data['lines']['greet'][0]['audio']['anh'],
                         'voice/anh/cc36938eeb0b92bac5dce7177e0b0b9109ae2c6e4c21af1849585fa49264690f.mp3')

        audio = audio.rename(self.root / 'moved.wav')
        transcript = transcript.rename(self.root / 'moved.txt')
        flags = ('--ref-audio', str(audio), '--ref-text-file', str(transcript))
        self.calls.clear()
        self.run_cli(*flags, '--check')
        self.run_cli(*flags)
        self.assertEqual(self.calls, [])

        for path, changed in ((audio, b'new test audio'), (transcript, 'Lời mẫu\n'.encode('utf-8'))):
            with self.subTest(path=path.name):
                path.write_bytes(changed)
                with self.assertRaisesRegex(ValueError, 'audio references do not match'):
                    self.run_cli(*flags, '--check')
                self.assertEqual(self.calls, [])
                self.run_cli(*flags)
                self.assertEqual(self.calls, ['Chào anh', 'Chào chị'])
                self.run_cli(*flags, '--check')
                self.calls.clear()

    def test_encoder_reuses_preprocessed_clone_prompt(self):
        self.save(['Chào {goi}'])
        audio = self.root / 'reference.wav'
        transcript = self.root / 'reference.txt'
        audio.write_bytes(b'test audio')
        transcript.write_text('Lời mẫu', encoding='utf-8')
        argv = ['render-dialogue.py', '--dialogue', str(self.dialogue), '--out', str(self.root),
                '--model', 'model', '--revision', 'a' * 40, '--seed', '17',
                '--ref-audio', str(audio), '--ref-text-file', str(transcript)]
        model = Mock(sampling_rate=24000)
        prompt = object()
        model.create_voice_clone_prompt.return_value = prompt
        model.generate.return_value = [[0.1]]
        torch = Mock()
        pcm = Mock(ndim=1)
        pcm.tobytes.return_value = b'pcm'
        numpy = SimpleNamespace(asarray=Mock(return_value=pcm), isfinite=Mock(),
                                ascontiguousarray=Mock(return_value=pcm))
        modules = {'torch': torch, 'numpy': numpy,
                   'huggingface_hub': SimpleNamespace(snapshot_download=Mock(return_value='snapshot')),
                   'omnivoice': SimpleNamespace(OmniVoice=Mock(**{'from_pretrained.return_value': model}))}
        def fake_ffmpeg(command, *, input, check):
            Path(command[-1]).write_bytes(input)

        with patch.object(sys, 'argv', argv), patch.dict(sys.modules, modules), patch.dict(r.os.environ), patch.object(r.importlib.metadata, 'version', return_value='0.2.1'), patch.object(r.subprocess, 'check_output', return_value='ffmpeg v'), patch.object(r.subprocess, 'run', side_effect=fake_ffmpeg):
            r.main()
        model.create_voice_clone_prompt.assert_called_once_with(str(audio), 'Lời mẫu', preprocess_prompt=True)
        self.assertEqual(model.generate.call_count, 2)
        for call, text in zip(model.generate.call_args_list, ('Chào anh', 'Chào chị')):
            self.assertEqual(call.kwargs, dict(text=text, language='Vietnamese', speed=1.0,
                                               normalize_text=True, voice_clone_prompt=prompt))
        self.assertEqual(torch.manual_seed.call_count, 2)

    def test_clone_preparation_errors_hide_reference_details(self):
        audio = self.root / 'private-reference.wav'
        transcript = 'Private reference transcript'
        clone = r.CloneReference(audio, transcript, 'audio digest', 'text digest')
        profile = r.VoiceProfile('model', 'a' * 40, None, 17, ('0.2.1', 't', 'x', 'f'), clone)
        model = Mock(sampling_rate=24000)
        modules = {'torch': Mock(), 'numpy': Mock(),
                   'huggingface_hub': SimpleNamespace(snapshot_download=Mock(return_value='snapshot')),
                   'omnivoice': SimpleNamespace(OmniVoice=Mock(**{'from_pretrained.return_value': model}))}

        def backend_failure(*args, **kwargs):
            raise ValueError(f'cannot process {audio}: {transcript}')

        def remove_audio(*args, **kwargs):
            audio.unlink()
            return object()

        with patch.dict(sys.modules, modules), patch.dict(r.os.environ):
            for failure in (backend_failure, remove_audio):
                with self.subTest(failure=failure.__name__):
                    audio.write_bytes(b'test audio')
                    model.create_voice_clone_prompt.side_effect = failure
                    try:
                        r.make_encoder(profile)
                    except Exception:
                        diagnostic = traceback.format_exc()
                    else:
                        self.fail('clone preparation succeeded with an unavailable reference')
                    self.assertNotIn(str(audio), diagnostic)
                    self.assertNotIn(transcript, diagnostic)

    def test_samples_leave_dialogue_unchanged(self):
        self.dialogue.write_text(json.dumps({'lines': {f'key{i}': [{'text': f'line {i} {{goi}}'}] for i in range(12)}}), encoding='utf-8'); original = self.dialogue.read_bytes(); out = self.root / 'samples'; r.render(self.dialogue, out, self.profile, self.encode, samples=10)
        self.assertEqual(self.dialogue.read_bytes(), original); self.assertEqual(len(list(out.rglob('*.mp3'))), 20); index = json.loads((out / 'index.json').read_text()); self.assertEqual(len({item['key'] for item in index}), 10); self.assertEqual({a: sum(item['address'] == a for item in index) for a in ('anh', 'chị')}, {'anh': 10, 'chị': 10})
    def test_cleanup_preserves_foreign_hash_named_audio(self):
        self.save(['{goi} old'])
        foreign = self.root / 'voice' / 'anh' / ('a' * 64 + '.mp3')
        foreign.parent.mkdir(parents=True)
        foreign.write_bytes(b'foreign')
        self.render()
        original = json.loads(self.dialogue.read_text())
        old_refs = list(original['lines']['greet'][0]['audio'].values())
        original['lines']['greet'][0]['text'] = '{goi} new'
        self.dialogue.write_text(json.dumps(original), encoding='utf-8')
        self.render()
        self.assertEqual(foreign.read_bytes(), b'foreign')
        for ref in old_refs:
            self.assertFalse((self.root / ref).exists())

    def test_total_limit_does_not_install_new_clips(self):
        self.save(['{goi}'])
        original = self.dialogue.read_bytes()
        with patch.object(r, 'MAX_TOTAL', 5):
            with self.assertRaisesRegex(ValueError, 'total limit'):
                self.render()
        self.assertEqual(self.dialogue.read_bytes(), original)
        self.assertEqual(list((self.root / 'voice').rglob('*.mp3')), [])

    def test_failed_encode_never_replaces_dialogue(self):
        self.save(['{goi}']); original = self.dialogue.read_bytes()
        def fail(*args): raise RuntimeError('failed')
        with self.assertRaises(RuntimeError): r.render(self.dialogue, self.root, self.profile, fail)
        self.assertEqual(self.dialogue.read_bytes(), original)
