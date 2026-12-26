//! Mechanical English callouts. Phone symbols are visible in the compiled plan.
//! Adapted from QSOLKCB/Gmakyr src/voice.js (see NOTICE).
use crate::model::{Event, Source};

pub(crate) fn word(w: &str) -> String {
    match w {
        "relay" => "riilEy",
        "online" => "onlAyn",
        "power" => "pauwer",
        "move" => "mUv",
        "go" => "gO",
        "exit" => "eksit",
        "ready" => "redi",
        "door" => "dor",
        "open" => "Open",
        "pilot" => "pAylot",
        "warning" => "worNiN",
        "access" => "akses",
        "granted" => "grantid",
        "secured" => "sikUrd",
        "complete" => "kumpliit",
        "level" => "level",
        "the" => "Duh",
        "you" => "yU",
        "one" => "wun",
        "two" => "tU",
        "three" => "Trii",
        "four" => "for",
        "five" => "fAyv",
        "hello" => "helO",
        "world" => "wurld",
        "base" => "bEs",
        "activated" => "aktivEtid",
        "fire" => "fAyer",
        "reactor" => "riiaktor",
        "failure" => "fElyer",
        "target" => "targit",
        "locked" => "lokt",
        "enemy" => "enemi",
        "detected" => "ditektid",
        "low" => "lO",
        "shields" => "Siildz",
        _ => {
            return w
                .replace("sh", "S")
                .replace("ch", "tS")
                .replace("th", "T")
                .replace("ng", "N")
                .replace("ee", "ii")
                .replace("ea", "ii")
                .replace("oo", "U")
                .replace("ow", "au")
                .replace("ou", "au")
                .replace("ay", "E")
                .replace("ai", "E")
                .replace("qu", "kw")
                .replace('q', "k")
                .replace('c', "k")
                .replace('x', "ks")
                .replace('j', "dS")
        }
    }
    .to_owned()
}

// First three formants, duration in ms, aperiodic fraction out of 16.
pub(crate) fn phone(c: char) -> ([u32; 3], u32, i32) {
    match c {
        'a' => ([760, 1600, 2500], 118, 0),
        'A' => ([815, 1250, 2400], 118, 0),
        'e' => ([565, 1860, 2530], 102, 0),
        'E' => ([460, 2130, 2720], 136, 0),
        'i' => ([300, 2260, 3000], 89, 0),
        'o' => ([555, 880, 2400], 116, 0),
        'O' => ([440, 765, 2300], 144, 0),
        'u' => ([615, 1210, 2460], 96, 0),
        'U' => ([310, 860, 2200], 142, 0),
        'w' => ([320, 690, 2100], 76, 0),
        'y' => ([295, 2300, 2990], 64, 0),
        'r' => ([395, 1190, 1530], 79, 0),
        'l' => ([360, 1230, 2690], 75, 0),
        'm' => ([255, 975, 2180], 79, 1),
        'n' => ([260, 1720, 2420], 80, 1),
        'N' => ([275, 1820, 2200], 86, 1),
        's' => ([400, 3950, 6100], 94, 16),
        'S' => ([360, 2300, 3390], 106, 16),
        'z' => ([340, 3800, 5700], 82, 9),
        'h' => ([650, 1340, 2640], 55, 16),
        'f' => ([330, 1580, 3600], 75, 16),
        'v' => ([310, 1200, 2630], 76, 7),
        'T' => ([350, 1420, 3090], 70, 15),
        'D' => ([320, 1500, 2600], 53, 6),
        'b' => ([330, 1030, 2360], 44, 6),
        'd' => ([350, 1750, 2650], 45, 7),
        'g' => ([365, 1910, 2240], 48, 6),
        'p' => ([420, 1130, 2450], 34, 16),
        't' => ([440, 2200, 4600], 32, 16),
        'k' => ([430, 1920, 2690], 45, 16),
        ' ' => ([0; 3], 72, 0),
        _ => ([0; 3], 164, 0),
    }
}
pub(crate) fn sequence(
    text: &str,
    pitch: u32,
    speed: u32,
    start: u32,
    events: &mut Vec<Event>,
) -> u32 {
    let mut phones = String::new();
    let mut token = String::new();
    for c in text
        .to_ascii_lowercase()
        .chars()
        .chain(std::iter::once('\0'))
    {
        if c.is_ascii_alphabetic() {
            token.push(c);
        } else {
            phones.push_str(&word(&token));
            token.clear();
            if c != '\0' {
                phones.push(c)
            }
        }
    }
    let mut at = start;
    for (j, symbol) in phones.chars().enumerate() {
        if "bdgptk".contains(symbol) {
            at += 1440;
        }
        let frames = phone(symbol).1 * 4800 / speed;
        let pitch = pitch + (j % 5) as u32 * 2;
        events.push(Event {
            at,
            frames,
            source: Source::Phone { symbol, pitch },
        });
        at += frames;
    }
    at - start
}

pub(crate) fn sample(c: char, pitch: u32, t: u32, noise: i32, prev: i32) -> i32 {
    let (f, _, mix) = phone(c);
    if f[0] == 0 {
        return 0;
    }
    let period = crate::RATE / pitch;
    let age = t % period;
    let wave = |hz| crate::dsp::triangle(age, hz);
    let vowel = (5 * wave(f[0]) + 3 * wave(f[1]) + 2 * wave(f[2])) / 10 * (period - age) as i32
        / period as i32;
    let air = if "stS".contains(c) {
        noise - prev
    } else {
        noise + prev
    };
    ((16 - mix) * vowel + mix * (air / 3)) / 16
}
