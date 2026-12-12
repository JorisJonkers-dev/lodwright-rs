use lodwright_dds::decode_image;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    // corr <fileA> <fileB>: per channel Pearson correlation, means
    let ia = decode_image(&std::fs::read(&a[1]).unwrap()).unwrap();
    let ib = decode_image(&std::fs::read(&a[2]).unwrap()).unwrap();
    if ia.width() != ib.width() || ia.height() != ib.height() { println!("size mismatch {}x{} vs {}x{}", ia.width(), ia.height(), ib.width(), ib.height()); return; }
    let (pa, pb) = (ia.rgba(), ib.rgba());
    let n = (pa.len() / 4) as f64;
    let mut out = String::new();
    for c in 0..3 {
        let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0f64, 0f64, 0f64, 0f64, 0f64);
        for i in 0..pa.len() / 4 {
            let (x, y) = (pa[i * 4 + c] as f64, pb[i * 4 + c] as f64);
            sa += x; sb += y; saa += x * x; sbb += y * y; sab += x * y;
        }
        let (ma, mb) = (sa / n, sb / n);
        let (va, vb) = (saa / n - ma * ma, sbb / n - mb * mb);
        let r = if va > 0. && vb > 0. { (sab / n - ma * mb) / (va.sqrt() * vb.sqrt()) } else { f64::NAN };
        out += &format!(" c{} r={:.3} mean {:.1}/{:.1}", c, r, ma, mb);
    }
    println!("{}x{}{}", ia.width(), ia.height(), out);
}
