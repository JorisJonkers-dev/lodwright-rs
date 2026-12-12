//! throwaway probe
use lodwright_core::worldspace::Worldspace;
use lodwright_gen::Assets;
use std::collections::BTreeMap;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let names: Vec<String> = a[2].split(',').map(str::to_owned).collect();
    let data = std::path::Path::new(&a[1]);
    let loaded = lodwright_api::load::load_plugins_with(data, &names, lodwright_core::plugin::ReadOptions { objects: true, ..Default::default() }).unwrap();
    let worlds = Worldspace::from_load_order(&loaded.plugins).unwrap();
    let w = worlds.iter().find(|w| w.name() == a[3]).unwrap();
    let inst = lodwright_core::objects::visible_instances(&loaded.plugins, w.form_id()).unwrap();
    let assets = lodwright_gen::FolderAssets::open(data, &names).unwrap();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for i in &inst { *count.entry(i.model.clone()).or_default() += 1; }
    let (mut n_uv, mut n_alpha, mut refs_uv, mut refs_alpha, mut total) = (0, 0, 0, 0, 0);
    for (m, c) in &count {
        let m2 = m.to_lowercase().replace('\\', "/");
        let stem = m2.strip_prefix("meshes/").unwrap_or(&m2).trim_end_matches(".nif").to_owned();
        let path = format!("meshes/{stem}_lod.nif");
        let Some(b) = assets.read(&path) else { continue };
        let Ok(parts) = lodwright_gen::parse_lod_model(&b) else { continue };
        total += c;
        let mut uv = 0.0_f32; let mut alpha = false;
        for p in &parts { for v in &p.uv { uv = uv.max(v[0].abs().max(v[1].abs())); if v[0] < -0.001 || v[1] < -0.001 { uv = uv.max(2.0); } } alpha |= p.alpha; }
        if uv > 1.01 { n_uv += 1; refs_uv += c; println!("UV  {c:5} {m} max {uv:.1} diffuse {:?}", parts.iter().filter_map(|p| p.diffuse.clone()).next()); }
        if alpha { n_alpha += 1; refs_alpha += c; println!("ALPHA {c:5} {m} diffuse {:?}", parts.iter().filter_map(|p| p.diffuse.clone()).next()); }
    }
    println!("models with LOD instances {total}; uv>1: {n_uv} models {refs_uv} refs; alpha: {n_alpha} models {refs_alpha} refs");
}
