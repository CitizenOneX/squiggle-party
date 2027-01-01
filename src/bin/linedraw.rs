//! The game on the tablet: reads the pen, a finger and the buttons, draws
//! to the screen. Start it with tools/launch, which puts the tablet's own
//! interface away and brings it back afterwards.

use linedraw::chord::Hold;
use linedraw::device::*;
use linedraw::fb::*;
use linedraw::game::{ink, Game, Tap};
use linedraw::players::{history, players};
use linedraw::score::Sample;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Every scored stroke is added here, to tune the scoring from real lines.
const STROKES: &str = "/home/root/linedraw/strokes.jsonl";
/// Who plays (see players.example), and every finished game.
const PLAYERS: &str = "/home/root/linedraw/players";
const GAMES: &str = "/home/root/linedraw/games";
/// Left alone this long, the game ends, so the tablet can sleep again.
const IDLE: Duration = Duration::from_secs(600);
/// A finger counts only this long after the pen was last near the screen:
/// before that it is probably the drawing hand.
const PALM: Duration = Duration::from_millis(700);

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const LEFT: u16 = 105;
const RIGHT: u16 = 106;
const EVIOCGRAB: u32 = 0x4004_4590;
const EVIOCGKEY_96: u32 = 0x8060_4518;

fn buttons_down(keys: &File) -> bool {
    let mut bits = [0u8; 96];
    let ok = unsafe { libc::ioctl(keys.as_raw_fd(), EVIOCGKEY_96 as _, bits.as_mut_ptr()) } >= 0;
    ok && [LEFT, RIGHT].iter().any(|k| bits[*k as usize / 8] & (1 << (k % 8)) != 0)
}

