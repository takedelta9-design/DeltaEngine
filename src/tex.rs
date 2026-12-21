// Reading the baked tree pictures and making their smaller levels.
use super::*;

// ---------------------------------------------------------------- baked atlas loading (dilate + mips)
pub fn dilate(img: &mut [u8], w: usize) {
    let mut mask: Vec<bool> = (0..w * w).map(|i| img[i * 4 + 3] > 0).collect();
    let mut upd: Vec<(usize, [u8; 3])> = Vec::new();
    let wi = w as i32;
    for _ in 0..3 {
        upd.clear();
        for y in 0..w {
            let row = y * w;
            let interior_y = y > 0 && y + 1 < w;
            for x in 0..w {
                let i = row + x;
                if mask[i] {
                    continue;
                }
                let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
                if interior_y && x > 0 && x + 1 < w {
                    for dy in [-1isize, 0, 1] {
                        let r = (i as isize + dy * w as isize) as usize;
                        for dx in [-1isize, 0, 1] {
                            let j = (r as isize + dx) as usize;
                            if mask[j] {
                                let o = j * 4;
                                sr += img[o] as u32;
                                sg += img[o + 1] as u32;
                                sb += img[o + 2] as u32;
                                n += 1;
                            }
                        }
                    }
                } else {
                    for dy in -1i32..=1 {
                        let ny = y as i32 + dy;
                        if ny < 0 || ny >= wi {
                            continue;
                        }
                        let r = ny as usize * w;
                        for dx in -1i32..=1 {
                            let nx = x as i32 + dx;
                            if nx < 0 || nx >= wi {
                                continue;
                            }
                            let j = r + nx as usize;
                            if mask[j] {
                                let o = j * 4;
                                sr += img[o] as u32;
                                sg += img[o + 1] as u32;
                                sb += img[o + 2] as u32;
                                n += 1;
                            }
                        }
                    }
                }
                if n > 0 {
                    upd.push((i, [(sr / n) as u8, (sg / n) as u8, (sb / n) as u8]));
                }
            }
        }
        for &(i, c) in &upd {
            let o = i * 4;
            img[o..o + 3].copy_from_slice(&c);
            mask[i] = true;
        }
    }
}
// next mip: albedo weights colour by coverage; depth/normal atlas averages only covered texels
pub fn mip_down(src: &[u8], w: usize, albedo: bool) -> Vec<u8> {
    let h = w / 2;
    let stride = w * 4;
    let mut out = vec![0u8; h * h * 4];
    for y in 0..h {
        let r0 = (y * 2) * stride;
        let r1 = r0 + stride;
        let out_row = y * h * 4;
        for x in 0..h {
            let sx = x * 8;
            let offs = [r0 + sx, r0 + sx + 4, r1 + sx, r1 + sx + 4];
            let (mut wsum, mut asum, mut cov) = (0u32, 0u32, 0u32);
            let (mut cr, mut cg, mut cb) = (0u32, 0u32, 0u32);
            let (mut mr, mut mg, mut mb) = (0u32, 0u32, 0u32);
            for p in offs {
                let pr = src[p] as u32;
                let pg = src[p + 1] as u32;
                let pb = src[p + 2] as u32;
                let pa = src[p + 3] as u32;
                let wgt = if albedo { pa } else if pa > 0 { 1 } else { 0 };
                cr += pr * wgt;
                cg += pg * wgt;
                cb += pb * wgt;
                mr += pr;
                mg += pg;
                mb += pb;
                wsum += wgt;
                asum += pa;
                if pa > 0 {
                    cov += 1;
                }
            }
            let o = out_row + x * 4;
            if wsum > 0 {
                out[o] = (cr / wsum) as u8;
                out[o + 1] = (cg / wsum) as u8;
                out[o + 2] = (cb / wsum) as u8;
            } else {
                out[o] = (mr / 4) as u8;
                out[o + 1] = (mg / 4) as u8;
                out[o + 2] = (mb / 4) as u8;
            }
            out[o + 3] = if albedo {
                ((asum + 2) / 4) as u8
            } else if cov > 0 {
                ((asum + (cov >> 1)) / cov) as u8
            } else {
                0
            };
        }
    }
    out
}
pub fn load_levels(dir: &str, v: usize, albedo: bool) -> Vec<Vec<u8>> {
    let name = format!("{}/v{}_{}.rgba", dir, v, if albedo { "albedo" } else { "ndm" });
    let mut base = std::fs::read(&name).unwrap_or_else(|e| panic!("{}: {}", name, e));
    assert_eq!(base.len(), ATLAS * ATLAS * 4);
    dilate(&mut base, ATLAS);
    let mut lv = Vec::with_capacity(MIPS);
    lv.push(base);
    for m in 1..MIPS {
        let w = ATLAS >> (m - 1);
        let next = mip_down(&lv[m - 1], w, albedo);
        lv.push(next);
    }
    lv
}

