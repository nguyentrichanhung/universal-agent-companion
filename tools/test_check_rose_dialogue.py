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
checker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checker)

class CheckerTests(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / 'schemas/examples/rose-chibi.manifest.v1.json').read_text())
        self.counts = checker.required_counts(self.manifest)

    def corpus(self):
        return {'schema_version': '1.0', 'address': {'default': 'anh', 'choices': ['anh', 'chị']},
                'lines': {key: [{'text': f'Câu số {key} {i}'} for i in range(n)] for key, n in self.counts.items()}}

    def test_required_counts(self):
        self.assertEqual((self.counts['greet.noon'], self.counts['idle.chat'], self.counts['menu.feed'], self.counts['festival.festival-spring'], len(self.counts), sum(self.counts.values())), (8, 80, 12, 5, 41, 492))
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

    def test_synthetic_corpus_end_to_end(self):
        cli = Path(os.environ.get('U2AC_PACK_CLI', ''))
        if not cli.is_absolute() or not cli.is_file() or not os.access(cli, os.X_OK):
            self.fail('U2AC_PACK_CLI must be an absolute executable path')
        with tempfile.TemporaryDirectory() as temp:
            dialogue = Path(temp) / 'dialogue.json'
            d = self.corpus()
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            command = [sys.executable, str(ROOT / 'tools/check-rose-dialogue.py'), '--pack-cli', str(cli), str(ROOT / 'schemas/examples/rose-chibi.manifest.v1.json'), str(dialogue)]
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            d['lines']['greet.noon'][0]['pose'] = 'not-a-pose'
            dialogue.write_text(json.dumps(d, ensure_ascii=False))
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)

if __name__ == '__main__':
    unittest.main()
