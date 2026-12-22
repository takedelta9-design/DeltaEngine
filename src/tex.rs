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

// ---------------------------------------------------------------- pictures in blocks of 16 bytes
// whether the card shall hold them at half their width ("Textures" on the start screen)
pub static HALF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn half() -> bool {
    HALF.load(std::sync::atomic::Ordering::Relaxed)
}
// several of a kind, layer by layer, each with its smaller copies. None: that is not what the file holds
pub fn blocks(gpu: &Gpu, label: &str, data: &[u8], format: wgpu::TextureFormat, side: u32, layers: u32, mips: u32) -> Option<wgpu::TextureView> {
    let wide = |m: u32| ((side >> m) + 3) / 4;
    let len = |m: u32| (wide(m) * wide(m) * 16) as usize;
    if data.len() != (0..mips).map(len).sum::<usize>() * layers as usize {
        return None;
    }
    let skip = half() as u32;
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side >> skip, height: side >> skip, depth_or_array_layers: layers },
        mip_level_count: mips - skip,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut o = 0;
    for z in 0..layers {
        for m in 0..mips {
            let w = wide(m);
            if m >= skip {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m - skip, origin: wgpu::Origin3d { x: 0, y: 0, z }, aspect: wgpu::TextureAspect::All },
                    &data[o..o + len(m)],
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 16), rows_per_image: Some(w) },
                    wgpu::Extent3d { width: w * 4, height: w * 4, depth_or_array_layers: 1 },
                );
            }
            o += len(m);
        }
    }
    Some(t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }))
}

