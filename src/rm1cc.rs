//! Making way for rM1cc, which may be started from a computer while the game
//! has the screen. Its launcher first writes its process number to `OWNER`.
//! (systemd's `Conflicts=` is no help: with units made by systemd-run it did
//! not stop the running one, and kept rM1cc's finished unit loaded, so that
//! the next session could not start.)

use std::path::Path;

const OWNER: &str = "/run/rm1cc.owner";

/// Whether an rM1cc session is starting or running.
pub fn starting() -> bool {
    launcher_alive(Path::new(OWNER), Path::new("/proc"))
}

/// An old file can name a process that has gone, or whose number something
/// else has now, so the process must be the launcher. tools/restore asks the same.
fn launcher_alive(owner: &Path, proc: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(owner) else { return false };
    let Ok(pid) = text.trim().parse::<u32>() else { return false };
    std::fs::read(proc.join(pid.to_string()).join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains("rm1cc/launch"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_a_living_launcher_counts() {
        let dir = std::env::temp_dir().join(format!("linedraw-rm1cc-{}", std::process::id()));
        let owner = dir.join("owner");
        for (pid, line) in [("12", "/bin/sh\0/home/root/rm1cc/launch\0rm1cc\0"), ("13", "/usr/sbin/other\0")] {
            fs::create_dir_all(dir.join(pid)).unwrap();
            fs::write(dir.join(pid).join("cmdline"), line).unwrap();
        }
        assert!(!launcher_alive(&owner, &dir), "no file");
        for (text, want) in [("12\n", true), ("13\n", false), ("14\n", false), ("", false)] {
            fs::write(&owner, text).unwrap();
            assert_eq!(launcher_alive(&owner, &dir), want, "{text:?}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
