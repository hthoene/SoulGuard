//! The SoulGuard plugin: connects commands and rules to a Soulshale server.

#![deny(unsafe_code)]

mod around;
mod bypass;
mod changers;
mod compass;
mod contract;
#[cfg(test)]
mod crash;
mod deeds;
mod entering;
mod foreign;
mod grants;
mod handler;
mod hiding;
mod identity;
mod journal;
mod kept;
mod messages;
mod movement;
mod names;
mod needs;
mod nodes;
mod passing;
mod permits;
mod plugin;
mod protects;
mod pushing;
mod source;
mod wand;
mod why;
mod worlds;

soulkit_server::sdk::export_plugin!(concurrent plugin::SoulGuard);
