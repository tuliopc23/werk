//! The artwork read small, blurred and toned in linear light, then drawn out
//! larger: the web app's `lib/artwork/wash.ts`.

use crate::images::DecodedRgba;

pub const GRID_W: usize = 96;
pub const GRID_H: usize = 54;
const WASH_W: usize = 320;
const WASH_H: usize = 180;

/// Three box passes of this radius approximate a Gaussian.
const RADIUS: isize = 8;
/// The mean brightness a wash is brought to, in linear light.
const MEAN: f32 = 0.045;
/// Brightness the highlights roll off towards, so no patch glares.
const WHITE: f32 = 0.2;
const SATURATION: f32 = 1.5;

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    255.0
        * if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
}

fn at(line: &[f32], i: isize) -> f32 {
    let last = line.len() as isize - 1;
    line.get(i.clamp(0, last) as usize)
        .copied()
        .unwrap_or_default()
}

/// One box pass along a line, edges held.
fn box_pass(line: &mut [f32]) {
    let from = line.to_vec();
    let mut sum: f32 = (-RADIUS..=RADIUS).map(|i| at(&from, i)).sum();
    for (i, out) in line.iter_mut().enumerate() {
        let i = i as isize;
        *out = sum / (2 * RADIUS + 1) as f32;
        sum += at(&from, i + RADIUS + 1) - at(&from, i - RADIUS);
    }
}

fn blur(channel: &mut [f32]) {
    for _ in 0..3 {
        for row in channel.chunks_mut(GRID_W) {
            box_pass(row);
        }
        for x in 0..GRID_W {
            let mut column: Vec<f32> = channel.iter().skip(x).step_by(GRID_W).copied().collect();
            box_pass(&mut column);
            for (cell, v) in channel.iter_mut().skip(x).step_by(GRID_W).zip(column) {
                *cell = v;
            }
        }
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// The wash of `art`, which is GRID_W by GRID_H.
pub fn wash(art: &DecodedRgba) -> DecodedRgba {
    let mut channels = [0, 1, 2].map(|c| {
        let mut channel: Vec<f32> = art
            .pixels
            .chunks(4)
            .map(|p| linear(p.get(c).copied().unwrap_or_default()))
            .collect();
        channel.resize(GRID_W * GRID_H, 0.0);
        blur(&mut channel);
        channel
    });
    let cells = (GRID_W * GRID_H) as f32;
    let mean = channels
        .iter()
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(c, weight)| c.iter().sum::<f32>() * weight)
        .sum::<f32>()
        / cells;
    let gain = (MEAN / mean.max(1e-4)).clamp(0.08, 1.2);
    let mut grid = vec![[0.0_f32; 3]; GRID_W * GRID_H];
    let [r, g, b] = &mut channels;
    let cells = r.iter().zip(g.iter()).zip(b.iter());
    for (i, (cell, ((r, g), b))) in grid.iter_mut().zip(cells).enumerate() {
        let (x, y) = (i % GRID_W, i / GRID_W);
        let v = y as f32 / (GRID_H - 1) as f32;
        // Darker towards the bottom, where rows and text sit, and at the sides.
        let fall = 1.0 - 0.3 * smoothstep(0.3, 1.0, v);
        let u = 2.0 * x as f32 / (GRID_W - 1) as f32 - 1.0;
        let shade = fall * (1.0 - 0.12 * u * u);
        let lit = [r * gain, g * gain, b * gain];
        let lum = luminance(lit);
        let toned = 1.0 / (1.0 + lum / WHITE);
        *cell = lit.map(|c| (lum + (c - lum) * SATURATION).max(0.0) * toned * shade);
    }
    draw(&grid)
}

/// Drawn out larger and dithered: a smooth dark gradient stretched across a
/// screen otherwise shows its 8-bit steps as bands.
fn draw(grid: &[[f32; 3]]) -> DecodedRgba {
    let cell = |x: usize, y: usize| {
        grid.get(y.min(GRID_H - 1) * GRID_W + x.min(GRID_W - 1))
            .copied()
            .unwrap_or_default()
    };
    let place = |at: usize, out: usize, cells: usize| {
        ((at as f32 + 0.5) * cells as f32 / out as f32 - 0.5).clamp(0.0, (cells - 1) as f32)
    };
    let mut seed = 0x9e37_79b9_u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let mut pixels = Vec::with_capacity(WASH_W * WASH_H * 4);
    for y in 0..WASH_H {
        let gy = place(y, WASH_H, GRID_H);
        let (y0, fy) = (gy as usize, gy.fract());
        for x in 0..WASH_W {
            let gx = place(x, WASH_W, GRID_W);
            let (x0, fx) = (gx as usize, gx.fract());
            let (a, b) = (cell(x0, y0), cell(x0 + 1, y0));
            let (c, d) = (cell(x0, y0 + 1), cell(x0 + 1, y0 + 1));
            for ((a, b), (c, d)) in a.into_iter().zip(b).zip(c.into_iter().zip(d)) {
                let top = a + (b - a) * fx;
                let bottom = c + (d - c) * fx;
                let v = srgb(top + (bottom - top) * fy) + noise() - noise();
                pixels.push(v.clamp(0.0, 255.0) as u8);
            }
            pixels.push(255);
        }
    }
    DecodedRgba {
        width: WASH_W as u32,
        height: WASH_H as u32,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(colour: [u8; 4]) -> DecodedRgba {
        DecodedRgba {
            width: GRID_W as u32,
            height: GRID_H as u32,
            pixels: colour.repeat(GRID_W * GRID_H),
        }
    }

    #[test]
    fn bright_art_comes_out_dark_and_keeps_its_hue() {
        let out = wash(&flat([240, 40, 40, 255]));
        assert_eq!((out.width, out.height), (320, 180));
        let middle = (90 * 320 + 160) * 4;
        let (r, g) = (out.pixels[middle], out.pixels[middle + 1]);
        assert!(r > g && r < 140, "{r} {g}");
    }

    #[test]
    fn it_darkens_towards_the_bottom() {
        let out = wash(&flat([128, 128, 128, 255]));
        assert!(out.pixels[(10 * 320 + 160) * 4] > out.pixels[(175 * 320 + 160) * 4]);
    }
}
