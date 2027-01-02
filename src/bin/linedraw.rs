//! The game on the tablet: reads the pen, a finger and the buttons, draws
//! to the screen. rM1-launcher starts it, puts the tablet's own interface
//! away first and brings it back afterwards.

use linedraw::app::{Act, App};
use linedraw::chord::Hold;
use linedraw::device::*;
use linedraw::fb::*;
use linedraw::game::Game;
use linedraw::party::read_scores;
use linedraw::players::{history, players, read_profiles};
use linedraw::score::Sample;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Every scored stroke is added here, to tune the scoring from real lines.
const STROKES: &str = "/home/root/linedraw/strokes.jsonl";
/// The same for the mini-games of a party.
const PARTY: &str = "/home/root/linedraw/party.jsonl";
/// Who plays. Made on the tablet; `PLAYERS` (see players.example) is only
/// read for the first ones, as long as there are no profiles.
const PROFILES: &str = "/home/root/linedraw/profiles";
const PLAYERS: &str = "/home/root/linedraw/players";
/// Every turn of a party, and every finished practice game.
const SCORES: &str = "/home/root/linedraw/scores";
const GAMES: &str = "/home/root/linedraw/games";
/// Left alone this long, the game ends, so the tablet can sleep again.
const IDLE: Duration = Duration::from_secs(1200);
/// How often to look whether we have been told to end.
const LOOK: Duration = Duration::from_millis(250);
/// A finger counts only this long after the pen was last near the screen:
/// before that it is probably the drawing hand.
const PALM: Duration = Duration::from_millis(700);

const EV_SYN: u16 = 0;
const SYN_DROPPED: u16 = 3;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const LEFT: u16 = 105;
const RIGHT: u16 = 106;
const EVIOCGRAB: u32 = 0x4004_4590;
const EVIOCGKEY_96: u32 = 0x8060_4518;

/// Set by SIGTERM. Results are saved as they come, so ending is all there is to do.
static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_term(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn buttons_down(keys: &File) -> bool {
    let mut bits = [0u8; 96];
    let ok = unsafe { libc::ioctl(keys.as_raw_fd(), EVIOCGKEY_96 as _, bits.as_mut_ptr()) } >= 0;
    ok && [LEFT, RIGHT].iter().any(|k| bits[*k as usize / 8] & (1 << (k % 8)) != 0)
}

/// Keep the buttons to ourselves, so that nothing else that listens acts on
/// them. Only while none is held: a listener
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
    let ride = match (&r.track, &s.bumps) {
        (Some(t), Some(b)) => format!("\"shape\":\"{:?}\",\"want\":{},\"count\":{},\"height\":{},\"last\":{:.2},\"top\":{:.2},", t.shape, b.want, b.count, t.height(), b.last, b.top),
        _ => String::new(),
    };
    let text = format!(
        "{{\"at\":{at},\"player\":{:?},\"hand\":\"{}\",\"game\":\"{exercise:?}\",\"level\":\"{level:?}\",\"try\":{},\"from\":[{:.1},{:.1}],\"to\":[{:.1},{:.1}],\"straight\":{:.1},\"aim\":{:.1},\"stars\":{},\"bow\":[{:.2},{:.2}],\"wobble\":{:.2},\"over\":{:.2},{ride}\"xypt\":[{}]}}\n",
        g.player_id(), g.hand.name(), r.tries, r.from.0, r.from.1, r.to.0, r.to.1, s.straight, s.aim, s.stars(), s.bow.0, s.bow.1, s.wobble, s.over, pts.join(",")
    );
    OpenOptions::new().create(true).append(true).open(STROKES)?.write_all(text.as_bytes())
}

/// What a refresh of the whole panel was for.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    /// The page is on view, which may start a clock.
    Shown,
    /// The panel is black, and what was there is gone: show the page.
    Page,
}

