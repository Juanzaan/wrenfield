//! Account library for the ojbs project: import Microsoft/Minecraft credentials,
//! resolve them to a Minecraft profile through official Xbox/Minecraft endpoints,
//! keep a local account store, and interoperate with Lunar Client's `accounts.json`.
//!
//! Modules:
//! - [`cookie`] — import-file format detection and parsing (cookie jars, Localts
//!   tokens, refresh tokens, JWTs, `mcToken` JSON, cookie headers)
//! - [`jwt`] — unverified JWT payload reads and ISO-8601 timestamp helpers
//! - [`auth`] — Microsoft refresh-token, SISU cookie, Xbox Live, XSTS and
//!   Minecraft services flows (implements the protocol; talks only to official hosts)
//! - [`store`] — the ojbs account store (`%APPDATA%\ojbs\accounts.json`)
//! - [`lunar`] — reader/writer for Lunar Client's `settings/game/accounts.json`

pub mod auth;
pub mod cookie;
pub mod jwt;
pub mod lunar;
pub mod store;
