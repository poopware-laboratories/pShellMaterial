// SPDX-License-Identifier: AGPL-3.0-or-later
//! Compose the displayed layers on demand and publish complete PNG files.

use crate::draw::surface::Surface;
use crate::launcher::Launcher;
use image::ImageEncoder;
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub fn frame(launcher: &mut Launcher) -> Surface {
    launcher.dismiss_screenshot_popup();
    let mut image = Surface::new(launcher.w, launcher.h);
    launcher.compose(&mut image);
    image
}

#[cfg(target_os = "linux")]
pub fn save(image: &Surface, debug: bool) -> io::Result<PathBuf> {
    if debug {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR is unset"))?;
        return save_at(image, &runtime, "pshell", true);
    }
    let dir = crate::native::storage::pictures_dir().join("Screenshots");
    fs::create_dir_all(&dir)?;
    let stem = chrono::Local::now().format("Screenshot_%Y-%m-%d_%H-%M-%S");
    save_at(image, &dir, &stem.to_string(), false)
}

fn save_at(image: &Surface, dir: &Path, stem: &str, replace: bool) -> io::Result<PathBuf> {
    static SEQUENCE: AtomicU32 = AtomicU32::new(0);
    let (temporary, file) = loop {
        let serial = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            ".pshell-screenshot-{}-{serial}",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => break (path, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        let mut file = BufWriter::new(file);
        let rgb: Vec<_> = image
            .px
            .iter()
            .flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8])
            .collect();
        image::codecs::png::PngEncoder::new(&mut file)
            .write_image(
                &rgb,
                image.w as u32,
                image.h as u32,
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| match e {
                image::ImageError::IoError(e) => e,
                _ => io::Error::other(e),
            })?;
        file.flush()?;
        if replace {
            let path = dir.join(format!("{stem}.png"));
            fs::rename(&temporary, &path)?;
            return Ok(path);
        }
        // Reserve the name only once encoding has finished. Concurrent captures
        // cannot overwrite each other, even on filesystems without hard links.
        for n in 0..1000 {
            let name = if n == 0 {
                format!("{stem}.png")
            } else {
                format!("{stem}_{n}.png")
            };
            let path = dir.join(name);
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(_) => {
                    if let Err(e) = fs::rename(&temporary, &path) {
                        let _ = fs::remove_file(&path);
                        return Err(e);
                    }
                    return Ok(path);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    })();
    let _ = fs::remove_file(temporary);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::surface::Rect;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn screenshots_keep_pixels_and_never_replace_earlier_captures() {
        let dir = crate::native::storage::home().join("screenshot-test");
        fs::create_dir_all(&dir).unwrap();
        let mut image = Surface::new(2, 3);
        image.clear(image.bounds(), 0xff00_8040);
        image.clear(Rect::new(1, 2, 1, 1), 0xff12_34fe);
        let first = save_at(&image, &dir, "test", false).unwrap();
        let second = save_at(&image, &dir, "test", false).unwrap();
        assert_ne!(first, second);
        let decoded = image::open(&second).unwrap().into_rgb8();
        assert_eq!(decoded.dimensions(), (2, 3));
        assert_eq!(decoded.get_pixel(0, 0).0, [0, 128, 64]);
        assert_eq!(decoded.get_pixel(1, 2).0, [18, 52, 254]);
        assert_eq!(
            first.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        assert!(save_at(&image, &first, "test", false).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
