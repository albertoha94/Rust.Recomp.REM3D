//! The Mac's and Linux's own part of the setup (system.rs)

use std::io::IsTerminal;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// where 3dsrecomp looks for hints of its own (code.rs): in XDG_DATA_HOME on Linux, on a Mac under HOME
pub const HINTS_IN: &str = if cfg!(target_os = "macos") { "HOME" } else { "XDG_DATA_HOME" };
/// the upscaler's program
pub const UPSCALER: &str = "realesrgan-ncnn-vulkan";

/// the C compiler: the one given, else the one in the package (Linux: SteamOS has none), else the
/// system's
pub fn compiler(root: &Path, given: Option<&Path>) -> Result<PathBuf, String> {
    let runs = |program: &Path| Command::new(program).arg("--version").stdin(Stdio::null()).output().is_ok_and(|output| output.status.success());
    if let Some(given) = given {
        // the compiler works in a folder of ours: a name with folders in it has to be whole
        let given = if given.components().count() > 1 { std::path::absolute(given).unwrap_or(given.to_path_buf()) } else { given.to_path_buf() };
        return if runs(&given) { Ok(given) } else { Err(format!("the C compiler {} doesn't run.", given.display())) };
    }
    let bundled = root.join("zig").join("zig-cc");
    if bundled.is_file() {
        return if runs(&bundled) { Ok(bundled) } else { Err(format!("the package's C compiler ({}) doesn't run. Download the package again.", bundled.display())) };
    }
    if cfg!(target_os = "macos") {
        // asked first: without the tools, cc itself only brings up Apple's own window
        let tools = Command::new("xcode-select").arg("-p").output().is_ok_and(|output| output.status.success());
        let cc = PathBuf::from("/usr/bin/cc");
        return if tools && runs(&cc) {
            Ok(cc)
        } else {
            Err("Setup needs Apple's Command Line Tools (the C compiler). Open Terminal and run \"xcode-select --install\". Once they are installed, start this again.".to_owned())
        };
    }
    ["cc", "clang", "gcc"].map(PathBuf::from).into_iter().find(|program| runs(program)).ok_or("Setup needs a C compiler (cc) and none was found.".to_owned())
}

/// runs a command below normal priority, so the computer stays usable
pub fn low_priority(command: &mut Command) -> &mut Command {
    // SAFETY: setpriority may be called between fork and exec
    unsafe {
        command.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            Ok(())
        })
    }
}

/// the same (only Windows would open a window for it)
pub fn low_priority_unseen(command: &mut Command) -> &mut Command {
    low_priority(command)
}

/// keeps a second setup out of the same game/ while this one runs (the system frees it, however it ends)
pub fn only_one(out: &Path) -> Result<std::fs::File, String> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(out.join("setup.lock"))
        .map_err(|e| format!("{} can't be written to ({e}).", out.display()))?;
    match file.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => Err(format!("another setup is running in {}.", out.display())),
        // a disk that knows no locks: go on without
        _ => Ok(file),
    }
}

/// a PNG the upscaler wrote, once its last bytes are there
pub fn whole_file(path: &Path) -> Option<Vec<u8>> {
    const END: [u8; 12] = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82];
    std::fs::read(path).ok().filter(|bytes| bytes.ends_with(&END))
}

/// the script that starts the package asks
pub fn pick_game() -> Option<PathBuf> {
    None
}

/// the memory programs can still get
pub fn free_memory() -> Option<u64> {
    #[cfg(target_os = "macos")]
    if let Some(free) = mac_free() {
        return Some(free);
    }
    if cfg!(target_os = "macos") {
        let output = Command::new("/usr/bin/vm_stat").output().ok()?;
        return vm_stat_free(&String::from_utf8_lossy(&output.stdout));
    }
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find_map(|line| line.strip_prefix("MemAvailable:"))?;
    Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
}

