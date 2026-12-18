//! Unified error handling for WinBlast0.
//!
//! All fallible operations throughout the crate return [`Result<T>`] which uses
//! [`WinBlastError`] as the error type.

/// Why a Windows setting (or the undo of a shared value) was not changed. Carried as data so the
/// UI can show it in the user's language.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    #[error("managed by a policy ({0}), so it was not changed")]
    ManagedByPolicy(String),
    #[error("WinBlast is running as a different user; the change would go to the wrong account")]
    OtherUser,
    #[error("not available on this PC")]
    NotAvailable,
    #[error("the current value could not be read ({0}), so it was not changed")]
    Unreadable(String),
    #[error("Windows did not keep the new value; the change was undone")]
    NotKept,
    #[error("Windows did not keep the new value, and {0} of the changes could not be undone")]
    NotKeptNotUndone(usize),
    #[error("accepted values are {min} to {max}, not {value}")]
    OutOfRange { min: u32, max: u32, value: u32 },
    #[error("{0} is not one of the values Windows allows")]
    NotAllowed(u32),
    #[error("the value does not fit this setting")]
    WrongValue,
    #[error("the cooling mode controls this; choose Balanced on the Temperatures page first")]
    OwnedByCooling,
    #[error("Windows protects this; it can only be changed in Windows itself")]
    ReadOnly,
    #[error("not changed over Remote Desktop, because it could end this session")]
    RemoteSession,
    #[error("must not be below '{other}' ({limit})")]
    BelowOther { other: String, limit: u32 },
    #[error("must not be above '{other}' ({limit})")]
    AboveOther { other: String, limit: u32 },
    #[error("{0} has an unexpected type, so it was not changed")]
    ForeignType(String),
    #[error("'{owner}' changed the same value later (entry #{entry}). Undo that first.")]
    ChangedLater { owner: String, entry: i64 },
}

/// Unified error type for every subsystem in WinBlast0.
#[derive(Debug, thiserror::Error)]
pub enum WinBlastError {
    /// A Windows registry operation failed with Win32 / HRESULT error code and message.
    #[error("Win32 Registry Error ({0}): {1}")]
    Registry(i32, String),

    /// A Windows service protection rule or SCM call failed with error code.
    #[error("Service Control Manager Error ({0}): {1}")]
    Service(u32, String),

    /// A COM/WMI operation failed with HRESULT.
    #[error("COM/WMI Failure (HRESULT 0x{0:08X})")]
    Com(i32),

    /// An NT Kernel Status failure occurred.
    #[error("NT Kernel Status Error (0x{0:08X})")]
    NtStatus(u32),

    /// A filesystem or generic I/O operation failed.
    #[error("I/O Failure: {0}")]
    Io(#[from] std::io::Error),

    /// A Windows setting could not be changed or undone.
    #[error("{0}")]
    Setting(#[from] SettingError),

    /// Invalid argument or input provided.
    #[error("Invalid Input: {0}")]
    InvalidInput(String),

    /// An SQLite / state-ledger operation failed.
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// SQLite SQL conversion failure.
    #[error("Database conversion error: {0}")]
    DatabaseConversion(#[from] rusqlite::types::FromSqlError),

    /// A TOML rule file could not be parsed.
    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// JSON serialization/deserialization failed.
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// A WMI query or COM operation failed.
    #[error("WMI error: {0}")]
    Wmi(String),

    /// The process is not running with Administrator privileges.
    #[error("Elevation required: {0}")]
    ElevationRequired(String),

    /// The current Windows build or edition is incompatible with a tweak.
    #[error("OS incompatible: {0}")]
    OsIncompatible(String),

    /// A tweak could not be applied.
    #[error("Tweak failed: {0}")]
    TweakFailed(String),

    /// A backup or restore-point operation failed.
    #[error("Backup error: {0}")]
    Backup(String),

    /// A PowerShell / DISM invocation failed.
    #[error("PowerShell error: {0}")]
    PowerShell(String),

    /// A hardware, power-policy, or Win32 inventory operation failed.
    #[error("Hardware/Power error: {0}")]
    Hardware(String),

    /// An AppX/WinGet management error occurred.
    #[error("AppX/Package error: {0}")]
    AppX(String),

    /// The thing to remove is not installed, so nothing was changed (not an applied change).
    #[error("Not installed: {0}")]
    NotInstalled(String),

    /// A Scheduled Task operation failed.
    #[error("Scheduled Task error: {0}")]
    ScheduledTask(String),

    /// A ledger entry cannot be automatically rolled back.
    #[error("Rollback unavailable: {0}")]
    Rollback(String),

    /// Installing or uninstalling WinBlast itself failed; the text says what and why.
    #[error("{0}")]
    Install(String),
}

impl WinBlastError {
    /// Helper to convert a `std::io::Error` from registry APIs into `WinBlastError::Registry`.
    pub fn from_reg_err(err: std::io::Error) -> Self {
        let code = err.raw_os_error().unwrap_or(0);
        let msg = err.to_string();
        Self::Registry(code, msg)
    }

    /// Helper to construct a structured `Registry` error.
    pub fn registry<S: Into<String>>(code: i32, msg: S) -> Self {
        Self::Registry(code, msg.into())
    }

    /// Helper to construct a structured `Service` error.
    pub fn service<S: Into<String>>(code: u32, msg: S) -> Self {
        Self::Service(code, msg.into())
    }

    /// Helper to construct an `InvalidInput` error.
    pub fn invalid_input<S: Into<String>>(msg: S) -> Self {
        Self::InvalidInput(msg.into())
    }
}

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, WinBlastError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_formatting() {
        let reg_err = WinBlastError::Registry(2, "File not found".into());
        assert_eq!(
            reg_err.to_string(),
            "Win32 Registry Error (2): File not found"
        );

        let svc_err = WinBlastError::Service(1060, "Service does not exist".into());
        assert_eq!(
            svc_err.to_string(),
            "Service Control Manager Error (1060): Service does not exist"
        );

        let com_err = WinBlastError::Com(-2147467259); // 0x80004005
        assert!(com_err.to_string().contains("HRESULT 0x80004005"));

        let nt_err = WinBlastError::NtStatus(0xC0000022);
        assert!(nt_err.to_string().contains("0xC0000022"));

        let input_err = WinBlastError::InvalidInput("Malformed path".into());
        assert_eq!(input_err.to_string(), "Invalid Input: Malformed path");

        let io_err: WinBlastError =
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Access denied").into();
        assert!(matches!(io_err, WinBlastError::Io(_)));
    }

    #[test]
    fn test_error_helpers() {
        let reg = WinBlastError::registry(5, "Access is denied");
        assert!(matches!(reg, WinBlastError::Registry(5, _)));

        let svc = WinBlastError::service(1056, "Service already running");
        assert!(matches!(svc, WinBlastError::Service(1056, _)));

        let inp = WinBlastError::invalid_input("bad argument");
        assert!(matches!(inp, WinBlastError::InvalidInput(_)));

        let io = std::io::Error::from_raw_os_error(2);
        let from_io = WinBlastError::from_reg_err(io);
        assert!(matches!(from_io, WinBlastError::Registry(2, _)));
    }
}
