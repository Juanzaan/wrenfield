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
//! - [`account_manager`] — the typed manager over both stores: merged listing,
//!   switch/remove, refresh scheduling, alt-manager import, per-account metadata
//!   and bounded JSON export/import with atomic, backed-up saves
//! - [`lunar`] — reader/writer for Lunar Client's `settings/game/accounts.json`
//! - [`token`] — bounded, validated token bundles ([`token::TokenSet`])
//! - [`profile_share`] — Lunar profile sharing: LCPS codes, the share hash, the
//!   five REST routes, `GAME_PROFILE_SHARE` token requests and the guarded zip
//!   build/import pipeline
//! - [`redact`] — secret redaction for logs and `Debug` output

mod limits;

pub mod account_manager;
pub mod auth;
pub mod cookie;
pub mod jwt;
pub mod lunar;
pub mod lunar_alt;
pub mod lunar_api;
pub mod lunar_net;
pub mod profile_share;
pub mod redact;
pub mod skins;
pub mod social_store;
pub mod social_session;
pub mod store;
pub mod token;