/// the share of a Mac's memory macOS itself counts as still to be had (what memory_pressure prints). By
/// vm_stat's free and inactive pages alone an 8 GB Mac with little open ran one compiler at a time
#[cfg(target_os = "macos")]
fn mac_free() -> Option<u64> {
    fn number<T: Default>(name: &std::ffi::CStr) -> Option<T> {
        let (mut value, mut size) = (T::default(), std::mem::size_of::<T>());
        // SAFETY: it writes at most size bytes, a plain number of that size
        let result = unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut value).cast(), &mut size, std::ptr::null_mut(), 0) };
        (result == 0 && size == std::mem::size_of::<T>()).then_some(value)
    }
    let percent = number::<u32>(c"kern.memorystatus_level").filter(|percent| *percent <= 100)?;
    Some(number::<u64>(c"hw.memsize")? / 100 * u64::from(percent))
}

/// what vm_stat says is free or can be freed at once
fn vm_stat_free(text: &str) -> Option<u64> {
    let page: u64 = text.lines().next()?.split("page size of ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let pages = |name: &str| -> Option<u64> { text.lines().find_map(|line| line.strip_prefix(name))?.trim().trim_end_matches('.').parse().ok() };
    Some((pages("Pages free:")? + pages("Pages inactive:")? + pages("Pages speculative:").unwrap_or(0)) * page)
}

pub fn free_space(dir: &Path) -> Option<u64> {
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: a string that ends in 0 and a structure of plain numbers to fill in
    unsafe {
        let mut disk: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(dir.as_ptr(), &mut disk) == 0).then(|| disk.f_bavail as u64 * disk.f_frsize as u64)
    }
}

pub fn stdout_is_console() -> bool {
    std::io::stdout().is_terminal()
}

/// only Windows makes a window for the setup alone
pub fn pause_if_own_window() {}

/// a small shell that ends a program when we are gone: it waits on a pipe only we hold, which closes
/// however we end
pub struct EndsWithUs(Child);

impl EndsWithUs {
    pub fn new(child: &Child) -> Option<EndsWithUs> {
        Command::new("/bin/sh")
            .args(["-c", "read -r _; kill -9 \"$1\" 2>/dev/null", "sh", &child.id().to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
            .map(EndsWithUs)
    }
}

impl Drop for EndsWithUs {
    fn drop(&mut self) {
        // before its pipe closes: the program has ended already, and its number may be another's
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_says_how_much_memory_can_still_be_had() {
        let free = mac_free().expect("macOS's own number");
        assert!(free > 100 << 20 && free < 4 << 40, "{free}");
    }

    #[test]
    fn a_macs_free_memory_is_read() {
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               10000.\nPages active:                            150000.\nPages inactive:                           20000.\nPages speculative:                         1000.\nPages throttled:                              0.\n";
        assert_eq!(vm_stat_free(text), Some(31000 * 16384));
        assert_eq!(vm_stat_free("nothing"), None);
    }

    #[test]
    fn space_and_memory_are_known() {
        assert!(free_space(Path::new("/")).is_some_and(|free| free > 0));
        assert!(free_memory().is_some_and(|free| free > 1 << 20));
    }

    #[test]
    fn a_second_setup_is_kept_out() {
        let dir = std::env::temp_dir().join(format!("rem3d-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = only_one(&dir).unwrap();
        assert!(only_one(&dir).is_err_and(|e| e.contains("another setup")));
        drop(first);
        // a program another test starts at this moment holds the file too, till it runs its own code
        let freed = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            only_one(&dir).is_ok()
        });
        assert!(freed);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_picture_counts_once_its_end_is_there() {
        let file = std::env::temp_dir().join(format!("rem3d-png-{}", std::process::id()));
        std::fs::write(&file, b"\x89PNG....\0\0\0\0IEN").unwrap();
        assert!(whole_file(&file).is_none());
        std::fs::write(&file, b"\x89PNG....\0\0\0\0IEND\xAE\x42\x60\x82").unwrap();
        assert!(whole_file(&file).is_some());
        std::fs::remove_file(&file).unwrap();
    }

    /// as when we are killed: only the pipe closes
    #[test]
    fn a_program_ends_with_us() {
        let mut program = Command::new("sleep").arg("60").spawn().unwrap();
        let mut ends = EndsWithUs::new(&program).unwrap();
        drop(ends.0.stdin.take());
        assert!(!program.wait().unwrap().success());
        let mut program = Command::new("sleep").arg("0.3").spawn().unwrap();
        drop(EndsWithUs::new(&program).unwrap());
        assert!(program.wait().unwrap().success());
    }
}
