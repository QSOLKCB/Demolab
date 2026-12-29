//! Single-threaded ABI. Copy the input into the fixed staging area, call run,
//! then copy both outputs before another call (linear memory may grow).
use super::*;
use std::cell::RefCell;

#[derive(Default)]
struct State {
    input: Vec<u8>,
    json: Vec<u8>,
    wav: Vec<u8>,
}
thread_local! {static IO:RefCell<State>=RefCell::new(State::default());}

#[cfg_attr(target_arch = "wasm32", no_mangle)]
#[cfg_attr(not(target_arch = "wasm32"), export_name = "dml_agent_input")]
pub extern "C" fn input() -> *mut u8 {
    IO.with(|cell| {
        let mut io = cell.borrow_mut();
        io.input.resize(MAX_INPUT, 0);
        io.input.as_mut_ptr()
    })
}
#[cfg_attr(target_arch = "wasm32", no_mangle)]
#[cfg_attr(not(target_arch = "wasm32"), export_name = "dml_agent_run")]
pub extern "C" fn run(len: usize) -> usize {
    IO.with(|cell| {
        let mut io = cell.borrow_mut();
        let reply = match io.input.get(..len) {
            Some(bytes) => handle(bytes),
            None => failed(
                None,
                Error::new("budget", "input", "call input first, maximum 65536 bytes"),
            ),
        };
        io.wav = reply.wav;
        io.json = compact(&reply.json);
        io.json.len()
    })
}
#[cfg_attr(target_arch = "wasm32", no_mangle)]
#[cfg_attr(not(target_arch = "wasm32"), export_name = "dml_agent_response")]
pub extern "C" fn response() -> *const u8 {
    IO.with(|io| io.borrow().json.as_ptr())
}
#[cfg_attr(target_arch = "wasm32", no_mangle)]
#[cfg_attr(not(target_arch = "wasm32"), export_name = "dml_agent_audio")]
pub extern "C" fn audio() -> *const u8 {
    IO.with(|io| io.borrow().wav.as_ptr())
}
#[cfg_attr(target_arch = "wasm32", no_mangle)]
#[cfg_attr(not(target_arch = "wasm32"), export_name = "dml_agent_audio_len")]
pub extern "C" fn audio_len() -> usize {
    IO.with(|io| io.borrow().wav.len())
}
