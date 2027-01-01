//! Clean-room core domain model, configuration, travel rules, and atomic persistence
//! for StonyObelisks.

#![deny(missing_docs)]

pub mod config;
pub mod error;
pub mod model;
pub mod recipes;
pub mod service;
pub mod storage;

pub use config::{Config, EffectiveBenefits, TierConfig};
pub use error::{Error, Result};
pub use model::{
    BlockCoord, DimensionPos, LinkPlate, LinkPlateVariant, Obelisk, ObeliskVariant, PlayerProfile,
    StoreSnapshot, TravelItemKind, Visibility, landing_offsets_for_yaw,
};
pub use service::{ObeliskService, PageSlice, PlaceCheck, TravelBypass, TravelCost, TravelRequest};

/// Build version derived from git at compile time by `build.rs`.
pub const VERSION: &str = env!("STONYOBELISKS_VERSION");
