//! Windows Installer error codes.
//!
//! Silent installer/uninstaller **must** use these codes to communicate state.
//! Admin tools that manage installers use these codes to determinate how to proceed.
//!
//! Source: https://learn.microsoft.com/en-us/windows/win32/msi/error-codes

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

/// If Windows Installer determines a product might be incompatible with the current operating
/// system, it displays a dialog box informing the user and asking whether to try to install
/// anyway. This error code is returned if the user chooses not to try the installation.
pub const ERROR_APPHELP_BLOCK: i32 = 1259;

/// The Windows Installer service couldn't be accessed. Contact your support personnel to
/// verify that the Windows Installer service is properly registered.
pub const ERROR_INSTALL_SERVICE_FAILURE: i32 = 1601;

/// The user canceled installation.
pub const ERROR_INSTALL_USEREXIT: i32 = 1602;

/// A fatal error occurred during installation.
pub const ERROR_INSTALL_FAILURE: i32 = 1603;

/// Installation suspended, incomplete.
pub const ERROR_INSTALL_SUSPEND: i32 = 1604;

/// This action is only valid for products that are currently installed.
pub const ERROR_UNKNOWN_PRODUCT: i32 = 1605;

/// The feature identifier isn't registered.
pub const ERROR_UNKNOWN_FEATURE: i32 = 1606;

/// The component identifier isn't registered.
pub const ERROR_UNKNOWN_COMPONENT: i32 = 1607;

/// This is an unknown property.
pub const ERROR_UNKNOWN_PROPERTY: i32 = 1608;

/// The handle is in an invalid state.
pub const ERROR_INVALID_HANDLE_STATE: i32 = 1609;

/// The configuration data for this product is corrupt. Contact your support personnel.
pub const ERROR_BAD_CONFIGURATION: i32 = 1610;

/// The component qualifier not present.
pub const ERROR_INDEX_ABSENT: i32 = 1611;

/// The installation source for this product isn't available. Verify that the source exists
/// and that you can access it.
pub const ERROR_INSTALL_SOURCE_ABSENT: i32 = 1612;

/// This installation package can't be installed by the Windows Installer service. You must
/// install a Windows service pack that contains a newer version of the Windows Installer
/// service.
pub const ERROR_INSTALL_PACKAGE_VERSION: i32 = 1613;

/// The product is uninstalled.
pub const ERROR_PRODUCT_UNINSTALLED: i32 = 1614;

/// The SQL query syntax is invalid or unsupported.
pub const ERROR_BAD_QUERY_SYNTAX: i32 = 1615;

/// The record field does not exist.
pub const ERROR_INVALID_FIELD: i32 = 1616;

/// Another installation is already in progress. Complete that installation before proceeding
/// with this install.
pub const ERROR_INSTALL_ALREADY_RUNNING: i32 = 1618;

/// This installation package couldn't be opened. Verify that the package exists and is
/// accessible, or contact the application vendor to verify that this is a valid Windows
/// Installer package.
pub const ERROR_INSTALL_PACKAGE_OPEN_FAILED: i32 = 1619;

/// This installation package couldn't be opened. Contact the application vendor to verify
/// that this is a valid Windows Installer package.
pub const ERROR_INSTALL_PACKAGE_INVALID: i32 = 1620;

/// There was an error starting the Windows Installer service user interface. Contact your
/// support personnel.
pub const ERROR_INSTALL_UI_FAILURE: i32 = 1621;

/// There was an error opening installation log file. Verify that the specified log file
/// location exists and is writable.
pub const ERROR_INSTALL_LOG_FAILURE: i32 = 1622;

/// This language of this installation package isn't supported by your system.
pub const ERROR_INSTALL_LANGUAGE_UNSUPPORTED: i32 = 1623;

/// There was an error applying transforms. Verify that the specified transform paths are
/// valid.
pub const ERROR_INSTALL_TRANSFORM_FAILURE: i32 = 1624;

/// This installation is forbidden by system policy. Contact your system administrator.
pub const ERROR_INSTALL_PACKAGE_REJECTED: i32 = 1625;

/// The function couldn't be executed.
pub const ERROR_FUNCTION_NOT_CALLED: i32 = 1626;

/// The function failed during execution.
pub const ERROR_FUNCTION_FAILED: i32 = 1627;

/// An invalid or unknown table was specified.
pub const ERROR_INVALID_TABLE: i32 = 1628;

/// The data supplied is the wrong type.
pub const ERROR_DATATYPE_MISMATCH: i32 = 1629;

