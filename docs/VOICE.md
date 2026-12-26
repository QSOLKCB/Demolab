# Voice Factory · DML-002

A voice is a short mechanical game callout or a battle cry. It uses a pulse source, three damped formants, seeded consonants and breath. All rendering is integer arithmetic at 48 kHz. There are no recordings, installed voices, neural models or network lookups. This is stylised speech for games. The small English dictionary falls back to letter rules. Use overrides for names and listen before shipping.

## Audition a line

Open [the studio](https://qsolkcb.github.io/Demolab/) or its offline copy. **Voice roll call** plays four takes of “Relay online!” Select a cue by name and press **Play cue** to hear it alone. Type a new line, then **Compare all four** to build a new scene with 250 ms between takes. The cast uses the selected delivery settings and each character's default pitch. The previous mix is pinned unless A is already occupied. **Cue WAV** exports the selected voice alone, starting at frame zero with its gain, pan and seed intact.

Try `QSOL online!` with `qsol=kUsOl` in Pronunciations. Click a phone, press **Play phone**, then adjust its length, stress or end pitch. The editor takes the audio from a render of the isolated cue so its position within the line and its noise seed are preserved. A dash represents a pause. Underlines mark stress. The first phone edit freezes that cue. **Reset to script** discards manual timing and regenerates automatic phones. Changing delivery loads a fresh script or cry.

**Recipe → Save JSON** keeps the editable take. **Save plan** records the exact sample positions for game events or lip sync. Main **Export WAV** follows the selected mix or solo bus. Use **Pin A** before editing to compare successive takes.

## Build the same take from a shell

```sh
demolab voices
demolab voice "QSOL online!" --pronounce qsol=kUsOl --character scout --radio 60 > call.json
demolab freeze call.json > phones.json
demolab diff call.json phones.json
demolab set phones.json /cues/0/sound/phones/2/stress 2 > emphasis.json
demolab plan emphasis.json
demolab diff phones.json emphasis.json
demolab render emphasis.json --out callout --stems
demolab verify callout
demolab cry fall --character warden --seed 42 --out falling
demolab api --out voice-bank < examples/voice-bank.jsonl
```

The first diff reports identical PCM. Phone 2 (zero-based) is the U after a stop closure and k. In this example the second diff locates the first changed stereo frame at 2,785. The same takes work through [the JSON Lines API](API.md). The batch example creates separate dispatch, impact and scout directories.

```jsonl
{"id":"cast","op":"voices"}
{"id":"expand","op":"freeze","recipe":{"format":"demolab.v1","name":"Signal","cues":[{"id":"line","sound":{"kind":"voice","text":"QSOL online!","character":"scout","radio":60,"pronunciations":{"qsol":"kUsOl"}}}]}}
{"id":"shout","op":"render","recipe":{"format":"demolab.v1","name":"Charge","cues":[{"id":"warden","sound":{"kind":"voice","delivery":"charge","character":"warden"}}]}}
```

## Voice fields

The cue's `sound.kind` is `voice`. The resulting track uses the existing `speech` bus. Legacy `kind: "speech"` retains the original DML-001 renderer. Use **Open in Voice Factory** on a classic speech strip to opt into the new sound.

| Field | Meaning |
| --- | --- |
| `character` | `pilot` (default, 122 Hz), `scout` (189 Hz), `warden` (87 Hz) or `droid` (149 Hz). Changes vocal tract scale, breath and excitation. |
| `accent` | `neutral` (default), `broad` (more open vowels) or `rhotic` (r-colouring). These are stylised formant adjustments. |
| `delivery` | `speech` (default), `charge`, `hurt`, `fall` or `victory`. Cries have built-in phone contours and require empty text and overrides. |
| `text` | For automatic speech, 1–96 English letters, spaces or `. , ! ? ' -` with at least one letter. Write numbers as words. Apostrophes join letters. |
| `pronunciations` | Up to 32 lowercase ASCII words (1–32 letters each), each mapped to 1–48 case-sensitive phone symbols. Overrides precede dictionary lookup. CLI accepts one comma-separated list. |
| `pitch` | Base pitch, 65–260 Hz. Omit or use null to follow character. |
| `speed` | Integer percent, 60–180, default 100. Applies to pauses and frozen segments too. |
| `radio` | Integer percent, 0–100, default 0. Mixes in band-limited, saturated, quantised speech with seeded static. |
| `phones` | Omit or use an empty array to generate automatically. A nonempty list of 1–256 segments takes priority over text and pronunciation. At least one must sound. |

### Phone alphabet

Use `voices` to fetch the exact inventory. Each symbol occupies one segment. Diphthongs and affricates can use successive segments.

| Symbols | Approximate sounds |
| --- | --- |
| `a A e E i o O u U` | trap, palm, dress, face, fleece, thought, go, strut, goose |
| `w y r l m n N` | wet, yes, red, low, me, no, sing |
| `s S z h f v T D` | sip, ship, zip, hit, fit, van, thin, this |
| `b d g p t k` | bat, dog, go, pat, top, kit |
| `_` | Silent pause. Automatic transcription also inserts a short closure before stops. |

An explicit segment looks like `{"symbol":"A","ms":160,"stress":2,"bend":-24}`. Duration is 10–2000 ms at normal speed. Its actual frame count is `floor(ms × 4800 / speed)`. Stress defaults to 0 and accepts 0, 1 or 2. It changes level and pitch. Bend defaults to 0 and accepts −120 to +120 Hz relative to the stressed starting pitch. Final pitch is clamped to 50–480 Hz. The plan reports each `vocal` event's absolute start, frames, formants, start and end pitch. Pauses produce exact zero samples.

`freeze` materialises all voice cues and leaves the other cue kinds untouched. The recipe hash can change while the plan and WAV hashes stay identical. To edit text again, clear `phones` with `[]` and supply text together in one `edit` request. Explicit phone-only input may omit the script. Normalized voice recipes must fit in 65,280 bytes to leave space for a single-recipe request. Split larger banks into multiple JSON Lines jobs. The 65,536-byte request limit still applies to operations with multiple inputs.
