//! The SoulGuard plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod plugin;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulGuard);
