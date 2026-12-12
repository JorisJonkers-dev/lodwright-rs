fn main() {
    for p in std::env::args().skip(1) {
        let img = lodwright_dds::decode(&std::fs::read(&p).unwrap()).unwrap().levels.into_iter().next().unwrap();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let px = img.rgba();
        let (mut s, mut q, mut g) = ([0f64; 3], [0f64; 3], [0f64; 3]);
        for y in 0..h { for x in 0..w { for k in 0..3 {
            let v = f64::from(px[(y * w + x) * 4 + k]); s[k] += v; q[k] += v * v;
            if x + 1 < w { g[k] += (v - f64::from(px[(y * w + x + 1) * 4 + k])).abs(); }
        } } }
        let n = (w * h) as f64;
        println!("{p}\n  {w}x{h} mean {:.1} {:.1} {:.1} sd {:.1} {:.1} {:.1} neighbour diff {:.2} {:.2} {:.2}", s[0]/n, s[1]/n, s[2]/n, (q[0]/n-(s[0]/n).powi(2)).sqrt(), (q[1]/n-(s[1]/n).powi(2)).sqrt(), (q[2]/n-(s[2]/n).powi(2)).sqrt(), g[0]/n, g[1]/n, g[2]/n);
    }
}
