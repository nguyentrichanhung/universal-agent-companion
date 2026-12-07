import base64
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / 'tools/rollback-rose-g4.py'


def portable(raw):
    digest = hashlib.sha256(raw).hexdigest()[:16]
    return f'U2AC1-{digest}-'.encode() + base64.urlsafe_b64encode(raw).rstrip(b'=')


class GrowthRollbackTests(unittest.TestCase):
    def test_converts_disk_save_and_portable_without_changing_originals(self):
        base = {'schema_version': 1, 'prompts': 19, 'affinity': 160,
                'achievements': [{'id': 'thanks', 'at_ms': 100}], 'nickname': 'Bông'}
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = (Path(tmp) / name for name in ['original', 'compatible'])
            for count in (None, 0, 11):
                current = base if count is None else dict(base, keyword_count=count)
                raw = json.dumps(current, ensure_ascii=False).encode()
                for opts, original in [([], raw), (['--portable'], portable(raw))]:
                    with self.subTest(count=count, opts=opts):
                        src.write_bytes(original)
                        command = [sys.executable, str(TOOL), *opts, str(src), str(dst)]
                        result = subprocess.run(command, capture_output=True, text=True)
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertEqual(src.read_bytes(), original)
                        converted = dst.read_bytes().strip()
                        if opts:
                            payload = converted.split(b'-', 2)[2]
                            decoded = base64.urlsafe_b64decode(payload + b'=' * (-len(payload) % 4))
                            self.assertEqual(converted, portable(decoded))
                        else:
                            decoded = converted
                        self.assertEqual(json.loads(decoded), base)
                        self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
                        self.assertEqual(dst.read_bytes().strip(), converted)
                        dst.unlink()

    def test_refuses_bad_checksum_without_creating_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = (Path(tmp) / name for name in ['original', 'compatible'])
            src.write_bytes(b'U2AC1-0000000000000000-e30')
            result = subprocess.run([sys.executable, str(TOOL), '--portable', str(src), str(dst)],
                                    capture_output=True, text=True)
            self.assertIn('checksum', result.stderr)
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(dst.exists())


class InstalledPackRollbackTests(unittest.TestCase):
    def test_restore_pre_g4_rose_pack_after_real_install(self):
        required = ('U2AC_G3_CHECKOUT', 'U2AC_G3_PACK_CLI', 'U2AC_PACK_CLI', 'U2AC_ROSE_ART')
        if not all(os.environ.get(name) for name in required):
            self.skipTest('set ' + ', '.join(required) + ' for actual pack rollback')
        g3, old_cli, new_cli, art = (Path(os.environ[name]).resolve(strict=True) for name in required)
        with tempfile.TemporaryDirectory() as tmp:
            profile = Path(tmp)
            data_root = profile / ('Library/Application Support' if sys.platform == 'darwin' else 'data')
            store = data_root / 'io.u2ac.companion/characters'
            pack = store / 'rose-chibi'
            saved = profile / 'rose-before-g4'
            env = dict(os.environ, HOME=tmp, XDG_DATA_HOME=str(profile / 'data'),
                       XDG_CONFIG_HOME=str(profile / 'config'))

            def run(*command, ok=True, env=env):
                result = subprocess.run(command, env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
                return result

            def install(checkout, cli):
                run('sh', checkout / 'tools/install-rose-chibi.sh', art,
                    env=dict(env, PATH=f'{cli.parent}:{env["PATH"]}'))

            install(g3, old_cli)
            run(old_cli, 'validate', pack)
            shutil.copytree(pack, saved)
            install(ROOT, new_cli)
            run(new_cli, 'validate', pack)
            run(old_cli, 'validate', pack, ok=False)
            g4_backup = profile / 'rose-from-g4'
            pack.rename(g4_backup)
            run(old_cli, 'install', saved, store)
            run(old_cli, 'validate', pack)
            self.assertEqual((pack / 'dialogue.vi.json').read_bytes(),
                             (saved / 'dialogue.vi.json').read_bytes())
            run(new_cli, 'validate', g4_backup)
