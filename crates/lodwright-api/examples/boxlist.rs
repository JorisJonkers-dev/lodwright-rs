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
    let v: Vec<f32> = std::env::var("BOX").unwrap().split(',').map(|x| x.parse().unwrap()).collect();
    let mut bases: HashMap<u32, (String, String, u32)> = HashMap::new();
    for (i, (_, p)) in l.plugins.iter().enumerate() {
        let t = master_table(&l.plugins, p).unwrap();
        for b in &p.objects {
            bases.insert(
                absolute(b.form_id, &t, i as u32),
                (
                    String::from_utf8_lossy(&b.signature).to_string(),
                    format!("{} | {}", b.editor_id.clone().unwrap_or_default(), b.model.clone().unwrap_or_default()),
                    b.flags,
                ),
            );
        }
    }
    let mut sel: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for (wid, _) in idx.worlds() {
        for x in lodwright_core::objects::visible_instances(&l.plugins, wid).unwrap() {
            sel.insert(x.reference);
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (i, (_, p)) in l.plugins.iter().enumerate() {
        let t = master_table(&l.plugins, p).unwrap();
        for w in &p.worlds {
            for r in &w.refs {
                let q = r.placement.pos;
                if q[0] > v[0] && q[0] < v[1] && q[1] > v[2] && q[1] < v[3] {
                    let id = absolute(r.form_id, &t, i as u32);
                    if !seen.insert(id) { continue; }
                    let base = absolute(r.base, &t, i as u32);
                    let b = bases.get(&base);
                    println!("{} w={:08X} sel={} ref={:08X} refplug={} base={:08X} {} bflags={:08X} rflags={:08X} pos=({:.0},{:.0},{:.0})",
                        a[2], absolute(w.form_id, &t, i as u32), sel.contains(&id), id, names[i], base,
                        b.map(|b| format!("{} {}", b.0, b.1)).unwrap_or("NOBASE".into()),
                        b.map(|b| b.2).unwrap_or(0), r.flags, q[0], q[1], q[2]);
                }
            }
        }
    }
}
