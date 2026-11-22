use std::collections::BTreeMap;
use lodwright_core::plugin::ReadOptions;
use lodwright_core::texture::TextureResolver;
use lodwright_core::worldspace::{Inheritance, WorldIndex};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let names: Vec<String> = std::fs::read_to_string(&a[2]).unwrap().lines().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
    let l = lodwright_api::load::load_plugins_with(std::path::Path::new(&a[1]), &names, ReadOptions { land_layers: true, ..Default::default() }).unwrap();
    let idx = WorldIndex::new(&l.plugins).unwrap();
    let res = TextureResolver::from_load_order(&l.plugins).unwrap();
    let (x0, x1, y0, y1): (i32, i32, i32, i32) = (a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap());
    for (id, name) in idx.worlds() {
        if name != a[7] { continue; }
        let w = idx.build(&l.plugins, id, Inheritance::None).unwrap();
        let mut base: BTreeMap<Option<u32>, usize> = BTreeMap::new();
        let mut alpha: BTreeMap<u32, usize> = BTreeMap::new();
        let (mut nolayers, mut cells) = (0, 0);
        for y in y0..y1 { for x in x0..x1 {
            if w.cell(x, y).is_none() { continue; }
            cells += 1;
            match w.layers(x, y) { None => nolayers += 1, Some(ly) => {
                if ly.colors.is_none() { *alpha.entry(0xFFFF_FFFF).or_default() += 1; }
                for b in ly.base { *base.entry(b).or_default() += 1; }
                for al in &ly.alpha { *alpha.entry(al.texture).or_default() += 1; }
            } }
        } }
        if let Ok(pts) = std::env::var("PTS") { for pt in pts.split(';') { let v: Vec<f32> = pt.split(',').map(|x| x.parse().unwrap()).collect(); let (cx, cy) = ((v[0] / 4096.0).floor() as i32, (v[1] / 4096.0).floor() as i32); println!("PT {pt} height {:?} colours {:?} base {:?}", w.ground_height(v[0], v[1]), w.layers(cx, cy).map(|l| l.colors.is_some()), w.layers(cx, cy).map(|l| l.base)); } }
        println!("cells {cells} without layers {nolayers}");
        for (b, n) in &base { println!("base {:?} x{n} {:?}", b.map(|v| format!("{v:08X}")), b.and_then(|v| res.diffuse_path(v))); }
        for (b, n) in &alpha { println!("alpha {b:08X} x{n} {:?}", res.diffuse_path(*b)); }
    }
}
