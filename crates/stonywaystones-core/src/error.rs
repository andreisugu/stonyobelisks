//! Domain and persistence errors for StonyWaystones.

use thiserror::Error;

/// Convenience result alias for core operations.
pub type Result<T> = std::result::Result<T, Error>;

/// User-facing and persistence errors produced by `stonywaystones-core`.
#[derive(Debug, Error)]
pub enum Error {
    /// Requested waystone could not be found.
    #[error("waystone not found")]
    WaystoneNotFound,

    /// Requested warp plate could not be found.
    #[error("warp plate not found")]
    WarpPlateNotFound,

    /// Name failed validation (empty, too long, or invalid characters).
    #[error("invalid name: {0}")]
    InvalidName(String),

    /// Another waystone with the same normalized name already exists.
    #[error("a waystone named '{0}' already exists")]
    DuplicateName(String),

    /// Waystone cannot be placed here (limit, distance, dimension, or space).
    #[error("{0}")]
    PlacementDenied(String),

    /// Player is not allowed to modify or break this waystone.
    #[error("{0}")]
    AccessDenied(String),

    /// Player cannot warp right now (cooldown, combat, XP, dimension, monsters).
    #[error("{0}")]
    TravelDenied(String),

    /// Unknown variant or item identifier.
    #[error("unknown {kind} '{value}'")]
    UnknownIdentifier {
        /// Kind of identifier (`variant`, `item`, `visibility`, etc.).
        kind: &'static str,
        /// Rejected input value.
        value: String,
    },

    /// Configuration file could not be read, written, or parsed.
    #[error("configuration error: {0}")]
    Config(String),

    /// Persistent store could not be read or saved.
    #[error("storage error: {0}")]
    Storage(String),
}
