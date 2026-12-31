//! Runs the core without a window, for developers: to time it, and to see its pictures. It only
//! reads games (`docs/development.md`).
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use msemu_core::input::button;
use msemu_core::{Console, Device, Eye, Machine, Settings, Video};

const USAGE: &str = "\
usage: msemu-dev COMMAND GAME [options]

  run      runs the frames, and says how long they took and what the last picture's hash is,
           with us, the CPU time of a frame in microseconds, and ram, a hash of the RAM
  shot     pictures after the frames --at (with commas), to --out-N.ppm
  verify   hashes of each frame's memory, picture, sound and state, 8 bytes each, to --out
  core     a hash of each frame's memory and state, 8 bytes, to --out
  reload   fails unless the game goes on the same after states are loaded in the middle

forge's tools/builds.py uses run, verify, core and reload to compare two builds.

  --frames N      N frames (default 600)
  --at A,B,...    `shot`: after which frames
  --out PREFIX    `shot`: where the pictures go (default: shot)
  --plays         buttons: start and 1 at first, then mostly right, with 1 and 2 now and then
  --pal           PAL
  --console NAME  sms, sms2, smsj, mark3, gg or ggj (default: what the file and header say)

Controllers:
  --port1 DEVICE  what is in port A: pad (default), phaser, paddle or export-paddle
  --port2 DEVICE  the same for port B
  --hold SPEC     buttons held in frames, as FROM-TO:BUTTONS, with commas between them;
                  BUTTONS are 1, 2, start, reset, up, down, left and right with + between
                  them, and /2 after them for player 2: --hold 100-104:start,300-302:1+2/2
  --aim X,Y       where the Light Phasers point, as a dot of the picture (none: away), or
                  where in which frames, as FROM-TO@X,Y with ; between them
  --knob N        where the paddles' knobs are, 0 to 255, or `sweep` for 0 to 255 and back
                  every 512 frames (default 128)
  --eye-frames    say which eye each frame of a 3-D game is for, after the frames
  --mark          `shot` marks the aim with a red cross in its pictures

It ends with status 3 when the core refuses the game.
";

/// What goes through title screens, and then moves about.
fn plays(frame: usize) -> u16 {
    let at = frame % 240;
    if frame < 1200 {
        return match at {
            100..108 => button::START,
            160..168 => button::ONE,
            _ => 0,
        };
    }
    let mut held = 0;
    if at < 170 {
        held |= button::RIGHT;
    }
    if (180..200).contains(&at) {
        held |= button::UP;
    }
    if frame % 37 < 4 {
        held |= button::ONE;
    }
    if frame % 53 < 12 {
        held |= button::TWO;
    }
    held
}

/// A device by its name on the command line.
fn device(name: &str) -> Option<Device> {
    match name {
        "pad" => Some(Device::Pad),
        "phaser" => Some(Device::Phaser),
        "paddle" => Some(Device::Paddle),
        "export-paddle" => Some(Device::ExportPaddle),
        _ => None,
    }
}

/// What `--hold` says: for each part, its frames, its buttons and its player.
fn holds(spec: &str) -> Result<Vec<(usize, usize, u16, usize)>, String> {
    let wrong = || format!("--hold: cannot read {spec}");
    let mut out = Vec::new();
    for part in spec.split(',').filter(|p| !p.is_empty()) {
        let (frames, buttons) = part.split_once(':').ok_or_else(wrong)?;
        let (from, to) = frames.split_once('-').unwrap_or((frames, frames));
        let (buttons, player) = match buttons.split_once('/') {
            Some((buttons, "2")) => (buttons, 1),
            Some(_) => return Err(wrong()),
            None => (buttons, 0),
        };
        let mut held = 0;
        for name in buttons.split('+') {
            held |= match name {
                "1" => button::ONE,
                "2" => button::TWO,
                "start" => button::START,
                "reset" => button::RESET,
                "up" => button::UP,
                "down" => button::DOWN,
                "left" => button::LEFT,
                "right" => button::RIGHT,
                _ => return Err(wrong()),
            };
        }
        let from = from.parse().map_err(|_| wrong())?;
        let to = to.parse().map_err(|_| wrong())?;
        out.push((from, to, held, player));
    }
    Ok(out)
}

/// Frames from and to, and the dot that the phasers point at in them.
type Aims = Vec<(usize, usize, (i32, i32))>;

/// What `--aim` says.
fn aims(spec: &str) -> Option<Aims> {
    let dot = |dot: &str| {
        let (x, y) = dot.split_once(',')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    };
    if !spec.contains('@') {
        return Some(vec![(0, usize::MAX, dot(spec)?)]);
    }
    spec.split(';')
        .map(|part| {
            let (frames, at) = part.split_once('@')?;
            let (from, to) = frames.split_once('-').unwrap_or((frames, frames));
            Some((from.parse().ok()?, to.parse().ok()?, dot(at)?))
        })
        .collect()
}

