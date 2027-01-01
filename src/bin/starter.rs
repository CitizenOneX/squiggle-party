//! Runs on the tablet all the time (a systemd service). Left and Right
//! pressed together twice, quickly, starts the game. It only reads the
//! buttons: the tablet's own interface and rM1cc's starter still see them.

use linedraw::chord::DoublePress;
use linedraw::device::KEYS_PATH;
use std::fs::File;
use std::io::Read;
use std::process::Command;
use std::time::Duration;

const LAUNCH: &str = "/home/root/linedraw/launch";

fn main() {
    const LEFT: u16 = 105;
    const RIGHT: u16 = 106;
    let mut keys = match File::open(KEYS_PATH) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("starter: {KEYS_PATH}: {e}");
            std::process::exit(1);
        }
    };
    let mut presses = DoublePress::default();
    let mut buf = [0u8; 16 * 16];
    loop {
        let Ok(n) = keys.read(&mut buf) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        for ev in buf[..n].chunks_exact(16) {
            // The time the button moved, not the time it is read: after a
            // start, or a busy moment, several may be read at once.
            let word = |i: usize| u32::from_le_bytes([ev[i], ev[i + 1], ev[i + 2], ev[i + 3]]);
            let ms = word(0) as u64 * 1000 + word(4) as u64 / 1000;
            let (kind, code, value) = (word(8) as u16, (word(8) >> 16) as u16, word(12));
            if kind != 1 || value == 2 || (code != LEFT && code != RIGHT) {
                continue;
            }
            if presses.key(code == LEFT, value == 1, ms) {
                // `launch` itself refuses while the game or rM1cc has the screen.
                match Command::new(LAUNCH).status() {
                    Ok(s) => println!("starter: launch: {s}"),
                    Err(e) => eprintln!("starter: {LAUNCH}: {e}"),
                }
            }
        }
    }
}
