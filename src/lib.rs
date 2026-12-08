#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-network-interface: real `ip(8)`-backed interface management.
//!
//! Exposes the SigmaNIC model plus parsers and mutations for links,
//! addresses, and routes via the system `ip` binary
//! (`SIGMAOS_IP` override for tests).

/// SigmaNIC network interface manager model.
pub mod sigmanic;

/// Real `ip(8)` backend.
pub mod ip;
