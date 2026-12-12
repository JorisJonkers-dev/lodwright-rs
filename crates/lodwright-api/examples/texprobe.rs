// SPDX-License-Identifier: GPL-3.0-only
//! Local probe (not for the repository): every far texture the object LOD of a load order uses, with its source,
//! DDS format, decode result and content statistics, and the cells of a written atlas.
//! Usage: texprobe <data> <load-order.txt> <world> <gen-out> <out-dir>
#![allow(clippy::all, clippy::pedantic, missing_docs)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use lodwright_gen::{Assets, FolderAssets, Winner, parse_lod_model};

fn norm_key(path: &str) -> String {
    let p = path.to_ascii_lowercase().replace('\\', "/");
    p.strip_prefix("data/").map_or(p.clone(), str::to_owned)
}
fn lod_model_path(model: &str) -> String {
    let m = norm_key(model);
    let m = m.strip_prefix("meshes/").unwrap_or(&m);
    let stem = m.strip_suffix(".nif").unwrap_or(m);
    format!("meshes/{stem}_lod.nif")
}
fn le32(b: &[u8], at: usize) -> u32 {
    if b.len() < at + 4 {
        return 0;
    }
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn dds_format(b: &[u8]) -> (String, u32, u32, u32) {
    if b.len() < 128 || &b[0..4] != b"DDS " {
        return ("not-dds".into(), 0, 0, 0);
    }
    let (h, w, mips) = (le32(b, 12), le32(b, 16), le32(b, 28));
    let pf_flags = le32(b, 80);
    let fourcc = &b[84..88];
    let f = if pf_flags & 0x4 != 0 {
        if fourcc == b"DX10" {
            format!("DX10:dxgi{}", le32(b, 128))
        } else {
            String::from_utf8_lossy(fourcc).into_owned()
        }
    } else {
        format!(
            "RGB{}{}",
            le32(b, 88),
            if pf_flags & 0x1 != 0 { "A" } else { "" }
        )
    };
    (f, w, h, mips.max(1))
}
#[derive(Default, Clone)]
struct Stats {
    mean: [f64; 3],
    white: f64,
    black: f64,
    amin: u8,
    amax: u8,
    amean: f64,
}
fn stats(rgba: &[u8]) -> Stats {
    let n = (rgba.len() / 4).max(1) as f64;
    let mut s = Stats {
        amin: 255,
        ..Default::default()
    };
    let (mut w, mut k, mut a) = (0u64, 0u64, 0u64);
    let mut m = [0u64; 3];
    for p in rgba.chunks_exact(4) {
        for c in 0..3 {
            m[c] += u64::from(p[c]);
        }
        if p[0] >= 245 && p[1] >= 245 && p[2] >= 245 {
            w += 1;
        }
        if p[0] <= 8 && p[1] <= 8 && p[2] <= 8 {
            k += 1;
        }
        s.amin = s.amin.min(p[3]);
        s.amax = s.amax.max(p[3]);
        a += u64::from(p[3]);
    }
    for c in 0..3 {
        s.mean[c] = m[c] as f64 / n;
    }
    s.white = w as f64 / n;
    s.black = k as f64 / n;
    s.amean = a as f64 / n;
    s
}
fn mod_of(p: &Path) -> String {
    let t = std::fs::read_link(p).unwrap_or_else(|_| p.to_path_buf());
    let s = t.to_string_lossy();
    if let Some(i) = s.find("/mods/") {
        s[i + 6..].split('/').next().unwrap_or("?").to_owned()
    } else if s.contains("steamapps") {
        "(game)".into()
    } else {
        "(generated/other)".into()
    }
}
fn walk(dir: &Path, prefix: &str, out: &mut HashMap<String, PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        let p = e.path();
        let key = format!("{prefix}{name}");
        if p.is_dir() {
            walk(&p, &format!("{key}/"), out);
        } else {
            out.insert(key, p);
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (data, lo, world_name, gen_out, out) = (
        PathBuf::from(&a[1]),
        &a[2],
        &a[3],
        PathBuf::from(&a[4]),
        PathBuf::from(&a[5]),
    );
    std::fs::create_dir_all(&out).unwrap();
    let names = lodwright_api::load::parse_load_order(&std::fs::read_to_string(lo).unwrap());
    let loaded = lodwright_api::load::load_plugins_with(&data, &names, lodwright_core::plugin::ReadOptions { land_layers: false, objects: true }).unwrap();
    let worlds = lodwright_core::worldspace::Worldspace::from_load_order(&loaded.plugins).unwrap();
    let world = worlds
        .iter()
        .find(|w| w.name().eq_ignore_ascii_case(world_name))
        .unwrap();
    let inst = lodwright_core::objects::visible_instances(&loaded.plugins, world.form_id()).unwrap();
    eprintln!("{} instances", inst.len());
    let assets = FolderAssets::open(&data, &names).unwrap();
    let mut loose = HashMap::new();
    for top in ["meshes", "textures"] {
        if let Ok(rd) = std::fs::read_dir(&data) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case(top) {
                    walk(&e.path(), &format!("{top}/"), &mut loose);
                }
            }
        }
    }
    let source = |key: &str| -> String {
        match assets.winner(key) {
            Winner::Missing => "MISSING".into(),
            Winner::Loose => loose
                .get(key)
                .map_or("loose:?".into(), |p| format!("loose:{}", mod_of(p))),
            Winner::Archive(n) => {
                let p = data.join(&n);
                format!("bsa:{n}:{}", mod_of(&p))
            }
        }
    };
    // models
    let mut models: BTreeMap<String, Option<Vec<lodwright_gen::Part>>> = BTreeMap::new();
    let mut model_inst: BTreeMap<String, (usize, BTreeSet<(i32, i32)>, BTreeSet<String>)> = BTreeMap::new();
    let own_lod: BTreeSet<u32> = BTreeSet::new();
    let _ = own_lod;
    for i in &inst {
        let p = lod_model_path(&i.model);
        models.entry(p.clone()).or_insert_with(|| {
            assets.read(&p).and_then(|b| parse_lod_model(&b).ok())
        });
        let e = model_inst.entry(p).or_default();
        if i.part {
            continue;
        }
        e.0 += 1;
        let (cx, cy) = i.cell.unwrap_or((
            (i.placement.pos[0] / 4096.0).floor() as i32,
            (i.placement.pos[1] / 4096.0).floor() as i32,
        ));
        e.1.insert((cx.div_euclid(4) * 4, cy.div_euclid(4) * 4));
        e.2.insert(loaded.plugins[i.reference_plugin].0.clone());
    }
    // models table
    let mut mt = String::from("model\tfound\tsource\tinstances\tblocks\tparts\tparts_no_diffuse\tuv_min\tuv_max\tuv_outside_share\tdiffuse\tplugins\n");
    let mut tex_use: BTreeMap<String, (BTreeSet<String>, usize, BTreeSet<(i32, i32)>, f64, usize)> =
        BTreeMap::new();
    let mut normal_of: BTreeMap<String, String> = BTreeMap::new();
    for (p, m) in &models {
        let (n, blocks, plugs) = model_inst.get(p).cloned().unwrap_or_default();
        let src = source(p);
        match m {
            None => {
                let _ = writeln!(mt, "{p}\tno\t{src}\t{n}\t{}\t0\t0\t\t\t\t\t{}", blocks.len(), plugs.into_iter().collect::<Vec<_>>().join(","));
            }
            Some(parts) => {
                let mut lo = [f32::MAX; 2];
                let mut hi = [f32::MIN; 2];
                let (mut outside, mut total) = (0usize, 0usize);
                let mut diffs = Vec::new();
                for part in parts {
                    let mut pout = 0usize;
                    for uv in &part.uv {
                        for c in 0..2 {
                            lo[c] = lo[c].min(uv[c]);
                            hi[c] = hi[c].max(uv[c]);
                        }
                        if uv[0] < -0.02 || uv[0] > 1.02 || uv[1] < -0.02 || uv[1] > 1.02 {
                            pout += 1;
                        }
                    }
                    outside += pout;
                    total += part.uv.len();
                    let k = part.diffuse.as_deref().map_or("(none)".to_owned(), norm_key);
                    if let Some(nm) = &part.normal_map {
                        normal_of.entry(k.clone()).or_insert_with(|| norm_key(nm));
                    }
                    diffs.push(k.clone());
                    let e = tex_use.entry(k).or_default();
                    e.0.insert(p.clone());
                    e.1 += n;
                    e.2.extend(blocks.iter().copied());
                    e.3 += pout as f64 / part.uv.len().max(1) as f64 * n as f64;
                    e.4 += usize::from(part.alpha);
                }
                let nod = parts.iter().filter(|x| x.diffuse.is_none()).count();
                let _ = writeln!(
                    mt,
                    "{p}\tyes\t{src}\t{n}\t{}\t{}\t{nod}\t{:.2},{:.2}\t{:.2},{:.2}\t{:.3}\t{}\t{}",
                    blocks.len(),
                    parts.len(),
                    lo[0],
                    lo[1],
                    hi[0],
                    hi[1],
                    outside as f64 / total.max(1) as f64,
                    diffs.join(" | "),
                    plugs.into_iter().collect::<Vec<_>>().join(",")
                );
            }
        }
    }
    std::fs::write(out.join(format!("{world_name}-models.tsv")), mt).unwrap();
    // textures table
    let mut tt = String::from("texture\trole\tsource\tformat\tw\th\tmips\tdecoded\tmean_r\tmean_g\tmean_b\twhite\tblack\talpha_min\talpha_max\talpha_mean\tmodels\tinstances\tblocks\tinst_weighted_uv_outside\talpha_parts\tnormal_map\n");
    let mut sizes: Vec<(String, u32, u32)> = Vec::new();
    let mut src_stats: HashMap<String, Stats> = HashMap::new();
    let mut keys: Vec<String> = tex_use.keys().cloned().collect();
    if !keys.iter().any(|k| k == "(none)") {
        keys.push("(none)".into());
    }
    let mut row = |k: &str, role: &str, u: Option<&(BTreeSet<String>, usize, BTreeSet<(i32, i32)>, f64, usize)>, nm: &str, tt: &mut String| -> Option<lodwright_dds::Image> {
        let bytes = if k == "(none)" { None } else { assets.read(k) };
        let (fmt, w, h, mips) = bytes.as_deref().map_or(("-".into(), 0, 0, 0), dds_format);
        let (dec, img) = match bytes.as_deref().map(lodwright_dds::decode_image) {
            None => ("missing".to_owned(), None),
            Some(Ok(i)) => ("ok".to_owned(), Some(i)),
            Some(Err(e)) => (format!("ERR {e}"), None),
        };
        let s = img.as_ref().map(|i| stats(i.rgba())).unwrap_or_default();
        let (nmod, ninst, nblk, uvo, ap) = u.map_or((0, 0, 0, 0.0, 0), |u| (u.0.len(), u.1, u.2.len(), u.3, u.4));
        let _ = writeln!(
            tt,
            "{k}\t{role}\t{}\t{fmt}\t{w}\t{h}\t{mips}\t{dec}\t{:.0}\t{:.0}\t{:.0}\t{:.3}\t{:.3}\t{}\t{}\t{:.0}\t{nmod}\t{ninst}\t{nblk}\t{uvo:.0}\t{ap}\t{nm}",
            if k == "(none)" { "-".into() } else { source(k) },
            s.mean[0], s.mean[1], s.mean[2], s.white, s.black, s.amin, s.amax, s.amean
        );
        img
    };
    for k in &keys {
        let nm = normal_of.get(k).cloned().unwrap_or_default();
        let img = row(k, "diffuse", tex_use.get(k), &nm, &mut tt);
        match img {
            Some(i) => {
                src_stats.insert(k.clone(), stats(i.rgba()));
                sizes.push((k.clone(), i.width(), i.height()));
            }
            None => sizes.push((k.clone(), 8, 8)),
        }
        if !nm.is_empty() {
            row(&nm, "normal", tex_use.get(k), "", &mut tt);
        }
    }
    std::fs::write(out.join(format!("{world_name}-textures.tsv")), tt).unwrap();
    // atlas cells
    let atlas = lodwright_gen::pack(&sizes);
    let wl = world_name.to_ascii_lowercase();
    let ap = gen_out.join(format!("textures/landscape/lod/{wl}/blocks/{wl}.buildings.dds"));
    let mut ct = String::from("texture\tx\ty\tw\th\tsrc_w\tsrc_h\tcell_r\tcell_g\tcell_b\tcell_white\tcell_black\tcell_alpha_min\tcell_alpha_max\tsrc_r\tsrc_g\tsrc_b\n");
    if let Ok(b) = std::fs::read(&ap) {
        let d = lodwright_dds::decode(&b).unwrap();
        let img = &d.levels[0];
        eprintln!("atlas {}x{} pack {}x{}", img.width(), img.height(), atlas.width, atlas.height);
        let szs: HashMap<&str, (u32, u32)> = sizes.iter().map(|(k, w, h)| (k.as_str(), (*w, *h))).collect();
        for (k, r) in &atlas.rects {
            let mut px = Vec::with_capacity((r.w * r.h * 4) as usize);
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    px.extend_from_slice(&img.pixel(x, y).unwrap_or([0, 0, 0, 0]));
                }
            }
            let s = stats(&px);
            let ss = src_stats.get(k).cloned().unwrap_or_default();
            let (sw, sh) = szs[k.as_str()];
            let _ = writeln!(
                ct,
                "{k}\t{}\t{}\t{}\t{}\t{sw}\t{sh}\t{:.0}\t{:.0}\t{:.0}\t{:.3}\t{:.3}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}",
                r.x, r.y, r.w, r.h, s.mean[0], s.mean[1], s.mean[2], s.white, s.black, s.amin, s.amax, ss.mean[0], ss.mean[1], ss.mean[2]
            );
        }
    }
    std::fs::write(out.join(format!("{world_name}-atlas-cells.tsv")), ct).unwrap();
}
