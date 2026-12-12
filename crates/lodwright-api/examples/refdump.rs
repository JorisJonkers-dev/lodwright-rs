// SPDX-License-Identifier: GPL-3.0-only
// Throwaway measurement probe (never committed): every reference of a world with its model, the reason generation
// leaves it out (or "taken"), placement, and its base's object bounds; then the expanded visible instances.
use lodwright_core::worldspace::Worldspace;
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::path::Path::new(&a[1]);
    let names: Vec<String> = std::fs::read_to_string(&a[2])
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let world = &a[3];
    let loaded = lodwright_api::load::load_plugins_with(
        data,
        &names,
        lodwright_core::plugin::ReadOptions {
            objects: true,
            ..Default::default()
        },
    )
    .unwrap();
    let worlds = Worldspace::from_load_order(&loaded.plugins).unwrap();
    let w = worlds.iter().find(|w| w.name() == world).unwrap();
    let bounds = lodwright_core::objects::base_bounds(&loaded.plugins).unwrap();
    let out = std::io::stdout();
    let mut o = out.lock();
    let b = |base: u32| {
        bounds
            .get(&base)
            .map_or_else(|| "-".to_owned(), |v| format!("{},{},{},{},{},{}", v[0], v[1], v[2], v[3], v[4], v[5]))
    };
    for c in lodwright_core::objects::references_with_model(&loaded.plugins, w.form_id()).unwrap() {
        let i = &c.instance;
        writeln!(
            o,
            "C\t{:08X}\t{:08X}\t{}\t{}\t{:.0},{:.0},{:.0}\t{:.4},{:.4},{:.4}\t{:.3}\t{}\t{}\t{}",
            i.reference,
            i.base,
            i.model,
            c.left_out_because().unwrap_or("taken"),
            i.placement.pos[0],
            i.placement.pos[1],
            i.placement.pos[2],
            i.placement.rot[0],
            i.placement.rot[1],
            i.placement.rot[2],
            i.placement.scale,
            b(i.base),
            loaded.plugins[i.reference_plugin].0,
            std::str::from_utf8(&i.signature).unwrap_or("?"),
        )
        .unwrap();
    }
    for i in lodwright_core::objects::visible_instances(&loaded.plugins, w.form_id()).unwrap() {
        writeln!(
            o,
            "V\t{:08X}\t{:08X}\t{}\tpart={}\t{:.0},{:.0},{:.0}\t{:.4},{:.4},{:.4}\t{:.3}\t{}\t{}\thp={}",
            i.reference,
            i.base,
            i.model,
            i.part,
            i.placement.pos[0],
            i.placement.pos[1],
            i.placement.pos[2],
            i.placement.rot[0],
            i.placement.rot[1],
            i.placement.rot[2],
            i.placement.scale,
            b(i.base),
            loaded.plugins[i.reference_plugin].0,
            i.high_priority,
        )
        .unwrap();
    }
}
