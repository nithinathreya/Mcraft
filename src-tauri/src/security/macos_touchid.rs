use crate::error::AppError;

#[cfg(target_os = "macos")]
mod imp {
    use super::AppError;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int};

    extern "C" {
        fn mcraft_macos_touchid_available() -> c_int;
        fn mcraft_macos_authenticate_device_owner(
            reason_utf8: *const c_char,
            err_buf: *mut c_char,
            err_buf_len: c_int,
        ) -> c_int;
    }

    pub fn is_touchid_available() -> bool {
        // SAFETY: pure read-only Objective-C query to LAContext with no shared pointers.
        unsafe { mcraft_macos_touchid_available() == 1 }
    }

    pub fn authenticate_for_vault_unlock(reason: &str) -> Result<(), AppError> {
        let c_reason = CString::new(reason)
            .unwrap_or_else(|_| CString::new("unlock your MCraft encrypted vault").unwrap());
        let mut err_buf = [0 as c_char; 512];
        // SAFETY: `c_reason` is a valid NUL-terminated UTF-8 string and `err_buf` has 512 writable bytes.
        let code = unsafe {
            mcraft_macos_authenticate_device_owner(
                c_reason.as_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len() as c_int,
            )
        };
        if code == 0 {
            return Ok(());
        }
        // SAFETY: Objective-C helper always NUL-terminates `err_buf`.
        let detail = unsafe { CStr::from_ptr(err_buf.as_ptr()) }
            .to_string_lossy()
            .trim()
            .to_string();
        let msg = match code {
            1 => "Touch ID authentication cancelled.".to_string(),
            2 => {
                if detail.is_empty() {
                    "Touch ID / Mac login password is unavailable on this device. Enter your master passphrase to unlock.".to_string()
                } else {
                    format!("Touch ID unavailable ({detail}). Enter your master passphrase to unlock.")
                }
            }
            _ => {
                if detail.is_empty() {
                    "Touch ID authentication failed. Please try again or enter your master passphrase.".to_string()
                } else {
                    format!("Touch ID authentication failed: {detail}")
                }
            }
        };
        Err(AppError::Security(msg))
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::AppError;

    pub fn is_touchid_available() -> bool {
        false
    }

    pub fn authenticate_for_vault_unlock(_reason: &str) -> Result<(), AppError> {
        Ok(())
    }
}

pub use imp::{authenticate_for_vault_unlock, is_touchid_available};
