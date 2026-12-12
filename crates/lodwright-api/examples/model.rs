// throwaway probe
fn main() {
    for p in std::env::args().skip(1) {
        let b = std::fs::read(&p).unwrap();
        let parts = lodwright_gen::parse_lod_model(&b).unwrap();
        for (k, part) in parts.iter().enumerate() {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in &part.vertices {
                for i in 0..3 {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
            let (mut ul, mut uh) = ([f32::MAX; 2], [f32::MIN; 2]);
            for v in &part.uv {
                for i in 0..2 {
                    ul[i] = ul[i].min(v[i]);
                    uh[i] = uh[i].max(v[i]);
                }
            }
            // winding vs normals when present, and geometric outwardness (sign of triangle normal . (centroid - bbox centre))
            let c = [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ];
            let mut out = 0;
            let mut inn = 0;
            for t in &part.triangles {
                let a = part.vertices[t[0] as usize];
                let b = part.vertices[t[1] as usize];
                let d = part.vertices[t[2] as usize];
                let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let e2 = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
                let n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let m = [
                    (a[0] + b[0] + d[0]) / 3.0 - c[0],
                    (a[1] + b[1] + d[1]) / 3.0 - c[1],
                    (a[2] + b[2] + d[2]) / 3.0 - c[2],
                ];
                if n[0] * m[0] + n[1] * m[1] + n[2] * m[2] > 0.0 {
                    out += 1
                } else {
                    inn += 1
                }
            }
            println!(
                "{p} part {k}: verts {} tris {} offset {:?} bbox {:?}..{:?} uv {:?}..{:?} normals {} outward {out} inward {inn} diffuse {:?} alpha {}",
                part.vertices.len(),
                part.triangles.len(),
                part.offset,
                lo,
                hi,
                ul,
                uh,
                part.normals.is_some(),
                part.diffuse,
                part.alpha
            );
        }
    }
}
