use lodwright_core::plugin::ReadOptions;
use lodwright_core::worldspace::{Inheritance, WorldIndex};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let names: Vec<String> = std::fs::read_to_string(&a[2]).unwrap().lines().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
    let l = lodwright_api::load::load_plugins_with(std::path::Path::new(&a[1]), &names, ReadOptions { land_layers: true, ..Default::default() }).unwrap();
    let idx = WorldIndex::new(&l.plugins).unwrap();
    let (x0, x1, y0, y1): (i32, i32, i32, i32) = (a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap());
    for (id, name) in idx.worlds() {
        if name != a[7] { continue; }
        let w = idx.build(&l.plugins, id, Inheritance::None).unwrap();
        for y in y0..y1 { for x in x0..x1 {
            if w.cell(x, y).is_none() { continue; }
            if let Some(ly) = w.layers(x, y) {
                let nb = ly.base.iter().filter(|b| b.is_some()).count();
                println!("{x} {y} {} {} {}", ly.colors.is_some() as u8, nb, ly.alpha.len());
            }
        } }
    }
}
