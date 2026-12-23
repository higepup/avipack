//! The window's icon (doc/distribution.md, app icon).
//!
//! - Windows: the icon inside the exe, which holds the drawing for each size. eframe would take one image and smooth
//!   it to the sizes Windows asks for.
//! - macOS: none, so the bundle's icon stays.
//! - Linux (X11), and Windows when the exe was built without its icon: the 32 px drawing, enlarged.

use std::sync::Arc;

use eframe::egui::{IconData, ViewportBuilder};

const DRAWING: &[u8] = include_bytes!("../../../assets/icon/icon-32.png");
/// 128 px: window managers scale down well, up badly.
const ENLARGE: usize = 4;

/// The window with its icon, or with none (instead of eframe's own) where the exe or the bundle has it.
pub fn viewport(builder: ViewportBuilder) -> ViewportBuilder {
    let icon = if cfg!(target_os = "macos") || exe::has_icon() {
        IconData::default()
    } else {
        enlarged_drawing()
    };
    builder.with_icon(Arc::new(icon))
}

pub use exe::set_from_exe;

fn enlarged_drawing() -> IconData {
    let small = eframe::icon_data::from_png_bytes(DRAWING).expect("the icon is a PNG");
    let width = small.width as usize;
    let mut rgba = Vec::with_capacity(small.rgba.len() * ENLARGE * ENLARGE);
    for row in small.rgba.chunks_exact(width * 4) {
        let row: Vec<u8> = row
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| pixel.repeat(ENLARGE))
            .collect();
        rgba.extend(row.repeat(ENLARGE));
    }
    IconData {
        rgba,
        width: small.width * ENLARGE as u32,
        height: small.height * ENLARGE as u32,
    }
}

#[cfg(windows)]
mod exe {
    use winit::dpi::PhysicalSize;
    use winit::platform::windows::{IconExtWindows as _, WindowExtWindows as _};
    use winit::window::Icon;

    /// The icon's resource number, given by `build.rs`.
    const RESOURCE: u16 = 1;

    pub fn has_icon() -> bool {
        Icon::from_resource(RESOURCE, None).is_ok()
    }

    /// Gives the window the exe's icon in the two sizes Windows shows: small (window lists) and big (taskbar,
    /// Alt+Tab), at the screen's scale.
    pub fn set_from_exe(cc: &eframe::CreationContext<'_>) {
        let Some(window) = cc.winit_window() else {
            return;
        };
        let icon = |size: f64| {
            let size = (size * window.scale_factor()).round() as u32;
            Icon::from_resource(RESOURCE, Some(PhysicalSize::new(size, size))).ok()
        };
        if let (Some(small), Some(big)) = (icon(16.0), icon(32.0)) {
            window.set_window_icon(Some(small));
            window.set_taskbar_icon(Some(big));
        }
    }
}

#[cfg(not(windows))]
mod exe {
    pub fn has_icon() -> bool {
        false
    }

    pub fn set_from_exe(_cc: &eframe::CreationContext<'_>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlarging_keeps_the_drawing() {
        let small = eframe::icon_data::from_png_bytes(DRAWING).unwrap();
        let large = enlarged_drawing();
        let pixel = |icon: &IconData, x: usize, y: usize| {
            let at = (y * icon.width as usize + x) * 4;
            icon.rgba[at..at + 4].to_vec()
        };
        assert_eq!(large.rgba.len() as u32, large.width * large.height * 4);
        for y in 0..large.height as usize {
            for x in 0..large.width as usize {
                assert_eq!(
                    pixel(&large, x, y),
                    pixel(&small, x / ENLARGE, y / ENLARGE),
                    "{x}, {y}"
                );
            }
        }
    }
}