fn add(path: &str, text: &str) {
    if let Err(e) = OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(text.as_bytes())) {
        eprintln!("linedraw: {path}: {e}");
    }
}

/// Write down whatever the last event brought.
fn save(a: &mut App) {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    for game in a.take_games() {
        add(GAMES, &game.to_line(at));
    }
    let (scores, strokes) = a.take_party();
    for l in scores {
        add(SCORES, &format!("{at}\t{l}\n"));
    }
    for l in strokes {
        add(PARTY, &format!("{{\"at\":{at},{l}}}\n"));
    }
    if let Some(text) = a.take_profiles() {
        // Under another name first, so that a flat battery cannot leave half a file.
        let new = format!("{PROFILES}.new");
        let done = File::create(&new).and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all())).and_then(|()| std::fs::rename(&new, PROFILES));
        if let Err(e) = done {
            eprintln!("linedraw: {PROFILES}: {e}");
        }
    }
}

/// Puts on the panel what an event led to, without waiting for it, so that
/// no pen movement is missed meanwhile. Returns a refresh to wait for.
fn show(fb: &mut Framebuffer, a: &App, act: Act, now: u64) -> io::Result<Option<(u32, Then)>> {
    let whole = |fb: &mut Framebuffer, mode| Ok(Some((fb.update(Rect::SCREEN, Waveform::Gc16, mode)?, Then::Shown)));
    match act {
        Act::Full => {
            a.draw(fb, now);
            whole(fb, UpdateMode::Full)
        }
        Act::Part => {
            a.draw(fb, now);
            whole(fb, UpdateMode::Partial)
        }
        // A plain refresh leaves a faint trace of what was there, as its
        // pixels were dark and the rest were not; this way every pixel has
        // just been dark.
        Act::Blank => {
            fb.fill(Rect::SCREEN, BLACK);
            Ok(Some((fb.update(Rect::SCREEN, Waveform::Gc16, UpdateMode::Full)?, Then::Page)))
        }
        Act::Fast(r) | Act::Ink(r) => {
            if matches!(act, Act::Fast(_)) {
                a.draw(fb, now);
            }
            if let Some(r) = r.clipped() {
                fb.update(r, Waveform::A2, UpdateMode::Partial)?;
            }
            Ok(None)
        }
        Act::None | Act::TakeStroke | Act::Quit => Ok(None),
    }
}

/// Whether the pen's tip is down now, and where the pen is. For when events
/// were lost: the kernel keeps only a few.
fn pen_now(pen: &File) -> Option<(bool, (i32, i32))> {
    const READ: u32 = 2 << 30 | (b'E' as u32) << 8;
    let mut keys = [0u8; 96];
    let mut axis = [[0i32; 6]; 2];
    let fd = pen.as_raw_fd();
    unsafe {
        if libc::ioctl(fd, (READ | (keys.len() as u32) << 16 | 0x18) as _, keys.as_mut_ptr()) < 0 {
            return None;
        }
        for (i, a) in axis.iter_mut().enumerate() {
            if libc::ioctl(fd, (READ | 24 << 16 | (0x40 + i as u32)) as _, a.as_mut_ptr()) < 0 {
                return None;
            }
        }
    }
    Some((keys[330 / 8] >> (330 % 8) & 1 == 1, (axis[0][0], axis[1][0])))
}

