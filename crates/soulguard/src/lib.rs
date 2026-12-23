//! The SoulGuard plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod plugin;
mod worlds;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulGuard);
