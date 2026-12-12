use lodwright_core::plugin::ReadOptions;
use lodwright_core::texture::TextureResolver;
use lodwright_core::worldspace::{Inheritance, WorldIndex};
use lodwright_gen::{Assets, FolderAssets};
use std::collections::HashMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::path::PathBuf::from(&a[1]);
    let names: Vec<String> = std::fs::read_to_string(&a[2]).unwrap().lines().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
    let l = lodwright_api::load::load_plugins_with(&data, &names, ReadOptions { land_layers: true, ..Default::default() }).unwrap();
    let idx = WorldIndex::new(&l.plugins).unwrap();
    let res = TextureResolver::from_load_order(&l.plugins).unwrap();
    let assets = FolderAssets::open(&data, &names).unwrap();
    let sun = { let v = [0.3f32, 0.3, 0.9]; let n = (v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt(); [v[0]/n, v[1]/n, v[2]/n] };
    for wname in &a[3..] {
        let (id, _) = idx.worlds().find(|(_, n)| n.eq_ignore_ascii_case(wname)).unwrap();
        let w = idx.build(&l.plugins, id, Inheritance::None).unwrap();
        let mut count: HashMap<u32, u64> = HashMap::new();
        for (x, y) in w.land_cells() {
            if let Some(ly) = w.layers(x, y) {
                for t in ly.base.iter().flatten() { *count.entry(*t).or_default() += 4; }
                for al in &ly.alpha { *count.entry(al.texture).or_default() += 1; }
            }
        }
        {
            let (mut cells, mut with_c, mut sums, mut npx, mut layers, mut op_sum, mut op_n) = (0u64, 0u64, [0f64; 3], 0f64, 0u64, 0f64, 0f64);
            for (x, y) in w.land_cells() {
                if let Some(ly) = w.layers(x, y) {
                    cells += 1;
                    layers += ly.alpha.len() as u64;
                    for al in &ly.alpha { for o in al.opacity_grid() { op_sum += f64::from(*o); op_n += 1.0; } }
                    if let Some(c) = &ly.colors { with_c += 1; for p in c.as_slice() { for k in 0..3 { sums[k] += f64::from(p[k]); } npx += 1.0; } }
                }
            }
            println!("  cells {cells}, with VCLR {with_c}, mean VCLR {:.1} {:.1} {:.1}, alpha layers per cell {:.2}, mean layer opacity {:.3}", sums[0]/npx.max(1.0), sums[1]/npx.max(1.0), sums[2]/npx.max(1.0), layers as f64 / cells as f64, op_sum / op_n.max(1.0));
        }
        if let Ok(b) = std::env::var("BOXES") {
            for bx in b.split(';') {
                let q: Vec<i32> = bx.split(',').map(|v| v.parse().unwrap()).collect();
                let (mut n, mut c, mut lum, mut lays) = (0, 0, 0f64, 0usize);
                for x in q[0]..=q[2] { for y in q[1]..=q[3] {
                    if let Some(ly) = w.layers(x, y) { n += 1; lays += ly.alpha.len(); if let Some(cc) = &ly.colors { c += 1; lum += cc.as_slice().iter().map(|p| (f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])) / 3.0).sum::<f64>() / 1089.0; } }
                } }
                println!("  box {bx}: cells {n}, with VCLR {c}, mean VCLR lum {:.1}, alpha layers per cell {:.2}", lum / (c.max(1) as f64), lays as f64 / n.max(1) as f64);
            }
        }
        if std::env::var("SINGLE").is_ok() {
            let mut shown = 0; let mut stats = [0u32; 6];
            let mut _s = 0;
            for (x, y) in w.land_cells() {
                let (Some(ly), Some(h)) = (w.layers(x, y), w.cell(x, y)) else { continue };
                let b = ly.base; stats[0] += 1;
                if ly.alpha.len() <= 1 { stats[1] += 1; }
                if b.iter().all(|t| *t == b[0]) { stats[2] += 1; }
                { let hs = h.as_slice(); let (lo, hi) = hs.iter().fold((f32::MAX, f32::MIN), |(l, hh), v| (l.min(*v), hh.max(*v))); if hi - lo <= 150.0 { stats[3] += 1; } }
                if ly.colors.as_ref().map_or(true, |c| c.as_slice().iter().all(|p| p.iter().all(|v| *v >= 235))) { stats[4] += 1; }
                if ly.alpha.len() > 1 || b[0].is_none() || b.iter().any(|t| *t != b[0]) { continue; }
                let hs = h.as_slice();
                let (lo, hi) = hs.iter().fold((f32::MAX, f32::MIN), |(l, hh), v| (l.min(*v), hh.max(*v)));
                if hi - lo > 500.0 { continue; }
                let white = ly.colors.as_ref().map_or(true, |c| c.as_slice().iter().all(|p| p.iter().all(|v| *v >= 235)));
                let _ = white;
                let nb = true;
                if !nb { continue; }
                stats[5] += 1;
                println!("  single {x},{y} base {:08X} height {lo:.0}..{hi:.0} vclr {}", b[0].unwrap(), ly.colors.is_some());
                shown += 1; if shown > 400 { break; }
            }
            println!("  filter stats (cells, alpha<=1, same base, flat, white vclr, all) {stats:?}");
        }
        let mut v: Vec<_> = count.into_iter().collect();
        v.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
        let total: u64 = v.iter().map(|(_, c)| c).sum();
        println!("world {wname}: {} textures, {} uses", v.len(), total);
        let flat = sun[2];
        let (mut wz, mut wnl, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
        for (t, c) in v.iter().take(10) {
            let np = res.normal_path(*t).map(str::to_owned);
            let dp = res.diffuse_path(*t).map(str::to_owned);
            let mut line = format!("  {:08X} uses {:6} diffuse {:?} normal {:?}", t, c, dp, np);
            if let Some(np) = np {
                let key = format!("textures/{}", np.replace('\\', "/"));
                if let Some(img) = assets.read(&key).and_then(|b| lodwright_dds::decode(&b).ok()).and_then(|d| d.levels.into_iter().next()) {
                    let (mut sz, mut snl, mut n) = (0.0f64, 0.0f64, 0.0f64);
                    for p in img.rgba().chunks(4) {
                        let mut nv = [f32::from(p[0]) / 127.5 - 1.0, f32::from(p[1]) / 127.5 - 1.0, f32::from(p[2]) / 127.5 - 1.0];
                        let len = (nv[0]*nv[0]+nv[1]*nv[1]+nv[2]*nv[2]).sqrt().max(1e-6);
                        for k in &mut nv { *k /= len; }
                        sz += f64::from(nv[2]);
                        snl += f64::from((nv[0]*sun[0]+nv[1]*sun[1]+nv[2]*sun[2]).max(0.0));
                        n += 1.0;
                    }
                    let (mz, mnl) = (sz / n, snl / n);
                    line += &format!(" -> {}x{} mean up {:.3} mean NL {:.3} ratio {:.3}", img.width(), img.height(), mz, mnl, mnl / f64::from(flat));
                    wz += mz * *c as f64; wnl += mnl / f64::from(flat) * *c as f64; wsum += *c as f64;
                } else { line += " -> normal map not readable"; }
            }
            println!("{line}");
        }
        if wsum > 0.0 { println!("  weighted mean up {:.3}  weighted NL ratio {:.3}", wz / wsum, wnl / wsum); }
    }
}
