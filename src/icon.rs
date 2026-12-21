//! The window / taskbar icon: a green disc with a power symbol, drawn in code.

use eframe::egui::IconData;

const SIZE: usize = 64;

pub fn make_icon() -> IconData {
    let c = SIZE as f32 / 2.0;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (px, py) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (px * px + py * py).sqrt();
            let disc = (c - 2.0 - d + 0.5).clamp(0.0, 1.0);

            // power symbol: a ring open at the top plus a vertical bar
            let angle = py.atan2(px).to_degrees(); // 0 = right, -90 = top
            let in_gap = angle > -130.0 && angle < -50.0;
            let ring = if in_gap {
                0.0
            } else {
                (4.0 - (d - 14.0).abs() + 0.5).clamp(0.0, 1.0)
            };
            let bar = if py < -3.0 && py > -26.0 {
                (3.0 - px.abs() + 0.5).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let symbol = ring.max(bar);

            let fade = y as f32 / SIZE as f32;
            let (r, g, b) = (0.0, 230.0 - 80.0 * fade, 150.0 - 40.0 * fade);
            let i = (y * SIZE + x) * 4;
            rgba[i] = (r + (255.0 - r) * symbol) as u8;
            rgba[i + 1] = (g + (255.0 - g) * symbol) as u8;
            rgba[i + 2] = (b + (255.0 - b) * symbol) as u8;
            rgba[i + 3] = (disc * 255.0) as u8;
        }
    }
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_the_declared_size() {
        let icon = make_icon();
        assert_eq!(icon.width as usize * icon.height as usize * 4, icon.rgba.len());
    }

    #[test]
    fn corners_are_transparent_and_center_is_opaque() {
        let icon = make_icon();
        let alpha = |x: usize, y: usize| icon.rgba[(y * SIZE + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(SIZE - 1, SIZE - 1), 0);
        assert_eq!(alpha(SIZE / 2, SIZE / 2 + 5), 255);
    }
}