/// Where the knobs are in a frame: `--knob`'s number, or a sweep.
fn knob(value: Option<&String>, frame: usize) -> u8 {
    match value.map(String::as_str) {
        Some("sweep") => {
            let at = frame % 512;
            (if at < 256 { at } else { 511 - at }) as u8
        }
        Some(n) => n.parse().unwrap_or(128),
        None => 128,
    }
}

/// A quick hash of bytes. It only tells whether something is the same.
fn hash_bytes(mut h: u64, data: &[u8]) -> u64 {
    let (words, rest) = data.as_chunks::<8>();
    for word in words {
        h = (h ^ u64::from_le_bytes(*word)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
    rest.iter().fold(h, |h, &byte| (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Seconds that this thread ran for, without the time when others had the CPU. Where the system
/// does not say that, it is the time that passed.
fn cpu(start: Instant) -> f64 {
    let ran = std::fs::read_to_string("/proc/thread-self/schedstat").ok();
    let ran = ran.and_then(|text| text.split(' ').next()?.parse::<f64>().ok());
    ran.map_or_else(|| start.elapsed().as_secs_f64(), |ns| ns / 1e9)
}

/// The four hashes of a frame that `verify` writes: memory, picture, sound and state.
fn frame_hashes(machine: &mut Machine) -> [u64; 4] {
    let picture: Vec<u8> = machine.picture().pixels.iter().flat_map(|c| c.to_le_bytes()).collect();
    let sound: Vec<u8> = machine.sound().iter().flat_map(|s| s.to_le_bytes()).collect();
    let state = machine.save_state();
    [machine.ram(), &picture[..], &sound[..], &state[..]].map(|d| hash_bytes(1, d))
}

/// Goes back to a state in a machine that has since run other frames, and compares it with one
/// that never did. Says how many frames were compared.
fn reload(
    frames: usize,
    new: &dyn Fn() -> Machine,
    step: &dyn Fn(&mut Machine, usize),
) -> Result<usize, String> {
    let (mut old, mut other) = (new(), new());
    let (mut frame, mut checked) = (1, 0);
    while frame <= frames {
        step(&mut old, frame);
        frame += 1;
        if frame < 400 || frame % 500 != 400 {
            continue;
        }
        let state = old.save_state();
        (frame..(frame + 90).min(frames + 1)).for_each(|f| step(&mut other, f));
        other.load_state(&state)?;
        for f in frame..(frame + 60).min(frames + 1) {
            step(&mut old, f);
            step(&mut other, f);
            if frame_hashes(&mut old) != frame_hashes(&mut other) {
                return Err(format!("frame {f} differs, after the state of frame {frame}"));
            }
            checked += 1;
        }
        frame = (frame + 60).min(frames + 1);
    }
    Ok(checked)
}

/// FNV-1a over the picture's colours.
fn hash(data: &[u16]) -> u64 {
    data.iter()
        .fold(0xCBF2_9CE4_8422_2325, |h, &c| (h ^ u64::from(c)).wrapping_mul(0x100_0000_01B3))
}

/// Writes the last picture, with a red cross where `mark` is.
fn write_ppm(machine: &Machine, path: &Path, mark: Option<(i32, i32)>) -> Result<(), String> {
    let picture = machine.picture();
    let mut out = format!("P6\n{} {}\n255\n", picture.width, picture.height).into_bytes();
    let head = out.len();
    for &colour in picture.pixels {
        out.extend([0, 4, 8].map(|shift| (colour >> shift & 0x0F) as u8 * 0x11));
    }
    if let Some((x, y)) = mark {
        for d in -4..=4 {
            for (x, y) in [(x + d, y), (x, y + d)] {
                if (0..picture.width as i32).contains(&x) && (0..picture.height as i32).contains(&y)
                {
                    let at = head + 3 * (y as usize * picture.width + x as usize);
                    out[at..at + 3].copy_from_slice(&[0xFF, 0, 0]);
                }
            }
        }
    }
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help" | "help")) {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let (Some(command), Some(game)) = (args.first(), args.get(1)) else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|at| args.get(at + 1));
    let has = |name: &str| args.iter().any(|a| a == name);
    let frames: usize = value("--frames").and_then(|v| v.parse().ok()).unwrap_or(600);
    let at: Vec<usize> = value("--at")
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default();
    let out = value("--out").map_or("shot", String::as_str);
    let path = Path::new(game);
    let (file, gg) = match msemu::read(path) {
        Ok(read) => read,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
    };
    let console = match value("--console").map(String::as_str) {
        Some("sms") => Some(Console::MasterSystem),
        Some("sms2") => Some(Console::MasterSystem2),
        Some("smsj") => Some(Console::MasterSystemJapan),
        Some("mark3") => Some(Console::MarkIii),
        Some("gg") => Some(Console::GameGear),
        Some("ggj") => Some(Console::GameGearJapan),
        _ => None,
    };
    let video = if has("--pal") { Video::Pal } else { Video::Ntsc };
    let settings = Settings { console, video, game_gear_file: Some(gg), ..Settings::default() };
    let mut devices = [None; 2];
    for (port, option) in ["--port1", "--port2"].into_iter().enumerate() {
        if let Some(name) = value(option) {
            let Some(device) = device(name) else {
                eprint!("{option}: no device {name}\n{USAGE}");
                return ExitCode::from(2);
            };
            devices[port] = Some(device);
        }
    }
    let new = || -> Result<Machine, String> {
        let mut machine = Machine::load(&file, &settings).map_err(|why| why.to_string())?;
        for (port, device) in devices.iter().enumerate() {
            if let Some(device) = *device {
                machine.plug(port, device);
            }
        }
        Ok(machine)
    };
    let mut machine = match new() {
        Ok(machine) => machine,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(3);
        }
    };
    let holds = match value("--hold").map(|spec| holds(spec)).transpose() {
        Ok(holds) => holds.unwrap_or_default(),
        Err(why) => {
            eprint!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let Some(aims) = value("--aim").map_or(Some(Vec::new()), |spec| aims(spec)) else {
        eprint!("--aim: cannot read it\n{USAGE}");
        return ExitCode::from(2);
    };
    let aim_in = |frame: usize| {
        aims.iter().find(|(from, to, _)| (*from..=*to).contains(&frame)).map(|&(.., dot)| dot)
    };
    let step = |machine: &mut Machine, frame: usize| {
        let mut held = [if has("--plays") { plays(frame) } else { 0 }, 0];
        for &(from, to, buttons, player) in &holds {
            if (from..=to).contains(&frame) {
                held[player] |= buttons;
            }
        }
        let aim = aim_in(frame);
        for port in 0..2 {
            machine.aim(port, aim);
            machine.turn(port, knob(value("--knob"), frame));
        }
        machine.run_frame(held);
    };
    match command.as_str() {
        "verify" | "core" => {
            let Some(out) = value("--out") else {
                eprintln!("--out is needed");
                return ExitCode::from(2);
            };
            let mut bytes = Vec::with_capacity(frames * 32);
            for frame in 1..=frames {
                step(&mut machine, frame);
                let [ram, picture, sound, state] = frame_hashes(&mut machine);
                if command == "core" {
                    bytes.extend(hash_bytes(ram, &state.to_le_bytes()).to_le_bytes());
                } else {
                    [ram, picture, sound, state].iter().for_each(|h| bytes.extend(h.to_le_bytes()));
                }
            }
            if let Err(why) = std::fs::write(out, bytes) {
                eprintln!("{out}: {why}");
                return ExitCode::FAILURE;
            }
            println!("{frames} frames");
            return ExitCode::SUCCESS;
        }
        "reload" => {
            let new = || new().unwrap_or_else(|_| unreachable!("it was made once"));
            return match reload(frames, &new, &step) {
                Ok(checked) => {
                    println!("{checked} frames after loading were the same");
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            };
        }
        "run" | "shot" => {}
        _ => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    let mut eyes = String::new();
    let last = if command == "shot" { at.iter().copied().max().unwrap_or(frames) } else { frames };
    let start = Instant::now();
    let before = cpu(start);
    // The loudest sample, and how many frames had any sound that was not silence.
    let (mut peak, mut heard) = (0i32, 0usize);
    for frame in 1..=last {
        let aim = aim_in(frame);
        step(&mut machine, frame);
        if has("--eye-frames") {
            eyes.push(match machine.eye() {
                Some(Eye::Left) => 'L',
                Some(Eye::Right) => 'R',
                None => '-',
            });
        }
        let sound = machine.sound();
        let loudest = sound.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0);
        let quiet = sound.first().is_none_or(|&first| sound.iter().all(|&s| s == first));
        peak = peak.max(loudest);
        heard += usize::from(!quiet);
        if command == "shot"
            && at.contains(&frame)
            && let Err(why) = write_ppm(
                &machine,
                Path::new(&format!("{out}-{frame}.ppm")),
                aim.filter(|_| has("--mark")),
            )
        {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
    }
    let seconds = start.elapsed().as_secs_f64();
    let us = (cpu(start) - before) * 1e6 / last.max(1) as f64;
    let ram = hash_bytes(1, machine.ram());
    println!(
        "{{\"frames\": {last}, \"seconds\": {seconds:.4}, \"us\": {us:.2}, \"ram\": \"{ram:016x}\", \"fps\": {:.0}, \"picture\": \"{:016x}\", \"console\": \"{:?}\", \"mapper\": \"{:?}\", \"sound_peak\": {peak}, \"frames_with_sound\": {heard}}}",
        last as f64 / seconds,
        hash(machine.picture().pixels),
        machine.console(),
        machine.cartridge().mapper(),
    );
    if has("--eye-frames") {
        println!("eyes: {eyes}");
    }
    ExitCode::SUCCESS
}
