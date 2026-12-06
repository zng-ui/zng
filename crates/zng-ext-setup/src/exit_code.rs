//! Windows Installer error codes.
//!
//! Silent installer/uninstaller **must** use these codes to communicate state.
//! Admin tools that manage installers use these codes to determinate how to proceed.
//!
//! # Crash Handler
//!
//! Note that if the setup app-process is built with with `"crash_handler"` feature enabled the
//! crash handler will detect any error code as a crash, use [`zng::app::crash_handler::force_exit`]
//! to exit or see [`SetupError::exit`] source code for notes on how to manually avoid this.
//!
//! Source: <https://learn.microsoft.com/en-us/windows/win32/msi/error-codes>
//!
//! [`zng::app::crash_handler::force_exit`]: https://zng-ui.github.io/doc/zng/app/crash_handler/fn.force_exit.html
//! [`SetupError::exit`]: crate::SetupError::exit

/// The action completed successfully.
pub const SUCCESS: i32 = 0;

/// A restart is required to complete the install. This message indicates success. This does
/// not include installs where the ForceReboot action is run.
pub const SUCCESS_REBOOT_REQUIRED: i32 = 3010;

/// The installer has initiated a restart. This message indicates success.
pub const SUCCESS_REBOOT_INITIATED: i32 = 1641;

/// The data is invalid.
pub const ERROR_INVALID_DATA: i32 = 13;

/// One of the parameters was invalid.
pub const ERROR_INVALID_PARAMETER: i32 = 87;

/// This value is returned when a custom action attempts to call a function that can't be
/// called from custom actions. The function returns the value ERROR_CALL_NOT_IMPLEMENTED.
pub const ERROR_CALL_NOT_IMPLEMENTED: i32 = 120;

/// The user canceled installation.
pub const ERROR_INSTALL_USEREXIT: i32 = 1602;

/// A fatal error occurred during installation.
pub const ERROR_INSTALL_FAILURE: i32 = 1603;

/// Installation suspended, incomplete.
pub const ERROR_INSTALL_SUSPEND: i32 = 1604;

/// The configuration data for this product is corrupt. Contact your support personnel.
pub const ERROR_BAD_CONFIGURATION: i32 = 1610;

/// Another installation is already in progress. Complete that installation before proceeding
/// with this install.
pub const ERROR_INSTALL_ALREADY_RUNNING: i32 = 1618;

/// The Temp folder is either full or inaccessible. Verify that the Temp folder exists and
/// that you can write to it.
pub const ERROR_INSTALL_TEMP_UNWRITABLE: i32 = 1632;

/// Invalid command line argument.
pub const ERROR_INVALID_COMMAND_LINE: i32 = 1639;