/// Data of this type isn't supported.
pub const ERROR_UNSUPPORTED_TYPE: i32 = 1630;

/// The Windows Installer service failed to start. Contact your support personnel.
pub const ERROR_CREATE_FAILED: i32 = 1631;

/// The Temp folder is either full or inaccessible. Verify that the Temp folder exists and
/// that you can write to it.
pub const ERROR_INSTALL_TEMP_UNWRITABLE: i32 = 1632;

/// This installation package isn't supported on this platform. Contact your application
/// vendor.
pub const ERROR_INSTALL_PLATFORM_UNSUPPORTED: i32 = 1633;

/// Component isn't used on this machine.
pub const ERROR_INSTALL_NOTUSED: i32 = 1634;

/// This patch package couldn't be opened. Verify that the patch package exists and is
/// accessible, or contact the application vendor to verify that this is a valid Windows
/// Installer patch package.
pub const ERROR_PATCH_PACKAGE_OPEN_FAILED: i32 = 1635;

/// This patch package couldn't be opened. Contact the application vendor to verify that this
/// is a valid Windows Installer patch package.
pub const ERROR_PATCH_PACKAGE_INVALID: i32 = 1636;

/// This patch package can't be processed by the Windows Installer service. You must install a
/// Windows service pack that contains a newer version of the Windows Installer service.
pub const ERROR_PATCH_PACKAGE_UNSUPPORTED: i32 = 1637;

/// Another version of this product is already installed. Installation of this version can't
/// continue. To configure or remove the existing version of this product, use Add/Remove
/// Programs in Control Panel.
pub const ERROR_PRODUCT_VERSION: i32 = 1638;

/// Invalid command line argument. Consult the Windows Installer SDK for detailed command-line
/// help.
pub const ERROR_INVALID_COMMAND_LINE: i32 = 1639;

/// The current user isn't permitted to perform installations from a client session of a
/// server running the Terminal Server role service.
pub const ERROR_INSTALL_REMOTE_DISALLOWED: i32 = 1640;

/// The installer can't install the upgrade patch because the program being upgraded may be
/// missing or the upgrade patch updates a different version of the program. Verify that the
/// program to be upgraded exists on your computer and that you have the correct upgrade
/// patch.
pub const ERROR_PATCH_TARGET_NOT_FOUND: i32 = 1642;

/// The patch package isn't permitted by system policy.
pub const ERROR_PATCH_PACKAGE_REJECTED: i32 = 1643;

/// One or more customizations aren't permitted by system policy.
pub const ERROR_INSTALL_TRANSFORM_REJECTED: i32 = 1644;

/// Windows Installer doesn't permit installation from a Remote Desktop Connection.
pub const ERROR_INSTALL_REMOTE_PROHIBITED: i32 = 1645;

/// The patch package isn't a removable patch package.
pub const ERROR_PATCH_REMOVAL_UNSUPPORTED: i32 = 1646;

/// The patch isn't applied to this product.
pub const ERROR_UNKNOWN_PATCH: i32 = 1647;

/// No valid sequence could be found for the set of patches.
pub const ERROR_PATCH_NO_SEQUENCE: i32 = 1648;

/// Patch removal was disallowed by policy.
pub const ERROR_PATCH_REMOVAL_DISALLOWED: i32 = 1649;

/// The XML patch data is invalid.
pub const ERROR_INVALID_PATCH_XML: i32 = 1650;

/// Administrative user failed to apply patch for a per-user managed or a per-machine
/// application that is in advertised state.
pub const ERROR_PATCH_MANAGED_ADVERTISED_PRODUCT: i32 = 1651;

/// Windows Installer isn't accessible when the computer is in Safe Mode. Exit Safe Mode and
/// try again or try using system restore to return your computer to a previous state.
/// Available beginning with Windows Installer version 4.0.
pub const ERROR_INSTALL_SERVICE_SAFEBOOT: i32 = 1652;

/// Couldn't perform a multiple-package transaction because rollback has been disabled.
/// Multiple-package installations can't run if rollback is disabled. Available beginning with
/// Windows Installer version 4.5.
pub const ERROR_ROLLBACK_DISABLED: i32 = 1653;

/// The app that you're trying to run isn't supported on this version of Windows. A Windows
/// Installer package, patch, or transform that has not been signed by Microsoft can't be
/// installed on an ARM computer.
pub const ERROR_INSTALL_REJECTED: i32 = 1654;
