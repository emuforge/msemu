//! Runs the core without a window, for developers: to time it, and to see its pictures. It only
//! reads games (`docs/development.md`).
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use forge_app::files;
use msemu_core::input::button;
use msemu_core::{Console, Machine, Settings, Video};

const USAGE: &str = "\
usage: msemu-dev COMMAND GAME [options]

  run      runs the frames, and says how long they took and what the last picture's hash is
  shot     pictures after the frames --at (with commas), to --out-N.ppm

  --frames N      N frames (default 600)
  --at A,B,...    `shot`: after which frames
  --out PREFIX    `shot`: where the pictures go (default: shot)
  --plays         buttons: start and 1 at first, then mostly right, with 1 and 2 now and then
  --pal           PAL
  --console NAME  sms, sms2, smsj, mark3, gg or ggj (default: what the file and header say)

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

/// FNV-1a over the picture's colours.
fn hash(data: &[u16]) -> u64 {
    data.iter()
        .fold(0xCBF2_9CE4_8422_2325, |h, &c| (h ^ u64::from(c)).wrapping_mul(0x100_0000_01B3))
}

fn write_ppm(machine: &Machine, path: &Path) -> Result<(), String> {
    let picture = machine.picture();
    let mut out = format!("P6\n{} {}\n255\n", picture.width, picture.height).into_bytes();
    for &colour in picture.pixels {
        out.extend([0, 4, 8].map(|shift| (colour >> shift & 0x0F) as u8 * 0x11));
    }
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
    let (file, gg) = match files::read_game(path, &["gg"]) {
        Ok(file) => (file, true),
        Err(_) => match files::read_game(path, &["sms"]) {
            Ok(file) => (file, false),
            Err(why) => {
                eprintln!("{why}");
                return ExitCode::from(1);
            }
        },
    };
    let console = match value("--console").map(String::as_str) {
        Some("sms") => Some(Console::MasterSystem),
        Some("sms2") => Some(Console::MasterSystem2),
        Some("smsj") => Some(Console::MasterSystemJapan),
        Some("mark3") => Some(Console::MarkIii),
        Some("gg") => Some(Console::GameGear),
        Some("ggj") => Some(Console::GameGearJapan),
        _ if gg => Some(Console::GameGear),
        _ => None,
    };
    let video = if has("--pal") { Video::Pal } else { Video::Ntsc };
    let settings = Settings { console, video, ..Settings::default() };
    let mut machine = match Machine::load(&file, &settings) {
        Ok(machine) => machine,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(3);
        }
    };
    let last = if command == "shot" { at.iter().copied().max().unwrap_or(frames) } else { frames };
    let start = Instant::now();
    // The loudest sample, and how many frames had any sound that was not silence.
    let (mut peak, mut heard) = (0i32, 0usize);
    for frame in 1..=last {
        let held = if has("--plays") { plays(frame) } else { 0 };
        machine.run_frame([held, 0]);
        let sound = machine.sound();
        let loudest = sound.iter().map(|&s| i32::from(s).abs()).max().unwrap_or(0);
        let quiet = sound.first().is_none_or(|&first| sound.iter().all(|&s| s == first));
        peak = peak.max(loudest);
        heard += usize::from(!quiet);
        if command == "shot"
            && at.contains(&frame)
            && let Err(why) = write_ppm(&machine, Path::new(&format!("{out}-{frame}.ppm")))
        {
            eprintln!("{why}");
            return ExitCode::from(1);
        }
    }
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "{{\"frames\": {last}, \"seconds\": {seconds:.4}, \"fps\": {:.0}, \"picture\": \"{:016x}\", \"console\": \"{:?}\", \"mapper\": \"{:?}\", \"sound_peak\": {peak}, \"frames_with_sound\": {heard}}}",
        last as f64 / seconds,
        hash(machine.picture().pixels),
        machine.console(),
        machine.cartridge().mapper(),
    );
    ExitCode::SUCCESS
}
