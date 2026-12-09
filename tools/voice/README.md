# Rose offline voice renderer

Rose uses OmniVoice's main clone voice (voice ID 3). The owner must approve
an audition before bulk generation. Use the existing OmniVoice virtualenv and
cached model, not a deployed API. Set `OMNIVOICE_HOME` to the OmniVoice project
root and `ROSE_REF_AUDIO` to the local reference WAV for voice ID 3. This Bash
example reads the UTF-8 transcript from the database in read-only mode and
passes it through a file descriptor; neither reference is copied into the repo.

```bash
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 CUBLAS_WORKSPACE_CONFIG=:4096:8
PY="${OMNIVOICE_HOME:?Set OMNIVOICE_HOME}/.venv/bin/python"
rose_transcript() {
  "$PY" - "$OMNIVOICE_HOME/data/app.db" <<'PYTHON'
from pathlib import Path
import sqlite3
import sys

uri = Path(sys.argv[1]).resolve().as_uri() + '?mode=ro'
with sqlite3.connect(uri, uri=True) as db:
    text, = db.execute('SELECT ref_text FROM voices WHERE id = 3').fetchone()
sys.stdout.buffer.write(text.encode('utf-8'))
PYTHON
}
"$PY" tools/voice/render-dialogue.py --dialogue characters/rose-chibi/dialogue.vi.json \
  --out /tmp/rose-clone-audition --model k2-fsa/OmniVoice \
  --revision 3fc979d1cd72492cd679c5ac2611e0d7ac047ba1 \
  --ref-audio "${ROSE_REF_AUDIO:?Set ROSE_REF_AUDIO}" \
  --ref-text-file <(rose_transcript) --seed 17 --samples 10
```

`index.json` maps the ten selected lines and both addresses to clips. Before
sharing the audition, render twice into fresh directories and compare the MP3
SHA-256 hashes. After approval, use the approved reference and seed, set
`--out` to the dialogue's parent, and omit `--samples`. Repeat that bulk command
with `--check` to recompute expected filenames and validate sizes and codec
without loading the model. A changed reference audio or transcript fails the
check against old clips. The check does not verify audio fidelity.

Supply exactly one voice source: `--ref-audio PATH` and `--ref-text-file PATH`
together for a clone, or `--instruct TEXT` alone for a designed voice. The clone
recipe (`rose-voice-clone-v1`) preprocesses a reusable OmniVoice prompt and
keys clips on the SHA-256 of the original audio bytes and exact UTF-8 transcript,
not reference paths or raw contents. Designed voices retain `rose-voice-v1`.
Both keys include the full model revision, seed and runtime stamp.

Both recipes use OmniVoice 0.2.1 generation defaults, Vietnamese, speed 1.0,
text normalization, CUDA float16, deterministic algorithms, and the exact
FFmpeg arguments in the script. The host finding recorded torch 2.14.0 and
transformers 5.17.0; the CLI records their installed distribution versions,
OmniVoice's version and the first `ffmpeg -version` line in clip identities.
Record these values and the GPU/driver with each approved run: identical bytes
require the same hardware and software, not merely matching filenames. Use the
full cached model commit; offline mode fails if required weights are absent.
The build refuses unsupported settings rather than falling back to another
recipe. This tool does not install dependencies or download models.

Bulk rendering retains valid content-addressed clips and publishes JSON only
after all clips succeed. `.<output-directory-name>-voice-owned.json` next to
the output directory records clips created by bulk rendering; for Rose it is
`characters/.rose-chibi-voice-owned.json`. Only recorded, obsolete clips are
removed. Keep this record with its output directory. An old
`voice/.rose-voice-owned.json` record is migrated on bulk render. The old
`tools/voice/rose-voice-owned.json` record is migrated only for the canonical
`characters/rose-chibi` output in the same checkout; migration requires removing
that old record. The output parent must be writable for its sibling record; if
the record cannot be written, no clips are published. Clips from
older runs without a record are left in place, as are other tools' clips, even
if their names look like hashes. Sample output never modifies the dialogue file
or the ownership record.
