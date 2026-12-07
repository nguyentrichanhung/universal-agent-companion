# Rose offline voice renderer

The owner must approve an audition before bulk generation. Use the existing
`/home/workspace/omnivoice/.venv/bin/python`; do not call deployed APIs or use
voice references. Choose 2–3 instructions for audition, each in its own output
directory. Example (replace the instruction with the candidate):

```sh
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 CUBLAS_WORKSPACE_CONFIG=:4096:8
PY=/home/workspace/omnivoice/.venv/bin/python
$PY tools/voice/render-dialogue.py --dialogue characters/rose-chibi/dialogue.vi.json \
  --out /tmp/rose-audition-a --model k2-fsa/OmniVoice \
  --revision 3fc979d1cd72492cd679c5ac2611e0d7ac047ba1 \
  --instruct 'REPLACE WITH CANDIDATE INSTRUCTION' --seed 17 --samples 10
```

`index.json` maps the ten selected lines and both addresses to clips. After
approval, use the **approved** instruction and seed, and set `--out` to the
dialogue's parent, without `--samples`. Run the same command with `--check`
to validate references, sizes and codec without loading the model. Check proves
filename input identity and media validity, not audio fidelity. Never approve
or generate the corpus based solely on the example instruction above.

The v1 recipe uses OmniVoice 0.2.1 generation defaults, Vietnamese, speed 1.0,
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
after all clips succeed. `voice/.rose-voice-owned.json` records clips created
by bulk rendering; only recorded, obsolete clips are removed. Keep this record
with the voice directory. Clips from older runs without a record are left in
place, as are other tools' clips, even if their names look like hashes. Sample
output never modifies the dialogue file or the ownership record.
