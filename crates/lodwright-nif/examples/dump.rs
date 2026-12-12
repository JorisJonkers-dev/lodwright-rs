use lodwright_nif::{Body, NifFile};
fn main() {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap();
        let f = NifFile::read(&bytes).unwrap();
        let mut idx = 0;
        for b in &f.blocks {
            if let Body::TriShapeData(d) = &b.body {
                if let Some(v) = &d.geometry.vertices {
                    let name = path.rsplit('/').next().unwrap();
                    let mut s = format!("{}\t{}\t{}", name, idx, v.len());
                    for p in v { s.push_str(&format!("\t{} {} {}", p[0], p[1], p[2])); }
                    println!("{s}");
                    idx += 1;
                }
            }
        }
    }
}
