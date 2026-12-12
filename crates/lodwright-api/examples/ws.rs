//! throwaway probe
use lodwright_core::worldspace::Worldspace;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let names: Vec<String> = a[2].split(',').map(str::to_owned).collect();
    let loaded = lodwright_api::load::load_plugins(std::path::Path::new(&a[1]), &names).unwrap();
    for w in Worldspace::from_load_order(&loaded.plugins).unwrap() {
        if let Some(only) = a.get(3) { if w.name() != only { continue; } }
        println!("{} cells={} has_terrain={} anchor={:?} declared={:?} data_bounds={:?} extent={:?}",
            w.name(), w.cell_count(), w.has_terrain_lod(), w.grid_anchor(), w.declared_bounds(), w.bounds().map(|b| (b.min_x,b.min_y,b.max_x,b.max_y)), w.lod_extent());
    }
}
