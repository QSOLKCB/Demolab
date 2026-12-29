//! Thin native adapter. The API never interprets user JSON as a file path.
mod files;
use demolab_core::*;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    env,
    io::{self, BufRead, Read, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = r#"  demolab --version                         Print package version and audio profile
  demolab describe | schema                 Discover operations and limits
  demolab cartridge                         Discover the runtime and Relay Run example
  demolab pack MANIFEST --out FILE.dmlb     Compile a new cartridge
  demolab bank FILE.dmlb | unpack FILE.dmlb Verify all assets or recover the manifest
  demolab replay FILE.dmlb LOG [--block N] [--out FILE.wav]
  demolab mixer                              Discover buses, presets and defaults
  demolab mix FILE --preset neutral|indoor|outdoor|master
  demolab meters FILE                        Measure bus levels and gain reduction
  demolab conductor chase|patrol|living [--trace FILE|-] [--grid half_beat|beat|bar]
    [--bpm N] [--bars N] [--root MIDI] [--style NAME] [--fade-rows N] [--seed U32] [--out NEW_DIR] [--stems]
  demolab conduct FILE                       Resolve 60 Hz inputs into a transition schedule
  demolab mappings                           Discover spectral maps, lanes and limits
  demolab spectral orbit|flux [--mapping linear|quadratic|delta|rank] [--values JSON_ARRAY]
    [--source ID] [--revision ID] [--seed U32] [--root MIDI] [--bpm N] [--out NEW_DIR] [--stems]
  demolab inspect FILE [--select mix|speech|sfx|music] [--at FRAME] [--workbench JSON]
  demolab tracker suite|title|stage|boss|switchyard [--bpm N] [--seed U32] [--out NEW_DIR] [--stems]
  demolab curve FILE JSON [--cue ID]         Apply one gesture, e.g. '{"points":[{"row":0,"value":42}]}'
  demolab derive FILE [--cue ID]             Open mapped notes in tracker pattern series
  demolab undo FILE [--cue ID]               Undo one curve gesture or series note edit
  demolab remap FILE [--cue ID]              Recover the frozen mapping sent to the tracker
  demolab original FILE [--cue ID]           Recover the first mapping as a frozen take
  demolab cell FILE PATTERN ROW INSTRUMENT interpolate --field midi|velocity --to-row ROW [--cue ID]
  demolab cell FILE PATTERN ROW INSTRUMENT MIDI|off [--cue ID] [--length ROWS] [--velocity PCT]
  demolab patches                           Discover foundry presets and sources
  demolab noise footstep|engine|blaster|impact|rain|wind|thunder|machinery|turbine|hail|press|shatter|reactor
    [--surface concrete|metal|wood|gravel|snow|water] [--throttle 0..100] [--duration-ms MS]
    [--seed U32] [--variation U32] [--count 1..32] [--out NEW_DIR] [--stems]
  demolab variants FILE --count N           Print render jobs for demolab api
  demolab new indoor|outdoor|master|chase|patrol|living|orbit|flux|suite|title|stage|boss|switchyard|foundry|dockyard|steps|engine|rollcall|cries|relay|pursuit|orbital|launch
  demolab voices                            List characters, accents and phones
  demolab voice "Relay online!" [--pronounce relay=rilEy,online=onlAyn]
  demolab cry charge|hurt|fall|victory
    Both accept --character pilot|scout|warden|droid --accent neutral|broad|rhotic
    --pitch HZ --speed PCT --radio PCT [--refinery JSON] --seed U32 [--out NEW_DIR] [--stems]
  demolab freeze FILE                       Print recipe with resolved phones, layers, notes and decisions
  demolab speech "Ready. Go!" [--voice industrial|radio] [--pitch HZ] [--speed PCT]
  demolab sfx pickup [--duration-ms MS] [--tone PCT]
  demolab music [--style demoscene] [--bpm N] [--bars N] [--root MIDI] [--parts MASK]
  demolab set FILE /cues/0/gain 60          Replace a value and print a recipe
  demolab check FILE | plan FILE
  demolab render FILE --out NEW_DIR [--stems] [--select mix|speech|sfx|music]
  demolab diff FILE OTHER [--select BUS]
  demolab verify DIR|DIR/receipt.json
  demolab preflight JOBS.jsonl               Validate jobs and report planned costs
  demolab batch JOBS.jsonl [--out NEW_DIR]  Compile assets and report every row
  demolab verify-batch DIR                   Rebuild and compare a batch
  demolab api [--out BANK_DIR] [--stems]     Read one request per line from stdin

FILE can be - for stdin. Speech, sfx and music accept --seed U32 and print a
recipe unless --out NEW_DIR is provided. Recipe edits, new, freeze and schema print raw JSON.
Variants and noise --count print JSON Lines. Other data commands emit JSON envelopes. --json is accepted for scripts.
Exit 0 success, 1 file or verification failure, 2 invalid input, 3 batch errors."#;

type Flags = BTreeMap<String, String>;
fn invalid(key: &str, message: &str) -> Error {
    Error::new("usage", key, message)
}
fn take_num(f: &mut Flags, key: &str, default: u32) -> Result<u32> {
    match f.remove(key) {
        None => Ok(default),
        Some(s) => s
            .parse()
            .map_err(|_| invalid(key, "expected unsigned integer")),
    }
}
fn no_extras(f: &Flags) -> Result<()> {
    if let Some(k) = f.keys().next() {
        return Err(invalid(k, "unexpected option for this command"));
    }
    Ok(())
}
fn read_recipe(file: &str) -> Result<Recipe> {
    read_json(file)
}
fn read_json<T: serde::de::DeserializeOwned>(file: &str) -> Result<T> {
    if file == "-" {
        let mut bytes = Vec::new();
        io::stdin()
            .lock()
            .take(MAX_INPUT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::new("io", "stdin", e.to_string()))?;
        decode(&bytes)
    } else {
        decode(&files::read(Path::new(file), MAX_INPUT)?)
    }
}
// A pager may finish reading help or version output early. Keep data errors strict.
fn print_info(text: &str) -> Result<u8> {
    match writeln!(io::stdout().lock(), "{text}") {
        Ok(()) => Ok(0),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(0),
        Err(e) => Err(Error::new("io", "stdout", e.to_string())),
    }
}
fn print_json(v: &Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(&compact(v))?;
    out.write_all(b"\n")?;
    out.flush()
}
fn quick(op: &str, words: &[String], f: &mut Flags) -> Result<Recipe> {
    if op == "conductor" {
        if !matches!(words[0].as_str(), "chase" | "patrol" | "living") {
            return Err(invalid("preset", "choose chase, patrol or living"));
        }
        let mut recipe = example(&words[0])?;
        let Sound::Conductor(s) = &mut recipe.cues[0].sound else {
            unreachable!()
        };
        if let Some(v) = f.remove("--trace") {
            s.trace = read_json(&v)?;
        }
        if let Some(v) = f.remove("--style") {
            s.style = decode(&compact(&v))?;
        }
        if let Some(v) = f.remove("--grid") {
            s.grid = decode(&compact(&v))?;
        }
        s.bpm = take_num(f, "--bpm", s.bpm)?;
        s.bars = take_num(f, "--bars", s.bars)?;
        s.root = take_num(f, "--root", s.root)?;
        s.fade_rows = take_num(f, "--fade-rows", s.fade_rows)?;
        recipe.seed = take_num(f, "--seed", recipe.seed)?;
        return Ok(recipe);
    }
    if op == "spectral" {
        if !matches!(words[0].as_str(), "orbit" | "flux") {
            return Err(invalid("preset", "choose orbit or flux"));
        }
        let mut recipe = example(&words[0])?;
        let Sound::Spectral(s) = &mut recipe.cues[0].sound else {
            unreachable!()
        };
        if let Some(m) = f.remove("--mapping") {
            s.mapping = decode(&compact(&m))?;
        }
        if let Some(v) = f.remove("--values") {
            s.source.values = decode(v.as_bytes())?;
            s.source.id = "custom".into();
            s.source.revision = "1".into();
        }
        if let Some(id) = f.remove("--source") {
            s.source.id = id;
        }
        if let Some(rev) = f.remove("--revision") {
            s.source.revision = rev;
        }
        s.bpm = take_num(f, "--bpm", s.bpm)?;
        s.root = take_num(f, "--root", s.root)?;
        recipe.seed = take_num(f, "--seed", recipe.seed)?;
        return Ok(recipe);
    }
    if op == "tracker" {
        let mut recipe = example(&words[0])?;
        let Sound::Tracker(t) = &mut recipe.cues[0].sound else {
            return Err(invalid(
                "preset",
                "choose suite, title, stage, boss or switchyard",
            ));
        };
        t.bpm = take_num(f, "--bpm", t.bpm)?;
        recipe.seed = take_num(f, "--seed", recipe.seed)?;
        return Ok(recipe);
    }
    let seed = take_num(f, "--seed", 0)?;
    let sound = match op {
        "noise" => {
            let mut number = |key: &str| {
                if f.contains_key(key) {
                    take_num(f, key, 0).map(Some)
                } else {
                    Ok(None)
                }
            };
            Sound::Noise(Noise {
                patch: decode(&compact(&words[0]))?,
                duration_ms: number("--duration-ms")?,
                throttle: number("--throttle")?,
                drive: None,
                surface: f
                    .remove("--surface")
                    .map(|s| decode(&compact(&s)))
                    .transpose()?,
                variation: take_num(f, "--variation", 0)?,
                layers: Vec::new(),
            })
        }
        "voice" | "cry" => {
            let mut pronunciations = BTreeMap::new();
            if let Some(list) = f.remove("--pronounce") {
                for pair in list.split(',') {
                    let (key, value) = pair.split_once('=').ok_or_else(|| {
                        invalid("--pronounce", "expected word=phones,word=phones")
                    })?;
                    if pronunciations.insert(key.into(), value.into()).is_some() {
                        return Err(invalid("--pronounce", "duplicate word"));
                    }
                }
            }
            let character = f.remove("--character").unwrap_or_else(|| "pilot".into());
            let accent = f.remove("--accent").unwrap_or_else(|| "neutral".into());
            let (text, delivery) = if op == "cry" {
                if words[0] == "speech" {
                    return Err(invalid("cry", "choose charge, hurt, fall or victory"));
                }
                (String::new(), decode(&compact(&words[0]))?)
            } else {
                (words[0].clone(), Delivery::Speech)
            };
            Sound::Voice(Voice {
                refinery: f
                    .remove("--refinery")
                    .map(|s| decode(s.as_bytes()))
                    .transpose()?,
                text,
                delivery,
                pronunciations,
                phones: Vec::new(),
                character: decode(&compact(&character))?,
                accent: decode(&compact(&accent))?,
                pitch: if f.contains_key("--pitch") {
                    Some(take_num(f, "--pitch", 0)?)
                } else {
                    None
                },
                speed: take_num(f, "--speed", 100)?,
                radio: take_num(f, "--radio", 0)?,
            })
        }
        "speech" => {
            let pitch = match f.remove("--voice").as_deref() {
                None | Some("radio") => 118,
                Some("industrial") => 83,
                _ => return Err(invalid("--voice", "expected radio or industrial")),
            };
            Sound::Speech {
                text: words[0].clone(),
                pitch: take_num(f, "--pitch", pitch)?,
                speed: take_num(f, "--speed", 100)?,
            }
        }
        "sfx" => Sound::Sfx {
            patch: decode(&compact(&words[0]))?,
            duration_ms: take_num(f, "--duration-ms", 600)?,
            tone: take_num(f, "--tone", 100)?,
        },
        _ => Sound::Music {
            style: decode(&compact(
                &f.remove("--style").unwrap_or_else(|| "demoscene".into()),
            ))?,
            bpm: take_num(f, "--bpm", 144)?,
            bars: take_num(f, "--bars", 4)?,
            root: take_num(f, "--root", 36)?,
            parts: take_num(f, "--parts", 15)?,
            lead: None,
        },
    };
    Ok(Recipe {
        format: FORMAT.into(),
        name: op.into(),
        frames: None,
        mixer: None,
        seed,
        cues: vec![Cue {
            id: op.into(),
            bus: None,
            spatial: None,
            at: 0,
            gain: 80,
            pan: 0,
            seed: 0,
            sound,
        }],
    })
}
fn success(value: Value) -> Value {
    json!({"api":API,"ok":true,"id":null,"result":value})
}

fn request(q: &Request, root: Option<&str>, stems: bool, batch: bool) -> Result<Value> {
    let mut reply = execute(q)?;
    if q.op == "render" {
        if let Some(root) = root {
            let mut path = Path::new(root).to_path_buf();
            if batch {
                let id =
                    q.id.as_ref()
                        .ok_or_else(|| invalid("id", "--out needs an id for each render"))?;
                std::fs::create_dir_all(&path)
                    .map_err(|e| Error::new("io", root, e.to_string()))?;
                path.push(id);
            }
            files::export(&path, q, stems, &mut reply)?;
        }
    }
    Ok(reply.json)
}

// Retain at most one bounded record. Drain an oversized line up to LF so
// a single malformed request cannot eat the next request or exhaust memory.
fn record(reader: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<bool> {
    line.clear();
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(!line.is_empty());
        }
        let end = buf.iter().position(|&b| b == b'\n');
        let n = end.unwrap_or(buf.len());
        line.extend_from_slice(&buf[..n.min(MAX_INPUT + 2 - line.len())]);
        reader.consume(n + usize::from(end.is_some()));
        if end.is_some() {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(true);
        }
    }
}
fn batch(root: Option<&str>, stems: bool) -> Result<u8> {
    let mut input = io::stdin().lock();
    let mut line = Vec::new();
    let mut failed_any = false;
    while record(&mut input, &mut line).map_err(|e| Error::new("io", "stdin", e.to_string()))? {
        let output = match decode::<Request>(&line).and_then(|q| request(&q, root, stems, true)) {
            Ok(v) => v,
            Err(e) => {
                failed_any = true;
                failed(error_id(&line).as_deref(), e).json
            }
        };
        print_json(&output).map_err(|e| Error::new("io", "stdout", e.to_string()))?;
    }
    Ok(if failed_any { 3 } else { 0 })
}
fn dispatch() -> Result<u8> {
    let mut args = env::args_os()
        .skip(1)
        .map(|s| {
            s.into_string()
                .map_err(|_| invalid("argument", "expected UTF-8"))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter();
    let cmd = args.next().unwrap_or_else(|| "--help".into());
    let op = cmd.as_str();
    let version = env!("CARGO_PKG_VERSION");
    if matches!(op, "--help" | "-h" | "help") {
        let help = format!("Demolab v{version}    48 kHz stereo PCM16\n{HELP}");
        return print_info(&help);
    }
    if op == "--version" {
        return print_info(&format!("demolab {version} {PROFILE}"));
    }
    let mut words = Vec::new();
    let mut f = Flags::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            words.extend(args);
            break;
        }
        if !arg.starts_with("--") {
            words.push(arg);
            continue;
        }
        if arg == "--json" {
            continue;
        }
        let val = if arg == "--stems" {
            String::new()
        } else {
            args.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| invalid(&arg, "missing value"))?
        };
        if f.insert(arg.clone(), val).is_some() {
            return Err(invalid(&arg, "duplicate flag"));
        }
    }
    let count = match op {
        "batch" | "preflight" | "verify-batch" | "pack" | "bank" | "unpack" | "check" | "plan"
        | "render" | "verify" | "new" | "speech" | "sfx" | "voice" | "cry" | "freeze" | "noise"
        | "variants" | "tracker" | "spectral" | "inspect" | "conduct" | "conductor" | "mix"
        | "meters" => 1,
        "cartridge" | "api" | "schema" | "describe" | "music" | "voices" | "patches"
        | "mappings" | "mixer" => 0,
        "derive" | "undo" | "original" | "remap" => 1,
        "curve" | "diff" | "replay" => 2,
        "set" => 3,
        "cell" => 5,
        _ => return Err(invalid("command", "unknown command. Try demolab --help")),
    };
    if words.len() != count {
        return Err(invalid(
            "arguments",
            &format!("{op} expects {count} positional arguments"),
        ));
    }
    let mut q = Request::new(op);
    let out = f.remove("--out");
    let stems = f.remove("--stems").is_some();
    if matches!(op, "batch" | "preflight" | "verify-batch") {
        no_extras(&f)?;
        if stems || (op != "batch" && out.is_some()) {
            return Err(invalid(
                "options",
                "only batch accepts --out and stems are unsupported",
            ));
        }
        let result = files::batch(op, &words[0], out.as_deref())?;
        let code = if result["failed"] == 0 { 0 } else { 3 };
        print_json(&success(result)).map_err(|e| Error::new("io", "stdout", e.to_string()))?;
        return Ok(code);
    }
    if matches!(op, "pack" | "bank" | "unpack" | "replay") {
        if stems {
            return Err(invalid("--stems", "not supported for cartridges"));
        }
        let block = if op == "replay" {
            take_num(&mut f, "--block", 512)?
        } else {
            512
        };
        no_extras(&f)?;
        let result = match op {
            "pack" => {
                let path = out.ok_or_else(|| invalid("--out", "provide a new bank path"))?;
                let bank = cartridge::Bank::compile(read_json(&words[0])?)?;
                files::new_file(Path::new(&path), bank.bytes())?;
                success(bank.report())
            }
            "replay" => {
                let bank = cartridge::Bank::load(&files::read(Path::new(&words[0]), MAX_INPUT)?)?;
                let (info, wav) = cartridge::replay(bank, &read_json(&words[1])?, block as usize)?;
                if let Some(path) = out {
                    files::new_file(Path::new(&path), &wav)?;
                }
                success(info)
            }
            _ => {
                if out.is_some() {
                    return Err(invalid("--out", "only pack and replay write files"));
                }
                let bank = cartridge::Bank::load(&files::read(Path::new(&words[0]), MAX_INPUT)?)?;
                if op == "unpack" {
                    json!(bank.manifest())
                } else {
                    success(bank.report())
                }
            }
        };
        print_json(&result).map_err(|e| Error::new("io", "stdout", e.to_string()))?;
        return Ok(0);
    }
    if out.is_some()
        && !matches!(
            op,
            "api"
                | "render"
                | "tracker"
                | "spectral"
                | "conductor"
                | "noise"
                | "variants"
                | "music"
                | "speech"
                | "sfx"
                | "voice"
                | "cry"
        )
    {
        return Err(invalid("--out", "only for audio exports"));
    }
    if stems && out.is_none() {
        return Err(invalid("--stems", "requires --out"));
    }
    if op == "api" {
        no_extras(&f)?;
        return batch(out.as_deref(), stems);
    }
    if op == "variants" || (op == "noise" && f.contains_key("--count")) {
        let count = take_num(&mut f, "--count", 0)?;
        let recipe = if op == "variants" {
            read_recipe(&words[0])?
        } else {
            quick(op, &words, &mut f)?
        };
        no_extras(&f)?;
        let jobs = variants(&recipe, count)?;
        let mut failed_any = false;
        for job in jobs {
            let value = if out.is_some() {
                let render: Request = decode(&compact(&job))?;
                request(&render, out.as_deref(), stems, true).unwrap_or_else(|e| {
                    failed_any = true;
                    failed(render.id.as_deref(), e).json
                })
            } else {
                job
            };
            print_json(&value).map_err(|e| Error::new("io", "stdout", e.to_string()))?;
        }
        return Ok(if failed_any { 3 } else { 0 });
    }
    if op == "inspect" {
        q.workbench = f
            .remove("--workbench")
            .map(|s| decode(s.as_bytes()))
            .transpose()?;
    }
    if op == "inspect" && f.contains_key("--at") {
        q.at = Some(take_num(&mut f, "--at", 0)?);
    }
    if matches!(op, "diff" | "render" | "inspect") {
        q.select = f.remove("--select")
    }
    let raw = match op {
        "schema" => Some(schema()),
        "mix" => {
            let preset = f
                .remove("--preset")
                .ok_or_else(|| invalid("--preset", "choose neutral, indoor, outdoor or master"))?;
            Some(json!(mix(&read_recipe(&words[0])?, &preset)?))
        }
        "curve" | "derive" | "original" | "remap" | "undo" => {
            let edit = if op == "curve" {
                Some(decode(words[1].as_bytes())?)
            } else {
                None
            };
            Some(json!(revise(
                &read_recipe(&words[0])?,
                op,
                f.remove("--cue").as_deref(),
                edit.as_ref()
            )?))
        }
        "cell" => {
            let recipe = read_recipe(&words[0])?;
            let cue = if let Some(id) = f.remove("--cue") {
                id
            } else {
                let mut scores = recipe
                    .cues
                    .iter()
                    .filter(|c| matches!(c.sound, Sound::Tracker(_)));
                let first = scores
                    .next()
                    .ok_or_else(|| invalid("cue", "no tracker cue"))?;
                if scores.next().is_some() {
                    return Err(invalid("--cue", "select a tracker cue by ID"));
                }
                first.id.clone()
            };
            let note = if words[4] == "off" {
                CellValue::Clear(Clear::Off)
            } else if words[4] == "interpolate" {
                let field = f
                    .remove("--field")
                    .ok_or_else(|| invalid("--field", "expected midi or velocity"))?;
                CellValue::Interpolate(Interpolation {
                    interpolate: decode(&compact(&field))?,
                    end_row: take_num(&mut f, "--to-row", u32::MAX)?,
                })
            } else {
                CellValue::Note(NoteValue {
                    midi: words[4]
                        .parse()
                        .map_err(|_| invalid("midi", "expected MIDI pitch, off or interpolate"))?,
                    length: take_num(&mut f, "--length", 1)?,
                    velocity: take_num(&mut f, "--velocity", 100)?,
                })
            };
            let cell = CellEdit {
                cue,
                pattern: words[1].clone(),
                row: words[2]
                    .parse()
                    .map_err(|_| invalid("row", "expected a row number"))?,
                instrument: words[3].clone(),
                note,
            };
            Some(json!(edit_cell(&recipe, &cell)?))
        }
        "freeze" => Some(json!(freeze(&read_recipe(&words[0])?)?)),
        "new" => Some(json!(example(&words[0])?)),
        "set" => {
            let value: Value = decode(words[2].as_bytes())?;
            let changes = BTreeMap::from([(words[1].clone(), value)]);
            Some(json!(edit(&read_recipe(&words[0])?, &changes)?))
        }
        "verify" => Some(success(files::verify(Path::new(&words[0]))?)),
        "conductor" | "spectral" | "tracker" | "noise" | "speech" | "sfx" | "music" | "voice"
        | "cry" => {
            let r = quick(op, &words, &mut f)?;
            plan(&r)?;
            if out.is_none() {
                Some(json!(r))
            } else {
                q.recipe = Some(r);
                q.op = "render".into();
                None
            }
        }
        "cartridge" | "describe" | "voices" | "patches" | "mappings" | "mixer" => None,
        _ => {
            if op == "render" && out.is_none() {
                return Err(invalid("--out", "provide a new output directory"));
            }
            q.recipe = Some(read_recipe(&words[0])?);
            if op == "diff" {
                q.other = Some(read_recipe(&words[1])?)
            }
            None
        }
    };
    no_extras(&f)?;
    let v = if let Some(v) = raw {
        v
    } else {
        request(&q, out.as_deref(), stems, false)?
    };
    print_json(&v).map_err(|e| Error::new("io", "stdout", e.to_string()))?;
    Ok(0)
}
fn main() -> ExitCode {
    match dispatch() {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            let code = if matches!(err.code, "io" | "mismatch" | "receipt") {
                1
            } else {
                2
            };
            let _ = print_json(&failed(None, err).json);
            ExitCode::from(code)
        }
    }
}
