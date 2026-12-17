#![cfg(not(target_arch = "wasm32"))]

//! Async process API and worker.
//!
//! This module reexports the [`async-process`](https://docs.rs/async-process) for convenience.

#[cfg(ipc)]
pub mod worker;

pub mod tap;

#[doc(no_inline)]
pub use async_process::*;

/// Gets if the current process is running with admin rights.
/// 
/// This call almost always succeeds, it will only fail in unusual restricted environments, such as
/// a sandbox that revokes rights to inspect own access tokens, or some overly broad anti-virus security hook.
#[cfg(all(windows, ipc))]
pub fn is_elevated() -> std::io::Result<bool> {
    // SAFETY: All calls are strongly typed, CloseHandle cleanup runs on error.
    unsafe {
        use std::ffi::c_void;

        use ::windows::Win32::{
            Foundation::{CloseHandle, HANDLE},
            Security,
            System::Threading::{GetCurrentProcess, OpenProcessToken},
        };

        let h_process = GetCurrentProcess();
        let mut h_token = HANDLE::default();
        OpenProcessToken(h_process, Security::TOKEN_QUERY, &mut h_token)?;

        let mut ret_len: u32 = 0;
        let mut token_info: Security::TOKEN_ELEVATION = std::mem::zeroed();
        let res = Security::GetTokenInformation(
            h_token,
            Security::TokenElevation,
            Some(std::ptr::addr_of_mut!(token_info).cast::<c_void>()),
            size_of::<Security::TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(h_token);
        res?;

        Ok(token_info.TokenIsElevated != 0)
    }
}

/// Gets if the current process is running as root.
///
/// This call always succeeds on Unix, the output type is only a `Result` for API compatibility with Windows.
#[cfg(all(unix, ipc))]
pub fn is_elevated() -> std::io::Result<bool> {
    // SAFETY: basic unix system call
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    Ok(unsafe { geteuid() } == 0)
}