// ---------------------------------------------------------------- a quarter of the room on the card: BC7, mode 6
// Every 4 x 4 points become a line through colour and cover, sixteen steps along it, eight bits a value. w: the width, a square picture
const STEPS7: [f32; 16] = [0.0, 4.0, 9.0, 13.0, 17.0, 21.0, 26.0, 30.0, 34.0, 38.0, 43.0, 47.0, 51.0, 55.0, 60.0, 64.0];
pub fn bc7(px: &[u8], w: usize) -> Vec<u8> {
    let n = w.div_ceil(4);
    let mut out = vec![0u128; n * n];
    let mut rows: Vec<(usize, &mut [u128])> = out.chunks_mut(n).enumerate().collect();
    worldsim::each(&mut rows, |(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let mut b = [Vec4::ZERO; 16];
            for (i, p) in b.iter_mut().enumerate() {
                let at = ((*y * 4 + i / 4).min(w - 1) * w + (x * 4 + i % 4).min(w - 1)) * 4;
                *p = Vec4::new(px[at] as f32, px[at + 1] as f32, px[at + 2] as f32, px[at + 3] as f32);
            }
            *o = block7(&b);
        }
    });
    out.iter().flat_map(|b| b.to_le_bytes()).collect()
}
// one value a point: half of the room, BC4. Eight steps between the highest and the lowest of 4 x 4 points
pub fn bc4(px: &[u8], w: usize) -> Vec<u8> {
    let n = w / 4;
    let mut out = vec![0u64; n * n];
    let mut rows: Vec<(usize, &mut [u64])> = out.chunks_mut(n).enumerate().collect();
    worldsim::each(&mut rows, |(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let b: [u32; 16] = std::array::from_fn(|i| px[(*y * 4 + i / 4) * w + x * 4 + i % 4] as u32);
            let (mut lo, mut hi) = (*b.iter().min().unwrap(), *b.iter().max().unwrap());
            if lo == hi {
                (lo, hi) = if hi < 255 { (lo, hi + 1) } else { (lo - 1, hi) };
            }
            *o = hi as u64 | (lo as u64) << 8;
            for (i, v) in b.iter().enumerate() {
                let t = ((v - lo) * 14 + (hi - lo)) / (2 * (hi - lo)); // 0 the lowest .. 7 the highest
                *o |= (match t { 7 => 0, 0 => 1, t => 8 - t } as u64) << (16 + 3 * i);
            }
        }
    });
    out.iter().flat_map(|b| b.to_le_bytes()).collect()
}
fn block7(b: &[Vec4; 16]) -> u128 {
    let mid = b.iter().sum::<Vec4>() / 16.0;
    // the direction in which they differ most
    let mut m = [Vec4::ZERO; 4];
    for p in b {
        let d = *p - mid;
        for k in 0..4 {
            m[k] += d * d[k];
        }
    }
    let mut v = m[0] + m[1] + m[2] + m[3];
    if v.length_squared() < 1e-6 {
        v = (0..4).map(|k| m[k]).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap();
    }
    for _ in 0..5 {
        v = v.normalize_or_zero();
        v = m[0] * v.x + m[1] * v.y + m[2] * v.z + m[3] * v.w;
    }
    v = v.normalize_or_zero();
    let (lo, hi) = b.iter().map(|p| (*p - mid).dot(v)).fold((0.0f32, 0.0f32), |a, t| (a.0.min(t), a.1.max(t)));
    let (full, none) = (b.iter().all(|p| p.w == 255.0), b.iter().all(|p| p.w == 0.0));
    // an end: seven bits a value and one they share
    let end = |e: Vec4| -> ([u32; 4], u32, Vec4) {
        let one = |s: u32| { let q = ((e - s as f32) * 0.5).round().clamp(Vec4::ZERO, Vec4::splat(127.0)); (q, q * 2.0 + s as f32) };
        let (a, z) = (one(0), one(1));
        let s = if full { 1 } else if none { 0 } else { (z.1.distance_squared(e) < a.1.distance_squared(e)) as u32 };
        let (q, is) = if s == 1 { z } else { a };
        (q.to_array().map(|x| x as u32), s, is)
    };
    let (mut e0, mut e1) = (mid + v * lo, mid + v * hi);
    let mut best = (f32::MAX, ([0; 4], 0, Vec4::ZERO), ([0; 4], 0, Vec4::ZERO), [0usize; 16]);
    for round in 0..3 {
        let (p, q) = (end(e0), end(e1));
        let d = q.2 - p.2;
        let l = d.length_squared();
        let mut ix = [0usize; 16];
        let mut err = 0.0;
        for (i, c) in b.iter().enumerate() {
            let t = if l > 0.0 { ((*c - p.2).dot(d) / l * 64.0).clamp(0.0, 64.0) } else { 0.0 };
            let k = ((t * 15.0 / 64.0 + 0.5) as usize).min(15);
            ix[i] = k;
            err += (p.2 + d * (STEPS7[k] / 64.0)).distance_squared(*c);
        }
        if err < best.0 {
            best = (err, p, q, ix);
        }
        if round == 2 || err < 1.0 {
            break;
        }
        // the two ends that fit these steps best
        let (mut aa, mut ab, mut bb, mut x0, mut x1) = (0.0, 0.0, 0.0, Vec4::ZERO, Vec4::ZERO);
        for (i, c) in b.iter().enumerate() {
            let t = STEPS7[ix[i]] / 64.0;
            (aa, ab, bb, x0, x1) = (aa + (1.0 - t) * (1.0 - t), ab + t * (1.0 - t), bb + t * t, x0 + *c * (1.0 - t), x1 + *c * t);
        }
        let det = aa * bb - ab * ab;
        if det < 1e-4 {
            break;
        }
        (e0, e1) = (((x0 * bb - x1 * ab) / det).clamp(Vec4::ZERO, Vec4::splat(255.0)), ((x1 * aa - x0 * ab) / det).clamp(Vec4::ZERO, Vec4::splat(255.0)));
    }
    let (_, mut p, mut q, mut ix) = best;
    // the first step has a bit less
    if ix[0] > 7 {
        (p, q) = (q, p);
        ix.iter_mut().for_each(|k| *k = 15 - *k);
    }
    let mut o = 1u128 << 6;
    let mut at = 7;
    let mut put = |x: u32, n: u32| { o |= (x as u128) << at; at += n };
    for c in 0..4 {
        put(p.0[c], 7);
        put(q.0[c], 7);
    }
    put(p.1, 1);
    put(q.1, 1);
    for (i, k) in ix.iter().enumerate() {
        put(*k as u32, if i == 0 { 3 } else { 4 });
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    fn back(b: u128) -> [[f32; 4]; 16] {
        assert_eq!(b & 127, 64);
        let get = |at: u32, n: u32| (b >> at) as u32 & ((1 << n) - 1);
        let ends = [0, 1].map(|e| std::array::from_fn::<f32, 4, _>(|c| (get(7 + c as u32 * 14 + e * 7, 7) * 2 + get(63 + e, 1)) as f32));
        std::array::from_fn(|i| {
            let k = if i == 0 { get(65, 3) } else { get(68 + (i as u32 - 1) * 4, 4) } as usize;
            std::array::from_fn(|c| ((ends[0][c] * (64.0 - STEPS7[k]) + ends[1][c] * STEPS7[k] + 32.0) / 64.0).floor())
        })
    }
    #[test]
    fn values_pressed() {
        let w = 256;
        let px: Vec<u8> = (0..w * w).map(|i| ((i % w) as f32 * 0.8 + 25.0 * ((i / w) as f32 * 0.3).sin()).clamp(0.0, 255.0) as u8).chain([]).collect();
        for (i, b) in bc4(&px, w).chunks_exact(8).enumerate() {
            let b = u64::from_le_bytes(b.try_into().unwrap());
            let (hi, lo) = ((b & 255) as f32, (b >> 8 & 255) as f32);
            assert!(hi > lo);
            for k in 0..16 {
                let c = b >> (16 + 3 * k) & 7;
                let v = match c { 0 => hi, 1 => lo, c => ((8 - c) as f32 * hi + (c - 1) as f32 * lo) / 7.0 };
                let is = px[(i / (w / 4) * 4 + k / 4) * w + i % (w / 4) * 4 + k % 4] as f32;
                assert!((v - is).abs() <= (hi - lo) / 14.0 + 1.0, "{v} for {is}");
            }
        }
    }
    // how far the compressed pictures are from what they were made of
    #[test]
    fn pictures_pressed() {
        needs!(Library);
        for (f, w) in [("library/birds/raven/albedo.rgba", 2048), ("library/birds/raven/normal.rgba", 2048), ("library/birds/scarlet_macaw/albedo.rgba", 2048), ("library/birds/scarlet_macaw/normal.rgba", 2048), ("library/animals/red_fox/albedo.rgba", 1024), ("library/animals/red_fox/normal.rgba", 1024), ("library/animals/zebra/albedo.rgba", 1024), ("library/animals/zebra/normal.rgba", 1024), ("library/plants/forest_fern/albedo.rgba", 1024), ("library/plants/foxglove/albedo.rgba", 1024), ("library/trees/acacia/v0_albedo.rgba", ATLAS), ("library/trees/acacia/v0_ndm.rgba", ATLAS)] {
            let Ok(px) = std::fs::read(f) else { println!("no {f}"); continue };
            let t = Instant::now();
            let z = bc7(&px, w);
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            assert_eq!(z.len(), w * w);
            let mut sum = [0.0f64; 4];
            let mut worst = 0.0f32;
            let mut out = vec![0u8; px.len()];
            for (i, b) in z.chunks_exact(16).enumerate() {
                let b = back(u128::from_le_bytes(b.try_into().unwrap()));
                for (k, p) in b.iter().enumerate() {
                    let at = ((i / (w / 4) * 4 + k / 4) * w + i % (w / 4) * 4 + k % 4) * 4;
                    // (colour counts as much as it covers)
                    let seen = if f.contains("normal") { 1.0 } else if f.contains("ndm") { (px[at + 3] > 0) as u32 as f32 } else { px[at + 3] as f32 / 255.0 };
                    for c in 0..4 {
                        out[at + c] = p[c] as u8;
                        let d = (p[c] - px[at + c] as f32).abs() * if c < 3 { seen } else { 1.0 };
                        sum[c] += (d * d) as f64;
                        worst = worst.max(d);
                    }
                }
            }
            let rms = sum.map(|s| (s / (w * w) as f64).sqrt());
            println!("{f}: {ms:.0} ms, off by {rms:.2?} of 255 on the whole, at most {worst:.0}");
            assert!(rms.iter().all(|r| *r < 12.0));
            if let Ok(to) = std::env::var("PRESSED") {
                std::fs::write(format!("{to}/{}", f.replace('/', "_")), &out).unwrap();
            }
        }
    }
}
