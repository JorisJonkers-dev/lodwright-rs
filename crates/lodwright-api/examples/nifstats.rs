// SPDX-License-Identifier: GPL-3.0-only
//! Local measurement: every block of a model, with the vertex colours of its geometry and any texture path.
use lodwright_nif::{Body, NifFile};
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let f = NifFile::read_ignoring_trailing_bytes(&b).unwrap();
    for (i, x) in f.blocks.iter().enumerate() {
        let g = match &x.body { Body::TriStripsData(d) => Some(&d.geometry), Body::TriShapeData(d) => Some(&d.geometry), _ => None };
        if let Some(g) = g {
            let v = g.vertices.as_ref().map_or(0, Vec::len);
            let c = g.vertex_colors.as_ref().map(|c| { let n = c.len() as f32; let mut m = [0f32; 4]; let mut lo = 9f32; let mut hi = 0f32; for p in c { for k in 0..4 { m[k] += p[k] / n; } let l = 0.299*p[0]+0.587*p[1]+0.114*p[2]; lo = lo.min(l); hi = hi.max(l); } (m, lo, hi) });
            println!("{i} geometry verts {v} normals {} colours {:?}", g.normals.is_some(), c);
        } else if let Body::TriStrips(s) | Body::TriShape(s) = &x.body {
            let tex = f.blocks.get(s.shader_property as usize).and_then(|p| if let Body::Opaque(o) = &p.body { Some(o) } else { None }).and_then(|o| {
                (0..o.len().saturating_sub(4)).find_map(|at| { let r = i32::from_le_bytes(o[at..at+4].try_into().ok()?); let q = f.blocks.get(usize::try_from(r).ok()?)?; if let Body::Opaque(ts) = &q.body { let l = u32::from_le_bytes(ts.get(4..8)?.try_into().ok()?) as usize; let name = ts.get(8..8+l)?; if name.to_ascii_lowercase().starts_with(b"textures") { return Some(String::from_utf8_lossy(name).into_owned()); } } None })
            });
            println!("{i} shape data {} shader {} alpha {} texture {:?}", s.data, s.shader_property, s.alpha_property, tex);
        } else if let Body::MaterialProperty(m) = &x.body { println!("{i} material {m:?}"); }
        else if let Body::Opaque(o) = &x.body {
            let s: String = o.iter().map(|&c| if (32..127).contains(&c) { c as char } else { ' ' }).collect();
            let t: Vec<&str> = s.split(' ').filter(|w| w.to_lowercase().ends_with(".dds") && !w.to_lowercase().contains("_n.dds") && !w.to_lowercase().contains("_m.dds")).collect();
            if !t.is_empty() { println!("{i} textures {t:?}"); }
        }
    }
}