// baked horizon ambient occlusion per impostor view, from the baked depth: neighbours that stand closer to the
// viewer than a texel occlude it (HBAO on the height field). Stored in its own R8 atlas.
pub fn ao_levels(ndm: &[u8]) -> Vec<Vec<u8>> {
    let mut ao = vec![255u8; ATLAS * ATLAS];
    let radii = [2.0f32, 4.0, 7.0, 11.0, 16.0];
    let step_r = 2.0 / FPX as f32;
    let inv_255 = 2.0 / 255.0;
    // Precompute all 8x5 integer tap offsets and inverse radii outside the pixel loop
    let taps: [[(i32, i32, f32); 5]; 8] = std::array::from_fn(|k| {
        let (dy, dx) = (k as f32 * 0.785398).sin_cos();
        std::array::from_fn(|ri| {
            let r = radii[ri];
            ((dx * r).round() as i32, (dy * r).round() as i32, 1.0 / (r * step_r))
        })
    });
    let fpx_i = FPX as i32;
    let rows: Vec<Vec<u8>> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..NG)
            .map(|ty| {
                let taps = &taps;
                let base_y = ty * FPX;
                sc.spawn(move || {
                    let mut out = vec![255u8; FPX * ATLAS];
                    for y in 0..FPX {
                        let y_i = y as i32;
                        let src_row = (base_y + y) * ATLAS;
                        let out_row = y * ATLAS;
                        for gx in 0..ATLAS {
                            let a = ndm[(src_row + gx) * 4 + 3];
                            if a == 0 {
                                continue;
                            }
                            let tx_base = (gx / FPX) * FPX;
                            let x_i = (gx % FPX) as i32;
                            let h0 = a as f32 * inv_255 - 1.0;
                            let mut occ = 0.0f32;
                            for dir_taps in taps.iter() {
                                let mut best = 0.0f32;
                                for &(dx, dy, inv_d) in dir_taps.iter() {
                                    let nx = x_i + dx;
                                    let ny = y_i + dy;
                                    if nx < 0 || ny < 0 || nx >= fpx_i || ny >= fpx_i {
                                        break;
                                    }
                                    let an = ndm[((base_y + ny as usize) * ATLAS + tx_base + nx as usize) * 4 + 3];
                                    if an == 0 {
                                        continue;
                                    }
                                    let hn = an as f32 * inv_255 - 1.0;
                                    let s = (hn - h0) * inv_d;
                                    if s > best {
                                        best = s;
                                    }
                                }
                                if best > 0.0 {
                                    occ += best / (1.0 + best * best).sqrt();
                                }
                            }
                            if occ > 0.0 {
                                let v = (1.0 - occ * 0.125).max(0.0).powf(1.3);
                                out[out_row + gx] = (v * 255.0 + 0.5) as u8;
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (ty, r) in rows.iter().enumerate() {
        ao[ty * FPX * ATLAS..(ty + 1) * FPX * ATLAS].copy_from_slice(r);
    }
    let mut lv = Vec::with_capacity(MIPS);
    lv.push(ao);
    for m in 1..MIPS {
        let w = ATLAS >> (m - 1);
        let h = w / 2;
        let src = &lv[m - 1];
        let mut o = vec![0u8; h * h];
        for y in 0..h {
            let r0 = (2 * y) * w;
            let r1 = r0 + w;
            let orow = y * h;
            for x in 0..h {
                let sx = 2 * x;
                let s = src[r0 + sx] as u32 + src[r0 + sx + 1] as u32 + src[r1 + sx] as u32 + src[r1 + sx + 1] as u32;
                o[orow + x] = (s / 4) as u8;
            }
        }
        lv.push(o);
    }
    lv
}
pub fn box_mips(base: Vec<u8>, w: usize, n: usize) -> Vec<Vec<u8>> {
    let mut lv = vec![base];
    let mut w = w;
    while w > 1 {
        let h = w / 2;
        let stride = w * 4;
        let src = lv.last().unwrap();
        let mut o = vec![0u8; h * h * 4];
        for y in 0..h {
            let r0 = (2 * y) * stride;
            let r1 = r0 + stride;
            let orow = y * h * 4;
            for x in 0..h {
                let sx = x * 8;
                let dst = orow + x * 4;
                for c in 0..n {
                    let s = src[r0 + sx + c] as u32
                        + src[r0 + sx + 4 + c] as u32
                        + src[r1 + sx + c] as u32
                        + src[r1 + sx + 4 + c] as u32;
                    o[dst + c] = (s / 4) as u8;
                }
                if n < 4 {
                    o[dst + 3] = 255;
                }
            }
        }
        lv.push(o);
        w = h;
    }
    lv
}
