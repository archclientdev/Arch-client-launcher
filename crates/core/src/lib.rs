//! Arch Client Launcher core (no GUI dependency).
pub mod archive;
pub mod browserdata;
pub mod config;
pub mod endpoints;
pub mod i18n;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod modrinth;
pub mod mojang;
pub mod net;
pub mod optimize;
pub mod paths;
pub mod platform;
pub mod secure;
pub mod shortcuts;
pub mod sound;
pub mod util;

pub use util::{Ctx, Level, Res};

pub const DEFAULT_MC_VERSION: &str = "1.21.1";
pub mod auth;
