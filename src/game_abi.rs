//! Shared C99 and WebAssembly ABI. One owner thread per context. The game
//! copies bytes through a bounded buffer, never through an arbitrary pointer.
use crate::cartridge::{self, Bank, Event, EventLog, Manifest, Runtime, MAX_BLOCK};
use crate::{compact, decode, Error, Result, MAX_INPUT};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Control {
    Pack {
        manifest: Manifest,
    },
    Queue {
        event: Event,
    },
    QueueBatch {
        events: Vec<Event>,
    },
    QueueAuto {
        frame: u64,
        asset: String,
        gain: u32,
        pan: i32,
    },
    Schedule {
        log: EventLog,
    },
    Stats {},
    Reset {},
}
struct Device {
    input: Vec<u8>,
    reply: Vec<u8>,
    pcm: Vec<i16>,
    player: Option<Runtime>,
}
impl Device {
    fn control(&mut self, len: usize, load: bool) -> Result<Value> {
        let bytes = self
            .input
            .get(..len)
            .ok_or_else(|| Error::new("budget", "input", "maximum 65536 bytes"))?;
        if load {
            let bank = Bank::load(bytes)?;
            let mut info = bank.report();
            info["manifest"] = json!(bank.manifest());
            self.player = Some(Runtime::new(bank));
            return Ok(info);
        }
        let request: Control = decode(bytes)?;
        if let Control::Pack { manifest } = request {
            return cartridge::pack(manifest);
        }
        let rt = self
            .player
            .as_mut()
            .ok_or_else(|| Error::new("state", "bank", "load a bank first"))?;
        match request {
            Control::Schedule { log } => rt.schedule(&log)?,
            Control::Queue { event } => rt.queue(&event)?,
            Control::QueueBatch { events } => rt.queue_batch(&events)?,
            Control::QueueAuto {
                frame,
                asset,
                gain,
                pan,
            } => return Ok(json!(rt.queue_auto(frame, asset, gain, pan)?)),
            Control::Reset {} => rt.reset(),
            Control::Stats {} => {}
            Control::Pack { .. } => unreachable!(),
        }
        Ok(rt.stats())
    }
}
thread_local! {
    static DEVICE:RefCell<Device>=RefCell::new(Device{input:vec![0;MAX_INPUT],reply:Vec::new(),pcm:vec![0;MAX_BLOCK*2],player:None});
}
fn submit(len: usize, load: bool) -> usize {
    DEVICE.with(|cell| {
        let mut d = cell.borrow_mut();
        let reply = match d.control(len, load) {
            Ok(result) => json!({"ok":true,"result":result}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        d.reply = compact(&reply);
        d.reply.len()
    })
}
#[no_mangle]
pub extern "C" fn dml_version() -> u32 {
    1
}
#[no_mangle]
pub extern "C" fn dml_input() -> *mut u8 {
    DEVICE.with(|cell| cell.borrow_mut().input.as_mut_ptr())
}
#[no_mangle]
pub extern "C" fn dml_load(len: usize) -> usize {
    submit(len, true)
}
#[no_mangle]
pub extern "C" fn dml_send(len: usize) -> usize {
    submit(len, false)
}
#[no_mangle]
pub extern "C" fn dml_response() -> *const u8 {
    DEVICE.with(|cell| cell.borrow().reply.as_ptr())
}
#[no_mangle]
pub extern "C" fn dml_pull(frames: usize) -> *const i16 {
    if !(1..=MAX_BLOCK).contains(&frames) {
        return std::ptr::null();
    }
    DEVICE.with(|cell| {
        let mut device = cell.borrow_mut();
        let Device { pcm, player, .. } = &mut *device;
        if let Some(rt) = player {
            if rt.pull(&mut pcm[..frames * 2]).is_ok() {
                return pcm.as_ptr();
            }
        }
        std::ptr::null()
    })
}
#[no_mangle]
pub extern "C" fn dml_unload() {
    DEVICE.with(|cell| cell.borrow_mut().player = None);
}
