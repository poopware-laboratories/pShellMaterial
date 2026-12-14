// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who may unlock, logging in, accounts.

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod greetd;
pub mod lock;
pub mod people;
