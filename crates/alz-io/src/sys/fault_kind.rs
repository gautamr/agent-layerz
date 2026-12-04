//! What a failed primitive was, as far as a capability decides on it.

/// The causes a capability tells apart. Everything else is [`Other`](Self::Other) and is reported
/// as the platform words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FaultKind {
    /// The name or an earlier component does not exist.
    Missing,
    /// The name exists already.
    Exists,
    /// A link was met where none may be followed.
    Link,
    /// A component is not a folder.
    NotAFolder,
    /// The folder is not empty.
    NotEmpty,
    /// The name is a folder where a file was needed.
    IsAFolder,
    /// A socket or a device with nothing behind it was opened.
    NoSuchDevice,
    /// This platform has no implementation of the primitive yet (Windows, TASK-175).
    #[cfg_attr(
        not(windows),
        expect(dead_code, reason = "only the Windows platform module reports it")
    )]
    Unsupported,
    /// Any other failure.
    Other,
}
