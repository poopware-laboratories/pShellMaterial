// SPDX-License-Identifier: AGPL-3.0-or-later
//! The real screen: display, touch, rotation and the windows of other apps.

#[cfg(target_os = "linux")]
pub mod kms;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod screenshot;
#[cfg(target_os = "linux")]
pub mod touch;
pub mod turn;
#[cfg(target_os = "linux")]
pub mod wl;
