//! One native/WASM recipe compiler. Audio and metadata share the same plan.
pub mod agent;
pub mod cartridge;
mod conductor;
mod game_abi;
pub use conductor::{
    conductor_info, Conductor, Decision, FrozenRun, GameInput, Grid, Levels, Living, Run, Stage,
    Stinger,
};
mod dsp;
mod oscillator;
pub use oscillator::Oscillator;
mod factory;
mod foundry;
pub use factory::{freeze, voices, Accent, Character, Delivery, Refinery, Segment, Voice};
pub use foundry::{
    patches, variants, Drive, DriveMode, DrivePoint, EngineVoice, Layer, Noise, NoisePatch,
    Particles, Surface, Wave,
};
mod inspect;
mod mixer;
pub use mixer::{
    mix, mixer_info, Acoustics, Bus, Channel, Compressor, Facing, Master, Mixer, Room, Sidechain,
    Spatial,
};
mod edition;
mod model;
mod score;
mod spectral;
pub use edition::{revise, CurveEdit, History, Origin, Point};
pub use inspect::{spectrum, workbench, Workbench};
pub use spectral::{mappings, Frozen, Lane, Mapping, Series, Spectral, Streams};
mod tracker;
pub use tracker::{
    edit_cell, Automation, Cell, CellEdit, CellValue, Clear, Column, Interpolation, Keyframe,
    NoteValue, Parameter, Pattern, Section, Shape, Synth, Tracker, Transition,
};
mod voice;
mod wasm;
pub use dsp::{render, Audio, BUSES};
pub use model::{
    plan, valid_id, Cue, Patch, Plan, Recipe, Sound, Style, FORMAT, MAX_FRAMES, MAX_INPUT,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const RATE: u32 = 48_000;
pub const TICK: u32 = RATE / 60;
pub const PROFILE: &str = "demolab.pcm.v1";
pub const API: &str = "demolab.api.v1";
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Serialize)]
pub struct Error {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}
impl Error {
    pub fn new(code: &'static str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn compact<T: Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).expect("serializable model")
}
pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    if bytes.len() > MAX_INPUT {
        return Err(Error::new("budget", "input", "maximum 65536 bytes"));
    }
    let mut de = serde_json::Deserializer::from_slice(bytes);
    let t = serde_path_to_error::deserialize(&mut de)
        .map_err(|e| Error::new("json", e.path().to_string(), e.inner().to_string()))?;
    de.end()
        .map_err(|e| Error::new("json", "input", e.to_string()))?;
    Ok(t)
}