fn run() -> io::Result<&'static str> {
    let mut fb = Framebuffer::open()?;
    let (mut pen, mut touch, mut keys) = (File::open(PEN_PATH)?, File::open(TOUCH_PATH)?, File::open(KEYS_PATH)?);
    grab_buttons(&keys);
    let began = Instant::now();
    let now = || began.elapsed().as_millis() as u64;
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    let mut people = read_profiles(&read(PROFILES));
    if people.is_empty() {
        people = players(&read(PLAYERS));
    }
    let mut a = App::new(seed, people, history(&read(GAMES)), read_scores(&read(SCORES)));
    // A thread waits for the panel, and says which refresh is finished.
    let (mut panel, mut done) = UnixStream::pair()?;
    let (ask, asked) = std::sync::mpsc::channel::<u32>();
    let waiter = fb.waiter()?;
    std::thread::spawn(move || {
        for marker in asked {
            // Finished or timed out: either way it is time to go on.
            let _ = waiter.wait(marker);
            if done.write_all(&marker.to_le_bytes()).is_err() {
                return;
            }
        }
    });
    let mut next = show(&mut fb, &a, Act::Full, now())?;
    let mut waiting_for = None;

    let mut hold = Hold::default();
    let (mut raw, mut pressure, mut tip) = ((0, 0), 0, false);
    let mut pen_near = false;
    let mut pen_seen: Option<Instant> = None;
    let mut stroke: Option<Vec<Sample>> = None;
    let mut pen_tap: Option<(i32, i32)> = None;
    // A pen put down when there is nothing to draw does nothing until it is lifted.
    let mut waiting = false;
    let mut wake_at: Option<Instant> = None;
    let (mut slot, mut finger, mut finger_ok) = (0, (0, 0), false);
    // Since when nothing has happened and nothing was due.
    let mut quiet = Instant::now();
    loop {
        if STOP.load(Ordering::Relaxed) {
            return Ok("told to");
        }
        if let Some((marker, _)) = next.filter(|_| waiting_for != next.map(|n| n.0)) {
            waiting_for = Some(marker);
            let _ = ask.send(marker);
        }
        let mut fds = [pen.as_raw_fd(), touch.as_raw_fd(), keys.as_raw_fd(), panel.as_raw_fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        let due = match wake_at {
            _ if hold.timing() => Some(Duration::from_millis(50)),
            // Rounded up, so as not to wake a moment early and spin.
            Some(t) => Some(t.saturating_duration_since(Instant::now()) + Duration::from_millis(1)),
            None => None,
        };
        let wait = due.map_or(LOOK, |d| d.min(LOOK));
        let n = unsafe { libc::poll(fds.as_mut_ptr(), 4, wait.as_millis() as i32) };
        if n != 0 || due.is_some() {
            quiet = Instant::now();
        }
        if wake_at.is_some_and(|t| Instant::now() >= t) {
            let busy = stroke.is_some();
            let mut act = a.tick(&mut fb, now(), busy);
            if act == Act::TakeStroke {
                act = a.time_up(stroke.take().unwrap_or_default());
                waiting = tip;
            }
            save(&mut a);
            let then = show(&mut fb, &a, act, now())?;
            // After a refresh of everything, the next moment counts from
            // when that can be seen.
            wake_at = if then.is_some() { None } else { a.wake(now()).map(|ms| Instant::now() + Duration::from_millis(ms)) };
            next = then.or(next);
        }
        if hold.done(now()) {
            return Ok("buttons");
        }
        if n == 0 && quiet.elapsed() >= IDLE {
            return Ok("left alone");
        }
        if n == 0 {
            continue;
        }
        if n < 0 {
            continue;
        }
        if fds.iter().any(|f| f.revents & (libc::POLLERR | libc::POLLHUP) != 0) {
            return Err(io::Error::other("an input device went away"));
        }
        if fds[3].revents != 0 {
            let mut marker = [0; 4];
            panel.read_exact(&mut marker)?;
            // Anything else shown since has replaced what was to follow.
            if let Some((_, then)) = next.filter(|n| n.0 == u32::from_le_bytes(marker)) {
                next = None;
                if then == Then::Page {
                    a.draw(&mut fb, now());
                    // A line begun meanwhile.
                    if let Some(s) = &stroke {
                        a.ink(&mut fb, s, 0);
                    }
                    next = Some((fb.update(Rect::SCREEN, Waveform::Gc16, UpdateMode::Full)?, Then::Shown));
                } else {
                    a.shown(now());
                    wake_at = a.wake(now()).map(|ms| Instant::now() + Duration::from_millis(ms));
                }
            }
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
            // How much of the stroke has been shown.
            let shown = stroke.as_ref().map_or(0, |s| s.len() - 1);
            let mut lifted = false;
            for (kind, code, value) in events(&mut pen) {
                match (kind, code) {
                    (EV_ABS, 0) => raw.0 = value,
                    (EV_ABS, 1) => raw.1 = value,
                    (EV_ABS, 24) => pressure = value,
                    (EV_KEY, 320) => pen_near = value == 1,
                    (EV_KEY, 330) => tip = value == 1,
                    (EV_SYN, _) => {
                        if code == SYN_DROPPED {
                            if let Some(now) = pen_now(&pen) {
                                (tip, raw) = now;
                            }
                        }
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
                            s.push(Sample { at, pressure, ms: now() });
                        } else if waiting {
                            // Ignored until lifted.
                        } else if let Some(p) = pen_tap.filter(|_| a.drawing() && !a.on_button(px.0, px.1)) {
                            // It only began on a button: a line, and no tap.
                            pen_tap = None;
                            let from = Sample { at: (p.0 as f32, p.1 as f32), pressure, ms: now() };
                            stroke = Some(vec![from, Sample { at, ..from }]);
                        } else if pen_tap.is_none() && a.on_button(px.0, px.1) {
                            pen_tap = Some(px);
                        } else if pen_tap.is_none() && a.drawing() && stroke.is_none() {
                            stroke = Some(vec![Sample { at, pressure, ms: now() }]);
                        } else if pen_tap.is_none() && stroke.is_none() && a.start_early() {
                            // Ready before the dots have gone: they go now.
                            wake_at = None;
                            next = show(&mut fb, &a, Act::Blank, now())?;
                            stroke = Some(vec![Sample { at, pressure, ms: now() }]);
                        } else if pen_tap.is_none() && stroke.is_none() {
                            waiting = true;
                        }
                    }
                    _ => {}
                }
            }
            pen_seen = Some(Instant::now());
            // While the panel goes black there is no ink to show yet.
            let dirty = stroke.as_ref().filter(|s| shown == 0 || s.len() > shown + 1).and_then(|s| a.ink(&mut fb, s, shown));
            let black = next.is_some_and(|n| n.1 == Then::Page);
            if let Some(r) = dirty.and_then(Rect::clipped).filter(|_| !black) {
                fb.update(r, Waveform::A2, UpdateMode::Partial)?;
            }
            if lifted {
                let scored = |a: &App| a.practice().and_then(|g| g.rounds.get(g.at)).is_some_and(|r| r.done.is_some());
                let before = scored(&a);
                let act = a.stroke(stroke.take().unwrap_or_default());
                if let Some(g) = a.practice().filter(|_| !before && scored(&a)) {
                    if let Err(e) = keep(g) {
                        eprintln!("linedraw: {STROKES}: {e}");
                    }
                }
                save(&mut a);
                let then = show(&mut fb, &a, act, now())?;
                if then.is_some() {
                    wake_at = None;
                } else if a.drawing() {
                    // The stroke may have set something going.
                    wake_at = a.wake(now()).map(|ms| Instant::now() + Duration::from_millis(ms));
                }
                next = then.or(next);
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
            let act = a.tap(x, y);
            save(&mut a);
            if act == Act::Quit {
                return Ok("quit");
            }
            let then = show(&mut fb, &a, act, now())?;
            if then.is_some() {
                wake_at = None;
            }
            next = then.or(next);
        }
    }
}

fn main() {
    // SAFETY: the handler only sets a flag.
    unsafe { libc::signal(libc::SIGTERM, on_term as *const () as libc::sighandler_t) };
    match run() {
        Ok(why) => println!("linedraw: ended ({why})"),
        Err(e) => {
            eprintln!("linedraw: {e}");
            std::process::exit(1);
        }
    }
}
