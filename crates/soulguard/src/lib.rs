//! The SoulGuard plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod identity;
mod messages;
mod needs;
mod plugin;
mod protects;
mod worlds;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulGuard);
