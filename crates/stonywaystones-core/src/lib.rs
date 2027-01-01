//! Clean-room core domain model, configuration, travel rules, and atomic persistence
//! for StonyWaystones.

#![deny(missing_docs)]

pub mod config;
pub mod error;
pub mod model;
pub mod recipes;
pub mod service;
pub mod storage;

pub use config::Config;
pub use error::{Error, Result};
pub use model::{
    BlockCoord, DimensionPos, PlayerProfile, StoreSnapshot, TravelItemKind, Visibility, WarpPlate,
    WarpPlateVariant, Waystone, WaystoneVariant, landing_offsets_for_yaw,
};
pub use service::{
    PageSlice, PlaceCheck, TravelBypass, TravelCost, TravelRequest, WaystoneService,
};

/// Build version derived from git at compile time by `build.rs`.
pub const VERSION: &str = env!("STONYWAYSTONES_VERSION");