/// Keep the buttons to ourselves, so that rM1cc's starter, which is always
/// listening, does not act on them. Only while none is held: a listener
/// that saw a press but not its release would think it held for ever.
fn grab_buttons(keys: &File) {
    for _ in 0..100 {
        if !buttons_down(keys) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if unsafe { libc::ioctl(keys.as_raw_fd(), EVIOCGRAB as _, 1) } != 0 {
        eprintln!("linedraw: the buttons are shared: {}", io::Error::last_os_error());
    }
}

fn events(f: &mut File) -> Vec<(u16, u16, i32)> {
    let mut buf = [0u8; 16 * 128];
    let n = f.read(&mut buf).unwrap_or(0);
    let half = |e: &[u8], i: usize| u16::from_le_bytes([e[i], e[i + 1]]);
    buf[..n].chunks_exact(16).map(|e| (half(e, 8), half(e, 10), i32::from_le_bytes([e[12], e[13], e[14], e[15]]))).collect()
}

fn keep(g: &Game) -> io::Result<()> {
    let r = &g.rounds[g.at];
    let (Some((stroke, s)), Some(exercise), Some(level)) = (&r.done, g.exercise, g.level) else { return Ok(()) };
    let t0 = stroke[0].ms;
    let pts: Vec<String> = stroke.iter().map(|p| format!("[{:.1},{:.1},{},{}]", p.at.0, p.at.1, p.pressure, p.ms - t0)).collect();
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let text = format!(
        "{{\"at\":{at},\"player\":{:?},\"hand\":\"{}\",\"game\":\"{exercise:?}\",\"level\":\"{level:?}\",\"try\":{},\"from\":[{:.1},{:.1}],\"to\":[{:.1},{:.1}],\"straight\":{:.1},\"aim\":{:.1},\"stars\":{},\"bow\":[{:.2},{:.2}],\"wobble\":{:.2},\"over\":{:.2},\"xypt\":[{}]}}\n",
        g.player_name(), g.hand.name(), r.tries, r.from.0, r.from.1, r.to.0, r.to.1, s.straight, s.aim, s.stars(), s.bow.0, s.bow.1, s.wobble, s.over, pts.join(",")
    );
    OpenOptions::new().create(true).append(true).open(STROKES)?.write_all(text.as_bytes())
}

fn show(fb: &mut Framebuffer, g: &Game, mode: UpdateMode) -> io::Result<()> {
    g.draw(fb);
    let marker = fb.update(Rect::SCREEN, Waveform::Gc16, mode)?;
    fb.wait(marker)
}

fn run() -> io::Result<&'static str> {
    let mut fb = Framebuffer::open()?;
    let (mut pen, mut touch, mut keys) = (File::open(PEN_PATH)?, File::open(TOUCH_PATH)?, File::open(KEYS_PATH)?);
    grab_buttons(&keys);
    let began = Instant::now();
    let now = || began.elapsed().as_millis() as u64;
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    let mut g = Game::new(seed, players(&read(PLAYERS)), history(&read(GAMES)));
    show(&mut fb, &g, UpdateMode::Full)?;

    let mut hold = Hold::default();
    let (mut raw, mut pressure, mut tip) = ((0, 0), 0, false);
    let mut pen_near = false;
    let mut pen_seen: Option<Instant> = None;
    let mut stroke: Option<Vec<Sample>> = None;
    let mut pen_tap: Option<(i32, i32)> = None;
    // A pen put down when it could not draw does nothing until it is lifted:
    // one resting on a ghost line's dot must not mark the place.
    let mut waiting = false;
    let mut hide_at: Option<Instant> = None;
    let (mut slot, mut finger, mut finger_ok) = (0, (0, 0), false);
    loop {
        let mut fds = [&pen, &touch, &keys].map(|f| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 });
        let wait = match hide_at {
            _ if hold.timing() => Duration::from_millis(50),
            // Rounded up, so as not to wake a moment early and spin.
            Some(t) => t.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
            None => IDLE,
        };
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 3, wait.as_millis() as i32) };
        if hide_at.is_some_and(|t| Instant::now() >= t) {
            hide_at = None;
            g.hide();
            // All black first. A plain refresh leaves a faint trace of the
            // dots, as their pixels were dark and the rest were not; this
            // way every pixel has just been dark.
            fb.fill(Rect::SCREEN, BLACK);
            let marker = fb.update(Rect::SCREEN, Waveform::Gc16, UpdateMode::Full)?;
            fb.wait(marker)?;
            show(&mut fb, &g, UpdateMode::Full)?;
        }
        if hold.done(now()) {
            return Ok("buttons");
        }
        if n == 0 && wait < IDLE {
            continue;
        }
        if n == 0 {
            return Ok("left alone");
        }
        if n < 0 {
            continue;
        }
        if fds.iter().any(|f| f.revents & (libc::POLLERR | libc::POLLHUP) != 0) {
            return Err(io::Error::other("an input device went away"));
        }
        let mut tapped: Option<(i32, i32)> = None;
        if fds[2].revents != 0 {
            for (kind, code, value) in events(&mut keys) {
                if kind == EV_KEY && value != 2 && (code == LEFT || code == RIGHT) {
                    hold.key(code == LEFT, value == 1, now());
                }
            }
        }
        if fds[0].revents != 0 {
            let mut dirty: Option<Rect> = None;
            let mut lifted = false;
            for (kind, code, value) in events(&mut pen) {
                match (kind, code) {
                    (EV_ABS, 0) => raw.0 = value,
                    (EV_ABS, 1) => raw.1 = value,
                    (EV_ABS, 24) => pressure = value,
                    (EV_KEY, 320) => pen_near = value == 1,
                    (EV_KEY, 330) => tip = value == 1,
                    (EV_SYN, _) => {
                        let at = pen_to_screen_fine(raw.0, raw.1);
                        let px = (at.0 as i32, at.1 as i32);
                        if !tip {
                            // Lifting ends the stroke; where the pen goes next is no part of it.
                            lifted |= stroke.is_some();
                            waiting = false;
                            if let Some(p) = pen_tap.take() {
                                tapped = Some(p);
                            }
                        } else if let Some(s) = stroke.as_mut().filter(|_| !lifted) {
                            let last = s[s.len() - 1].at;
                            s.push(Sample { at, pressure, ms: now() });
                            let r = ink(&mut fb, last, at);
                            dirty = Some(dirty.map_or(r, |d| {
                                let (x, y) = (d.x.min(r.x), d.y.min(r.y));
                                Rect::new(x, y, (d.x + d.w).max(r.x + r.w) - x, (d.y + d.h).max(r.y + r.h) - y)
                            }));
                        } else if waiting {
                            // Ignored until lifted.
                        } else if pen_tap.is_none() && g.on_button(px.0, px.1) {
                            pen_tap = Some(px);
                        } else if pen_tap.is_none() && g.drawing() && stroke.is_none() {
                            stroke = Some(vec![Sample { at, pressure, ms: now() }]);
                        } else if pen_tap.is_none() && stroke.is_none() {
                            waiting = true;
                        }
                    }
                    _ => {}
                }
            }
            pen_seen = Some(Instant::now());
            if let Some(r) = dirty.and_then(Rect::clipped) {
                fb.update(r, Waveform::A2, UpdateMode::Partial)?;
            }
            if lifted {
                if g.stroke(stroke.take().unwrap_or_default()) {
                    if let Err(e) = keep(&g) {
                        eprintln!("linedraw: {STROKES}: {e}");
                    }
                }
                show(&mut fb, &g, UpdateMode::Partial)?;
            }
        }
        if fds[1].revents != 0 {
            let palm = pen_near || pen_seen.is_some_and(|t| t.elapsed() < PALM);
            for (kind, code, value) in events(&mut touch) {
                match (kind, code) {
                    (EV_ABS, 47) => slot = value,
                    (EV_ABS, 57) if value >= 0 => finger_ok = slot == 0 && !palm,
                    (EV_ABS, 57) => {
                        if std::mem::take(&mut finger_ok) && slot == 0 && !palm {
                            tapped = Some(touch_to_screen(finger.0, finger.1));
                        }
                    }
                    (EV_ABS, 53) if slot == 0 => finger.0 = value,
                    (EV_ABS, 54) if slot == 0 => finger.1 = value,
                    _ => {}
                }
            }
        }
        if let Some((x, y)) = tapped {
            let games = g.history().len();
            match g.tap(x, y) {
                Tap::Quit => return Ok("quit"),
                // A full refresh clears what fast ink leaves behind.
                Tap::Redraw => {
                    show(&mut fb, &g, UpdateMode::Full)?;
                    hide_at = g.look_ms().map(|ms| Instant::now() + Duration::from_millis(ms));
                }
                Tap::Nothing => {}
            }
            for game in &g.history()[games..] {
                let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let done = OpenOptions::new().create(true).append(true).open(GAMES).and_then(|mut f| f.write_all(game.to_line(at).as_bytes()));
                if let Err(e) = done {
                    eprintln!("linedraw: {GAMES}: {e}");
                }
            }
        }
    }
}

fn main() {
    match run() {
        Ok(why) => println!("linedraw: ended ({why})"),
        Err(e) => {
            eprintln!("linedraw: {e}");
            std::process::exit(1);
        }
    }
}
