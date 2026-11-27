use eframe::egui::IconData;

/// Generates a 64x64 anti-aliased RGBA window icon matching `assets/icon.ico`.
pub fn generate_window_icon() -> IconData {
    let size: u32 = 64;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let bars: [(f32, f32, [f32; 3]); 5] = [
        (-0.52, 0.22, [56.0, 224.0, 210.0]),
        (-0.26, 0.50, [56.0, 224.0, 210.0]),
        (0.00, 0.62, [14.0, 165.0, 233.0]),
        (0.26, 0.38, [250.0, 178.0, 72.0]),
        (0.52, 0.18, [250.0, 178.0, 72.0]),
    ];

    for py in 0..size {
        for px in 0..size {
            let x = (px as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let y = (py as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let aa = 2.2 / size as f32;

            let d_bg = sdf_rounded_rect(x, y, 0.90, 0.90, 0.34);
            let bg_a = ((0.0 - d_bg) / aa + 0.5).clamp(0.0, 1.0);
            let t = (x + y + 2.0) * 0.25;
            let mut col = [15.0 + 15.0 * t, 20.0 + 21.0 * t, 30.0 + 29.0 * t, bg_a];

            let d_border = (d_bg + 0.03).abs() - 0.025;
            let b_a = ((0.0 - d_border) / aa + 0.5).clamp(0.0, 1.0) * bg_a * 0.55;
            if b_a > 0.0 {
                col = blend(col, [56.0, 224.0, 210.0], b_a);
            }

            for (cx, half_h, bcol) in bars {
                let d_bar = sdf_rounded_rect(x - cx, y, 0.075, half_h, 0.075);
                let bar_a = ((0.0 - d_bar) / aa + 0.5).clamp(0.0, 1.0) * bg_a;
                if bar_a > 0.0 {
                    col = blend(col, bcol, bar_a);
                }
            }

            let idx = ((py * size + px) * 4) as usize;
            rgba[idx] = col[0].clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = col[1].clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = col[2].clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (col[3] * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    IconData {
        rgba,
        width: size,
        height: size,
    }
}

fn sdf_rounded_rect(x: f32, y: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = x.abs() - bx + r;
    let qy = y.abs() - by + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn blend(dst: [f32; 4], src: [f32; 3], a: f32) -> [f32; 4] {
    let a = a.clamp(0.0, 1.0);
    [
        dst[0] * (1.0 - a) + src[0] * a,
        dst[1] * (1.0 - a) + src[1] * a,
        dst[2] * (1.0 - a) + src[2] * a,
        dst[3].max(a),
    ]
}
