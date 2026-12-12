// throwaway probe, not committed
use lodwright_core::worldspace::Worldspace;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::path::Path::new(&a[1]);
    let names: Vec<String> = a[2].split(',').map(str::to_owned).collect();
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
    let w = worlds.iter().find(|w| w.name() == "WastelandNV").unwrap();
    let inst = lodwright_core::objects::visible_instances(&loaded.plugins, w.form_id()).unwrap();
    for i in inst {
        println!(
            "{:08x} base={:08x} {} rp={} bp={} {:?} part={} {:.0} {:.0} {:.0} hp={} sc={:.3} rot={:.2},{:.2},{:.2}",
            i.reference,
            i.base,
            i.model,
            loaded.plugins[i.reference_plugin].0,
            loaded.plugins[i.base_plugin].0,
            std::str::from_utf8(&i.signature).unwrap_or("?"),
            i.part,
            i.placement.pos[0],
            i.placement.pos[1],
            i.placement.pos[2],
            i.high_priority,
            i.placement.scale,
            i.placement.rot[0],
            i.placement.rot[1],
            i.placement.rot[2]
        );
    }
}
