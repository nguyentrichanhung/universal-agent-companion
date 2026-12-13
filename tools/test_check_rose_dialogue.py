import copy
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location('checker', ROOT / 'tools/check-rose-dialogue.py')
assert spec is not None and spec.loader is not None
checker = importlib.util.module_from_spec(spec)
sys.path.insert(0, str(ROOT / 'tools'))
try:
    spec.loader.exec_module(checker)
finally:
    sys.path.pop(0)

class CheckerTests(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / 'characters/rose-chibi/manifest.json').read_text())
        self.counts = checker.required_counts(self.manifest)

    def corpus(self):
        return {'schema_version': '1.0', 'address': {'default': 'anh', 'choices': ['anh', 'chị']},
                'lines': {key: [{'text': f'Câu số {key} {i}'} for i in range(n)] for key, n in self.counts.items()}}

    def test_required_counts(self):
        self.assertEqual((self.counts['greet.noon'], self.counts['idle.chat'], self.counts['menu.feed'], self.counts['festival.festival-spring'], self.counts['invite.game'], len(self.counts), sum(self.counts.values())), (8, 80, 12, 5, 6, 43, 502))
        self.assertEqual(self.counts['menu.lion-dance'], 4)
        m = copy.deepcopy(self.manifest)
        for name in ('zones', 'menu', 'calendar'):
            m['interactions'][name].append(copy.deepcopy(m['interactions'][name][0]))
        self.assertEqual(checker.required_counts(m), self.counts)

    def test_content_errors(self):
        d = self.corpus()
        self.assertEqual(checker.check_content(self.manifest, d, ['đuôi']), [])
        d['lines']['idle.chat'].pop()
        d['lines']['greet.noon'][0]['text'] = '  CÀ   PHÊ  '
        d['lines']['greet.morning'][0]['text'] = 'Ca\u0300 phê'
        d['lines']['greet.morning'][1]['text'] = 'Cái ĐUÔI xinh'
        d['lines']['greet.morning'][2]['text'] = 'Tôi đang làm việc'
        errors = '\n'.join(checker.check_content(self.manifest, d, ['đuôi']))
        for term in ('idle.chat', 'greet.noon', 'greet.morning', 'đuôi', 'Tôi'):
            self.assertIn(term.casefold(), errors.casefold())
        d = self.corpus()
        d['lines']['greet.noon'][0]['text'] = 'Đuổi mây đi nào'
        self.assertEqual(checker.check_content(self.manifest, d, ['đuôi']), [])

    def test_checked_in_blocklist_and_word_boundaries(self):
        blocked = (ROOT / 'tools/rose-dialogue-blocklist.txt').read_text(encoding='utf-8').splitlines()
        for text in ('Đồ địt', 'Bàn chuyện chính trị'):
            d = self.corpus()
            d['lines']['greet.noon'][0]['text'] = text
            self.assertTrue(any('blocked' in e for e in checker.check_content(self.manifest, d, blocked)), text)
        d = self.corpus()
        d['lines']['greet.noon'][0]['text'] = 'Em đang đuổi mây, chúng ta cùng đếm nhé'
        d['lines']['greet.noon'][1]['text'] = 'Người ta đang vui, em đụng vào bầu cửu long'
        self.assertEqual(checker.check_content(self.manifest, d, blocked), [])
        d['lines']['greet.noon'][2]['text'] = 'Ta đang làm việc'
        self.assertTrue(any('pronoun' in e for e in checker.check_content(self.manifest, d, blocked)))

    def test_shipped_audio_corpus_end_to_end(self):
        cli = os.environ['U2AC_PACK_CLI']
        result = subprocess.run([
            sys.executable, str(ROOT / 'tools/check-rose-dialogue.py'), '--pack-cli', cli,
            str(ROOT / 'characters/rose-chibi/manifest.json'),
            str(ROOT / 'characters/rose-chibi/dialogue.vi.json'),
        ], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_symlinked_referenced_audio(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            d = self.corpus()
            d['lines']['greet.noon'][0]['audio'] = {'anh': 'voice/anh/test.mp3', 'chị': 'voice/chi/test.mp3'}
            dialogue = root / 'dialogue.json'
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            (root / 'voice/anh').mkdir(parents=True)
            (root / 'voice/chi').mkdir()
            (root / 'voice/chi/test.mp3').write_bytes(b'ID3fixture')
            linked = root / 'voice/anh/test.mp3'
            linked.symlink_to(root / 'voice/chi/test.mp3')
            cli = os.environ['U2AC_PACK_CLI']
            command = [sys.executable, str(ROOT / 'tools/check-rose-dialogue.py'), '--pack-cli', cli,
                       str(ROOT / 'characters/rose-chibi/manifest.json'), str(dialogue)]
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            linked.unlink()
            linked.write_bytes(b'ID3fixture')
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_synthetic_corpus_end_to_end(self):
        cli = Path(os.environ.get('U2AC_PACK_CLI', ''))
        if not cli.is_absolute() or not cli.is_file() or not os.access(cli, os.X_OK):
            self.fail('U2AC_PACK_CLI must be an absolute executable path')
        with tempfile.TemporaryDirectory() as temp:
            dialogue = Path(temp) / 'dialogue.json'
            d = self.corpus()
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            command = [sys.executable, str(ROOT / 'tools/check-rose-dialogue.py'), '--pack-cli', str(cli), str(ROOT / 'characters/rose-chibi/manifest.json'), str(dialogue)]
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            d['lines']['greet.noon'][0]['pose'] = 'not-a-pose'
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            d['lines']['greet.noon'][0].pop('pose')
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            manifest_path = Path(temp) / 'manifest.json'
            command[-2] = str(manifest_path)
            m = copy.deepcopy(self.manifest)
            m['dialogue'] = {'file': 'nested/dialogue.json', 'lang': 'vi'}
            manifest_path.write_text(json.dumps(m, ensure_ascii=False))
            checker.stage_motion(m, ROOT / 'characters/rose-chibi', manifest_path.parent)
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            for ref in ({'file': '../escape.json', 'lang': ''},
                        {'file': 'nested/dialogue.json', 'lang': ''},
                        {'file': 'manifest.json', 'lang': 'vi'}):
                m['dialogue'] = ref
                manifest_path.write_text(json.dumps(m, ensure_ascii=False))
                self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0, ref)

if __name__ == '__main__':
    unittest.main()
