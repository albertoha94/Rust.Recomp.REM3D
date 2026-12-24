//! Windows' own part of the setup (system.rs)

use std::io::{BufRead, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// where 3dsrecomp looks for hints of its own (code.rs)
pub const HINTS_IN: &str = "APPDATA";
/// the upscaler's program
pub const UPSCALER: &str = "realesrgan-ncnn-vulkan.exe";
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;

/// the compiler in the release
pub fn compiler(root: &Path, _given: Option<&Path>) -> Result<PathBuf, String> {
    let clang = root.join("clang").join("bin").join("clang.exe");
    if !clang.exists() {
        return Err(format!("clang\\bin\\clang.exe is missing from {}. Unzip the whole release again, into a folder of its own.", root.display()));
    }
    Ok(clang)
}

/// runs a command below normal priority, so the PC stays usable
pub fn low_priority(command: &mut Command) -> &mut Command {
    command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS)
}

/// the same, and without a console window of its own
pub fn low_priority_unseen(command: &mut Command) -> &mut Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
}

/// keeps a second setup out of the same game\ while this one runs (Windows frees it, however it ends)
pub fn only_one(out: &Path) -> Result<std::fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(DELETE_ON_CLOSE)
        .open(out.join("setup.lock"))
        .map_err(|e| format!("another setup is running in {}, or it can't be written to ({e}).", out.display()))
}

/// a file, once no program has it open to write any more
pub fn whole_file(path: &Path) -> Option<Vec<u8>> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut bytes = Vec::new();
    std::fs::OpenOptions::new().read(true).share_mode(0).open(path).ok()?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// asks for the game file; none: nothing was picked
pub fn pick_game() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Where is RE: The Mercenaries 3D (USA, Rev 1)?")
        .add_filter("3DS game", &["cci", "3ds"])
        .pick_file()
}

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    fn GetConsoleMode(handle: *mut std::ffi::c_void, mode: *mut u32) -> i32;
}

/// Windows' MEMORYSTATUSEX
#[repr(C)]
#[derive(Default)]
struct MemoryStatus {
    length: u32,
    load: u32,
    total: u64,
    free: u64,
    others: [u64; 5],
}

/// the memory nothing uses now
pub fn free_memory() -> Option<u64> {
    let mut status = MemoryStatus { length: std::mem::size_of::<MemoryStatus>() as u32, ..Default::default() };
    // SAFETY: the structure Windows expects, its length filled in
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.free)
}

pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-ended path and a u64 to fill in
    (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
}

pub fn stdout_is_console() -> bool {
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    let mut mode = 0;
    // SAFETY: the standard handle and a u32 to fill in
    unsafe { GetConsoleMode(GetStdHandle(STD_OUTPUT_HANDLE), &mut mode) != 0 }
}

/// started from Explorer, the console window would close before anyone read it
pub fn pause_if_own_window() {
    let mut list = [0u32; 2];
    // SAFETY: room for two ids
    let count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) };
    if count == 1 && stdout_is_console() {
        println!("\nPress Enter to close this window.");
        let _ = std::io::stdin().lock().read_line(&mut String::new());
    }
}

/// a Windows job object, which ends the programs in it when its last handle goes: with this program
pub struct EndsWithUs(*mut std::ffi::c_void);

#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(security: *const u8, name: *const u16) -> *mut std::ffi::c_void;
    fn SetInformationJobObject(job: *mut std::ffi::c_void, class: i32, information: *const u64, size: u32) -> i32;
    fn AssignProcessToJobObject(job: *mut std::ffi::c_void, process: *mut std::ffi::c_void) -> i32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

impl EndsWithUs {
    pub fn new(child: &Child) -> Option<EndsWithUs> {
        use std::os::windows::io::AsRawHandle;
        const EXTENDED_LIMIT_INFORMATION: i32 = 9;
        const KILL_ON_JOB_CLOSE: u64 = 0x2000;
        // JOBOBJECT_EXTENDED_LIMIT_INFORMATION is 144 bytes, its LimitFlags at 16
        let mut limits = [0u64; 18];
        limits[2] = KILL_ON_JOB_CLOSE;
        // SAFETY: a job of our own, the structure Windows expects (64-bit), and a child we hold
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let job = EndsWithUs(job);
            let set = SetInformationJobObject(job.0, EXTENDED_LIMIT_INFORMATION, limits.as_ptr(), 144) != 0;
            (set && AssignProcessToJobObject(job.0, child.as_raw_handle()) != 0).then_some(job)
        }
    }
}

impl Drop for EndsWithUs {
    fn drop(&mut self) {
        // SAFETY: the handle made in new
        unsafe { CloseHandle(self.0) };
    }
}
