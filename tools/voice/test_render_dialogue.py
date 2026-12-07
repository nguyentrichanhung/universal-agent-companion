import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('renderer', Path(__file__).with_name('render-dialogue.py'))
r = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = r
spec.loader.exec_module(r)

class RendererTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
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