pub fn example(name: &str) -> Result<Recipe> {
    if matches!(name, "indoor" | "outdoor" | "master") {
        let mut r: Recipe = decode(include_bytes!("../examples/airlock.json"))?;
        r.name = format!("Airlock · {name}");
        return mix(&r, name);
    }
    if name == "living" {
        return decode(include_bytes!("../examples/living.json"));
    }
    if matches!(name, "chase" | "patrol") {
        let mut r: Recipe = decode(include_bytes!("../examples/chase.json"))?;
        if name == "patrol" {
            if let Sound::Conductor(s) = &mut r.cues[0].sound {
                s.trace.clear();
            }
            r.name = "Midnight intercept · Patrol".into();
        }
        return Ok(r);
    }
    if matches!(name, "orbit" | "flux") {
        let mut r: Recipe = decode(include_bytes!("../examples/orbit.json"))?;
        if name == "flux" {
            if let Sound::Spectral(s) = &mut r.cues[0].sound {
                s.mapping = Mapping::Delta;
            }
            r.name = "Ion trail · Flux".into();
        }
        return Ok(r);
    }
    if matches!(name, "suite" | "title" | "stage" | "boss") {
        let mut r: Recipe = decode(include_bytes!("../examples/suite.json"))?;
        if name != "suite" {
            let Sound::Tracker(t) = &mut r.cues[0].sound else {
                unreachable!()
            };
            t.order.retain(|entry| entry.pattern.starts_with(name));
            t.order[0].transition = Transition::Cut;
            t.order[0].transition_rows = 0;
            r.name = match name {
                "title" => "Night relay · Title",
                "stage" => "Night relay · Stage",
                "boss" => "Night relay · Boss",
                _ => unreachable!(),
            }
            .into();
        }
        return Ok(r);
    }
    let source =
        match name {
            "switchyard" => include_str!("../examples/switchyard.json"),
            "dockyard" => include_str!("../examples/dockyard.json"),
            "foundry" => include_str!("../examples/foundry.json"),
            "steps" => include_str!("../examples/steps.json"),
            "engine" => include_str!("../examples/engine.json"),
            "rollcall" => include_str!("../examples/rollcall.json"),
            "cries" => include_str!("../examples/cries.json"),
            "relay" => include_str!("../examples/relay.json"),
            "pursuit" => include_str!("../examples/pursuit.json"),
            "orbital" => include_str!("../examples/orbital.json"),
            "launch" => include_str!("../examples/launch.json"),
            _ => return Err(Error::new(
                "preset",
                "preset",
                "choose indoor, outdoor, master, chase, patrol, living, orbit, flux, suite, title, stage, boss, switchyard, foundry, dockyard, steps, engine, rollcall, cries, relay, pursuit, orbital or launch",
            )),
        };
    decode(source.as_bytes())
}
pub fn schema() -> Value {
    serde_json::from_str(include_str!("../recipe.schema.json")).expect("embedded schema")
}
pub fn describe() -> Value {
    let operations = json!({"cartridge":[],"pack":["manifest"],"replay":["manifest","log","block?"],"mixer":[],"mix":["recipe","preset"],"meters":["recipe"],"conduct":["recipe"],"inspect":["recipe","select?","at?","workbench?"],"mappings":[],"curve":["recipe","curve","cue?"],"derive":["recipe","cue?"],"original":["recipe","cue?"],"remap":["recipe","cue?"],"undo":["recipe","cue?"],"cell":["recipe","cell"],"patches":[],"variants":["recipe","count"],"voices":[],"freeze":["recipe"],"describe":[],"schema":[],"example":["preset"],"edit":["recipe","changes"],"check":["recipe"],"plan":["recipe"],
        "batch":["jsonl"],"preflight":["jsonl"],"render":["recipe","select?","monitor?"],"diff":["recipe","other","select?"]});
    let tracker = json!({"automation":{"gain":[0,100],"pan":[-100,100],"cutoff_hz":[20,20000],"shapes":["linear","hold"],"max_expanded_points":4096},"interpolate":["midi","velocity"],"oscillators":["table","additive","fm","pm"],"partials":8,"cutoff_hz":[20,20000],"guard_hz":[20000,24000],"presets":["suite","title","stage","boss","switchyard"],"rows_per_beat":4,"max_instruments":12,"max_patterns":32,"max_rows":64,"max_orders":32,"max_notes":2048,"wave_size":16,"transitions":["cut","gap","crossfade"],
    "cell":{"cue":"score","pattern":"title","row":0,"instrument":"lead","note":{"midi":72,"length":2,"velocity":90}}});
    json!({"api":API,"profile":PROFILE,"format":FORMAT,"rate":RATE,"channels":2,"encoding":"pcm_s16le",
    "frames_per_tick":TICK,"max_frames":MAX_FRAMES,"max_cues":32,"max_input_bytes":MAX_INPUT,
    "cartridge":cartridge::info(),"mixer":mixer_info(),"presets":["indoor","outdoor","master","chase","patrol","living","orbit","flux","suite","title","stage","boss","switchyard","foundry","dockyard","steps","engine","rollcall","cries","relay","pursuit","orbital","launch"],"select":["mix","speech","sfx","music"],
    "patches":patches(),"voices":voices(),"spectral":mappings(),"conductor":conductor_info(),
    "tracker":tracker,
    "operations":operations,
    "batch":{"format":agent::FORMAT,"max_jobs":agent::MAX_JOBS,"max_frames":agent::FRAME_BUDGET,"input":"render jobs with IDs, one JSON object per line"},
    "parts":{"bass":1,"lead":2,"arp":4,"drums":8},
    "actions":["preflight","batch","verify-batch","cartridge","pack","bank","unpack","replay","mixer","mix","meters","conductor","conduct","mappings","curve","derive","original","remap","undo","spectral","inspect","tracker","cell","noise","patches","variants","voice","cry","voices","freeze","speech","sfx","music","new","set","check","plan","render","diff","verify","api"],
    "example_request":{"id":"coin","op":"render","recipe":{"name":"Coin","format":FORMAT,"cues":[
        {"id":"chime","sound":{"kind":"sfx","patch":"pickup"}}]}},
    "workbench":{"profile":"demolab.workbench.v1","midi":[24,99],"harmonics":8,"max_columns":64,"bands":128,"max_wave_columns":512,"example":{"start":0,"end":24000,"midi":93}},
    "schema":schema()})
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default)]
    pub id: Option<String>,
    pub op: String,
    #[serde(default)]
    pub jsonl: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub recipe: Option<Recipe>,
    #[serde(default)]
    pub other: Option<Recipe>,
    #[serde(default)]
    pub changes: Option<std::collections::BTreeMap<String, Value>>,
    #[serde(default)]
    pub select: Option<String>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub cell: Option<CellEdit>,
    #[serde(default)]
    pub cue: Option<String>,
    #[serde(default)]
    pub curve: Option<CurveEdit>,
    #[serde(default)]
    pub at: Option<u32>,
    #[serde(default)]
    pub workbench: Option<Workbench>,
    #[serde(default)]
    pub monitor: Option<bool>,
    #[serde(default)]
    pub manifest: Option<cartridge::Manifest>,
    #[serde(default)]
    pub log: Option<cartridge::EventLog>,
    #[serde(default)]
    pub block: Option<usize>,
}
impl Request {
    pub fn new(op: &str) -> Self {
        Self {
            id: None,
            op: op.to_owned(),
            jsonl: None,
            preset: None,
            recipe: None,
            other: None,
            changes: None,
            select: None,
            count: None,
            cell: None,
            cue: None,
            curve: None,
            at: None,
            workbench: None,
            monitor: None,
            manifest: None,
            log: None,
            block: None,
        }
    }
    pub fn selection(&self) -> &str {
        self.select.as_deref().unwrap_or("mix")
    }
    pub fn validate(&self) -> Result<()> {
        if self.id.as_deref().is_some_and(|v| !valid_id(v)) {
            return Err(Error::new(
                "id",
                "id",
                "use an ASCII identifier with 1–40 letters, digits, - or _",
            ));
        }
        let op = self.op.as_str();
        if !matches!(
            op,
            "example"
                | "batch"
                | "preflight"
                | "cartridge"
                | "pack"
                | "replay"
                | "mix"
                | "meters"
                | "mixer"
                | "conduct"
                | "inspect"
                | "mappings"
                | "curve"
                | "derive"
                | "original"
                | "remap"
                | "undo"
                | "cell"
                | "patches"
                | "variants"
                | "voices"
                | "describe"
                | "schema"
                | "check"
                | "plan"
                | "render"
                | "diff"
                | "edit"
                | "freeze"
        ) {
            return Err(Error::new(
                "operation",
                "op",
                "use describe to list operations",
            ));
        }
        for (field, present, required) in [
            (
                "jsonl",
                self.jsonl.is_some(),
                matches!(op, "batch" | "preflight"),
            ),
            (
                "recipe",
                self.recipe.is_some(),
                matches!(
                    op,
                    "check"
                        | "mix"
                        | "meters"
                        | "plan"
                        | "render"
                        | "diff"
                        | "edit"
                        | "freeze"
                        | "variants"
                        | "curve"
                        | "derive"
                        | "original"
                        | "remap"
                        | "undo"
                        | "cell"
                        | "conduct"
                        | "inspect"
                ),
            ),
            (
                "manifest",
                self.manifest.is_some(),
                matches!(op, "pack" | "replay"),
            ),
            ("log", self.log.is_some(), op == "replay"),
            ("curve", self.curve.is_some(), op == "curve"),
            ("cell", self.cell.is_some(), op == "cell"),
            ("count", self.count.is_some(), op == "variants"),
            ("changes", self.changes.is_some(), op == "edit"),
            ("other", self.other.is_some(), op == "diff"),
            (
                "preset",
                self.preset.is_some(),
                matches!(op, "example" | "mix"),
            ),
        ] {
            if present != required {
                return Err(Error::new(
                    "field",
                    field,
                    if required {
                        "missing required input"
                    } else {
                        "unexpected input for this operation"
                    },
                ));
            }
        }
        if self.cue.is_some() && !matches!(op, "curve" | "derive" | "original" | "remap" | "undo") {
            return Err(Error::new("field", "cue", "only valid for source editing"));
        }
        if self.block.is_some() && op != "replay" {
            return Err(Error::new("field", "block", "only valid for replay"));
        }
        if self.monitor.is_some() && op != "render" {
            return Err(Error::new("field", "monitor", "only valid for render"));
        }
        if self.workbench.is_some() && op != "inspect" {
            return Err(Error::new("field", "workbench", "only valid for inspect"));
        }
        if self.at.is_some() && op != "inspect" {
            return Err(Error::new("field", "at", "only valid for inspect"));
        }
        if self.select.is_some() && !matches!(op, "render" | "diff" | "inspect") {
            return Err(Error::new(
                "field",
                "select",
                "only valid for render, inspect and diff",
            ));
        }
        Ok(())
    }
}

