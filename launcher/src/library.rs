//! A library loaded while the program runs, kept for good: the release's game code.

use std::ffi::{c_char, c_void, CString};
use std::path::Path;

pub struct Library(*mut c_void);

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    pub unsafe fn open(path: &Path) -> Result<*mut c_void, String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let module = LoadLibraryW(wide.as_ptr());
        if module.is_null() { Err(format!("error {}", GetLastError())) } else { Ok(module) }
    }

    pub unsafe fn find(module: *mut c_void, name: *const c_char) -> *mut c_void {
        GetProcAddress(module, name)
    }
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;

    extern "C" {
        fn dlopen(name: *const c_char, how: i32) -> *mut c_void;
        fn dlsym(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlerror() -> *const c_char;
    }

    /// every function it calls has to be found now, so a program that lacks one says so here and
    /// not in the middle of a mission; the same number on Linux and macOS
    const RTLD_NOW: i32 = 2;

    pub unsafe fn open(path: &Path) -> Result<*mut c_void, String> {
        let name = CString::new(path.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
        let module = dlopen(name.as_ptr(), RTLD_NOW);
        if !module.is_null() {
            return Ok(module);
        }
        let why = dlerror();
        Err(if why.is_null() { "no reason given".to_owned() } else { CStr::from_ptr(why).to_string_lossy().into_owned() })
    }

    pub unsafe fn find(module: *mut c_void, name: *const c_char) -> *mut c_void {
        dlsym(module, name)
    }
}

impl Library {
    /// # Safety
    /// the library's own start code runs
    pub unsafe fn open(path: &Path) -> Result<Library, String> {
        system::open(path).map(Library)
    }

    /// where something the library exports is
    pub fn find(&self, name: &str) -> Option<*const c_void> {
        let name = CString::new(name).ok()?;
        // SAFETY: open gave the handle, and nothing closes it
        let at = unsafe { system::find(self.0, name.as_ptr()) };
        (!at.is_null()).then_some(at as *const c_void)
    }
}
