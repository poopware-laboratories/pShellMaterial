// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the device and its system services offer.

pub mod about;
pub mod finger;
pub mod line;
#[cfg(target_os = "linux")]
pub mod media;
#[cfg(target_os = "linux")]
pub mod modem;
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod sounds;
#[cfg(target_os = "linux")]
pub mod system;
pub mod wifi;
