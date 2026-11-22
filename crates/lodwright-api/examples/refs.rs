use lodwright_core::plugin::ReadOptions;
use lodwright_core::worldspace::WorldIndex;
use std::collections::HashMap;
fn master_table(
    pl: &[(String, lodwright_core::plugin::Plugin)],
    p: &lodwright_core::plugin::Plugin,
) -> Result<Vec<u32>, ()> {
    Ok(p.masters
        .iter()
        .map(|m| {
            pl.iter()
                .position(|(n, _)| n.eq_ignore_ascii_case(m))
                .unwrap() as u32
        })
        .collect())
}
fn absolute(f: u32, t: &[u32], own: u32) -> u32 {
    let i = (f >> 24) as usize;
    (t.get(i).copied().unwrap_or(own) << 24) | (f & 0xffffff)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::path::PathBuf::from(&a[1]);
    let pat = a[2].to_lowercase();
    let names: Vec<String> = std::fs::read_to_string(&a[3])
        .unwrap()
        .lines()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let l = lodwright_api::load::load_plugins_with(
        &data,
        &names,
        ReadOptions {
            objects: true,
            ..Default::default()
        },
    )
    .unwrap();
    let idx = WorldIndex::new(&l.plugins).unwrap();
    // raw ref info
    let mut raw: HashMap<u32, (u32, bool, u32, usize)> = HashMap::new();
    for (i, (_, p)) in l.plugins.iter().enumerate() {
        let t = master_table(&l.plugins, p).unwrap();
        for w in &p.worlds {
            let wid = absolute(w.form_id, &t, i as u32);
            for r in &w.refs {
                raw.insert(
                    absolute(r.form_id, &t, i as u32),
                    (r.flags, r.enable_parent, wid, i),
                );
            }
        }
    }
    if let Ok(b) = std::env::var("BOX") {
        let v: Vec<f32> = b.split(',').map(|x| x.parse().unwrap()).collect();
        for (i, (_, p)) in l.plugins.iter().enumerate() {
            let t = master_table(&l.plugins, p).unwrap();
            for w in &p.worlds {
                for r in &w.refs {
                    let q = r.placement.pos;
                    if q[0] > v[0] && q[0] < v[1] && q[1] > v[2] && q[1] < v[3] {
                        println!("RAW plug={} world={:08X} ref={:08X} base={:08X} flags={:08X} pos=({:.0},{:.0},{:.0}) cell={:?} ep={}", i, absolute(w.form_id, &t, i as u32), absolute(r.form_id, &t, i as u32), absolute(r.base, &t, i as u32), r.flags, q[0], q[1], q[2], r.cell, r.enable_parent);
                    }
                }
            }
        }
        return;
    }
    for (wid, wname) in idx.worlds() {
        let inst = lodwright_core::objects::visible_instances(&l.plugins, wid).unwrap();
        for x in inst
            .iter()
            .filter(|x| x.model.to_lowercase().contains(&pat))
        {
            let r = raw.get(&x.reference);
            println!(
                "{wname} ref={:08X} base={:08X} {} pos=({:.0},{:.0},{:.0}) rot=({:.2},{:.2},{:.2}) s={:.2} cell={:?} rawflags={:?} plug={} basep={}",
                x.reference,
                x.base,
                x.model,
                x.placement.pos[0],
                x.placement.pos[1],
                x.placement.pos[2],
                x.placement.rot[0],
                x.placement.rot[1],
                x.placement.rot[2],
                x.placement.scale,
                x.cell,
                r,
                x.reference_plugin,
                x.base_plugin
            );
        }
    }
}