pub struct Reply {
    pub json: Value,
    pub wav: Vec<u8>,
}
pub fn failed(id: Option<&str>, err: Error) -> Reply {
    Reply {
        json: json!({"api":API,"id":id,"ok":false,"error":err}),
        wav: Vec::new(),
    }
}
pub fn report(r: &Recipe, p: &Plan) -> Value {
    let mut result = json!({"profile":PROFILE,"frames":p.frames,"rate":RATE,"channels":2,"events":p.event_count(),
        "recipe_sha256":digest(&compact(r)),"plan_sha256":digest(&compact(p))});
    if let Some(m) = p.mixer {
        result["mixer_sha256"] = json!(digest(&compact(&m)));
    }
    let arrivals: Vec<_> = p
        .tracks
        .iter()
        .filter_map(|t| t.arrival.as_ref().map(|a| json!({"cue":t.id,"arrival":a})))
        .collect();
    if !arrivals.is_empty() {
        result["arrivals"] = json!(arrivals);
    }
    let lineage:Vec<_>=p.tracks.iter().filter_map(|t| t.spectral.as_ref().map(|v|{let mut entry=json!({
        "cue":t.id,"source":v.source.id,"revision":v.source.revision,"mapping":v.mapping,
        "parent_sha256":v.source.parent_sha256,"data_sha256":v.data_sha256,"source_sha256":v.source_sha256,
        "mapping_sha256":v.mapping_sha256,"notes_sha256":v.notes_sha256
    });
    if let Some(edition)=&v.edition{ entry["edition"]=json!(edition); }
    entry})).collect();
    if !lineage.is_empty() {
        result["lineage"] = json!(lineage);
    }
    let runs:Vec<_>=p.tracks.iter().filter_map(|t|t.conductor.as_ref().map(|v|json!({
        "cue":t.id,"trace_sha256":v.trace_sha256,"schedule_sha256":v.schedule_sha256,
        "decisions":v.decisions.len(),"stingers":v.decisions.iter().filter(|d|d.stinger.is_some()).count(),
        "past_last_grid":v.targets.iter().filter(|t|t.is_none()).count()
    }))).collect();
    if !runs.is_empty() {
        result["runs"] = json!(runs)
    }
    result
}
/// Replace admitted fields on a normalized recipe. Never mutate the input.
pub fn edit(r: &Recipe, changes: &std::collections::BTreeMap<String, Value>) -> Result<Recipe> {
    if !(1..=32).contains(&changes.len()) {
        return Err(Error::new(
            "length",
            "changes",
            "expected 1–32 JSON Pointer replacements",
        ));
    }
    let mut v = json!(r);
    for (key, value) in changes {
        if !key.starts_with('/')
            || key.contains('~')
            || key
                .match_indices('/')
                .skip(1)
                .any(|(i, _)| changes.contains_key(&key[..i]))
        {
            return Err(Error::new(
                "pointer",
                key,
                "use distinct, non-overlapping field pointers",
            ));
        }
        if key == "/mixer/master" {
            if let Some(m) = v.get_mut("mixer").and_then(Value::as_object_mut) {
                m.entry("master").or_insert(Value::Null);
            }
        }
        if key == "/mixer" && v.get("mixer").is_none() {
            v["mixer"] = Value::Null;
        }
        if let Some((idx, field)) = key.strip_prefix("/cues/").and_then(|s| s.split_once('/')) {
            if let Some((lane, name)) = field
                .strip_prefix("sound/instruments/")
                .and_then(|s| s.split_once('/'))
            {
                if matches!(name, "oscillator" | "cutoff_hz") {
                    if let Some(ins) = v
                        .pointer_mut(&format!("/cues/{idx}/sound/instruments/{lane}"))
                        .and_then(Value::as_object_mut)
                    {
                        ins.entry(name).or_insert(Value::Null);
                    }
                }
            }
            if let Some(pattern) = field
                .strip_prefix("sound/patterns/")
                .and_then(|s| s.strip_suffix("/automation"))
                .filter(|s| !s.contains('/'))
            {
                if let Some(p) = v
                    .pointer_mut(&format!("/cues/{idx}/sound/patterns/{pattern}"))
                    .and_then(Value::as_object_mut)
                {
                    p.entry("automation").or_insert(json!([]));
                }
            }
            if field == "sound/refinery" {
                if let Some(sound) = v
                    .pointer_mut(&format!("/cues/{idx}/sound"))
                    .and_then(Value::as_object_mut)
                {
                    sound.entry("refinery").or_insert(Value::Null);
                }
            }
            if field == "spatial/acoustics" {
                if let Some(s) = v["cues"]
                    .get_mut(idx.parse::<usize>().unwrap_or(usize::MAX))
                    .and_then(|c| c.get_mut("spatial"))
                    .and_then(Value::as_object_mut)
                {
                    s.entry("acoustics").or_insert(Value::Null);
                }
            }
            if matches!(field, "bus" | "spatial") {
                if let Some(cue) = v["cues"].get_mut(idx.parse::<usize>().unwrap_or(usize::MAX)) {
                    if cue.get(field).is_none() {
                        cue[field] = Value::Null;
                    }
                }
            }
        }
        let slot = v
            .pointer_mut(key)
            .ok_or_else(|| Error::new("pointer", key, "field not found on normalized recipe"))?;
        *slot = value.clone();
    }
    let result: Recipe = decode(&compact(&v))?;
    plan(&result)?;
    Ok(result)
}
pub fn execute(q: &Request) -> Result<Reply> {
    q.validate()?;
    let mut wav = Vec::new();
    let result = match q.op.as_str() {
        "describe" => describe(),
        "batch" | "preflight" => {
            let batch = agent::compile(q.jsonl.as_deref().unwrap(), q.op == "preflight")?;
            wav = batch.audio;
            batch.report
        }
        "cartridge" => cartridge::info(),
        "pack" => cartridge::pack(q.manifest.clone().unwrap())?,
        "replay" => {
            let bank = cartridge::Bank::compile(q.manifest.clone().unwrap())?;
            let (info, bytes) =
                cartridge::replay(bank, q.log.as_ref().unwrap(), q.block.unwrap_or(512))?;
            wav = bytes;
            info
        }
        "mixer" => mixer_info(),
        "mix" => json!(mix(
            q.recipe.as_ref().unwrap(),
            q.preset.as_deref().unwrap()
        )?),
        "mappings" => mappings(),
        "schema" => schema(),
        "curve" | "derive" | "original" | "remap" | "undo" => json!(revise(
            q.recipe.as_ref().unwrap(),
            &q.op,
            q.cue.as_deref(),
            q.curve.as_ref()
        )?),
        "cell" => json!(edit_cell(
            q.recipe.as_ref().unwrap(),
            q.cell.as_ref().unwrap()
        )?),
        "patches" => patches(),
        "variants" => json!({"jobs":variants(q.recipe.as_ref().unwrap(),q.count.unwrap())?}),
        "voices" => voices(),
        "freeze" => json!(freeze(q.recipe.as_ref().unwrap())?),
        "edit" => json!(edit(
            q.recipe.as_ref().unwrap(),
            q.changes.as_ref().unwrap()
        )?),
        "example" => json!(example(q.preset.as_deref().unwrap())?),
        _ => {
            let r = q.recipe.as_ref().unwrap();
            let p = plan(r)?;
            let mut data = report(r, &p);
            match q.op.as_str() {
                "conduct" => {
                    let schedules: Vec<_> = p
                        .tracks
                        .iter()
                        .filter_map(|t| {
                            t.conductor
                                .as_ref()
                                .map(|schedule| json!({"cue":t.id,"schedule":schedule}))
                        })
                        .collect();
                    if schedules.is_empty() {
                        return Err(Error::new("conductor", "cues", "expected a conductor cue"));
                    }
                    data["schedules"] = json!(schedules);
                }
                "check" => data["recipe"] = json!(r),
                "plan" => data["plan"] = json!(p),
                "meters" | "inspect" | "render" => {
                    if q.at.is_some_and(|at| at >= p.frames) {
                        return Err(Error::new(
                            "range",
                            "at",
                            "choose a frame inside the render",
                        ));
                    }
                    let (audio, meters) = dsp::render_with_meters(
                        &p,
                        q.selection(),
                        q.op == "meters",
                        q.monitor.unwrap_or(false),
                    )?;
                    if let Some(info) = meters {
                        data["meters"] = info;
                    }
                    let bytes = audio.wav();
                    data["select"] = json!(q.selection());
                    data["wav_sha256"] = json!(digest(&bytes));
                    if q.op == "inspect" {
                        data["spectrum"] = spectrum(&audio, q.at)?;
                        if let Some(options) = &q.workbench {
                            data["workbench"] = workbench(&audio, q.at, options)?;
                        }
                    } else if q.op == "render" {
                        wav = bytes;
                    }
                    data["clipped"] = json!(audio.clipped);
                    data["peak"] = json!(audio.peak);
                    data["silent"] = json!(audio.peak == 0);
                }
                "diff" => {
                    let other = plan(q.other.as_ref().unwrap()).map_err(|mut e| {
                        e.path = format!("other.{}", e.path);
                        e
                    })?;
                    let a = render(&p, q.selection())?;
                    let b = render(&other, q.selection())?;
                    let first = a
                        .samples
                        .iter()
                        .zip(&b.samples)
                        .position(|(x, y)| x != y)
                        .or_else(|| {
                            (p.frames != other.frames)
                                .then_some(a.samples.len().min(b.samples.len()))
                        });
                    data["first_frame"] = json!(first.map(|i| i / 2));
                    data["first_channel"] = json!(first.map(|i| i % 2));
                    data["identical_pcm"] = json!(first.is_none());
                    data["other_frames"] = json!(other.frames);
                    data["other_plan_sha256"] = json!(digest(&compact(&other)));
                }
                _ => {}
            }
            data
        }
    };
    Ok(Reply {
        json: json!({"api":API,"id":q.id,"ok":true,"result":result}),
        wav,
    })
}
pub fn error_id(bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_INPUT {
        return None;
    }
    let v: Value = serde_json::from_slice(bytes).ok()?;
    v.get("id")?
        .as_str()
        .filter(|v| valid_id(v))
        .map(String::from)
}
pub fn handle(bytes: &[u8]) -> Reply {
    match decode::<Request>(bytes).and_then(|q| execute(&q)) {
        Ok(reply) => reply,
        Err(error) => failed(error_id(bytes).as_deref(), error),
    }
}
