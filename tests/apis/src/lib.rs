//! Descriptions of real APIs, with the types and the helpers that they need.
//!
//! Each module describes a useful part of one service, chosen for what it asks of the
//! language: several hosts, signed requests, envelopes, uploads, a watch, a bulk format.
//! The tests of this package run them against scripted responses. Nothing here sends a
//! request to a real service.
#![allow(missing_docs, dead_code, clippy::print_stdout, clippy::print_stderr)]

pub mod drive;
pub mod elasticsearch;
pub mod github;
pub mod kubernetes;
pub mod riot;
pub mod s3;
pub mod slack;
pub mod stripe;
pub mod telegram;
pub mod vault;
