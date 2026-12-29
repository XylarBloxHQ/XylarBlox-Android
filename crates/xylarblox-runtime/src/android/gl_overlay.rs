//! `XYLARBLOX_ANDROID_GL_OVERLAY=<library>`: a frame overlay for OpenGL ES, drawn
//! into the game's own frames.
//!
//! Preloading MangoHud crashes the engine, whose symbols do not come from the
//! host's linker. Its library also works when it is called: its `eglSwapBuffers`
//! draws on the current surface and then does the real swap.

use std::ffi::{c_void, CString};

use crate::ffi_util::HostLibrary;

const ENV: &str = "XYLARBLOX_ANDROID_GL_OVERLAY";

fn library(value: Option<String>) -> Option<CString> {
    value.filter(|path| path.starts_with('/')).and_then(|path| CString::new(path).ok())
}

/// The overlay's `eglSwapBuffers`, when one was asked for and can be loaded.
pub(super) fn swap_buffers() -> Option<usize> {
    let path = library(std::env::var(ENV).ok())?;
    let path: &'static std::ffi::CStr = Box::leak(path.into_boxed_c_str());
    // SAFETY: the user's own overlay, named for this process, and the
    // specification's signature for the export.
    let found = unsafe {
        HostLibrary::open(path)
            .and_then(|lib| lib.function::<extern "C" fn(*mut c_void, *mut c_void) -> u32>(c"eglSwapBuffers"))
    };
    match found {
        Ok(swap) => {
            tracing::info!(target: "egl", "{ENV}: frames go through {}", path.to_string_lossy());
            Some(swap as usize)
        }
        Err(why) => {
            tracing::warn!(target: "egl", "{ENV}: {why}; playing without the overlay");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::library;

    #[test]
    fn only_a_full_path_is_loaded() {
        let given = |path: &str| library(Some(path.to_owned())).is_some();
        assert!(given("/usr/lib/mangohud/libMangoHud_opengl.so"));
        assert!(!given("") && !given("libMangoHud_opengl.so") && !given("/a\0b") && library(None).is_none());
    }
}
