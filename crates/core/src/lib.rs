//! Code partagé par le service et la fenêtre de BackupMe.

pub mod access;
pub mod alerts;
pub mod backups;
pub mod client;
pub mod copies;
pub mod disks;
pub mod endpoint;
pub mod explorer;
pub mod journal;
mod lock;
pub mod mirror;
pub mod plain;
pub mod power;
pub mod preparation;
pub mod protocol;
pub mod restic;
pub mod schedule;
pub mod search;
pub mod selection;
pub mod selftest;
pub mod server;
pub mod settings;
pub mod spot;
pub mod transfer;
mod trial;
pub mod vault;
