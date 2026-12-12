// SPDX-License-Identifier: GPL-3.0-only
//! Local measurement: triangles of far blocks near given points, their normals and the atlas colour under them.
use lodwright_nif::{Body, NifFile, read_object_shapes};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (root, radius) = (&a[1], a[2].parse::<f32>().unwrap());
    let points: Vec<(f32, f32)> = a[3].split(';').map(|p| { let (x, y) = p.split_once(',').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) }).collect();
    for block in &a[4..] {
        let file = NifFile::read(&std::fs::read(format!("{root}/{block}")).unwrap()).unwrap();
        let shapes = read_object_shapes(&file).unwrap();
        let datas: Vec<_> = file.blocks.iter().filter_map(|b| if let Body::TriShapeData(d) = &b.body { Some(d) } else { None }).collect();
        for (s, d) in shapes.iter().zip(&datas) {
            let g = &d.geometry;
            let (Some(n), Some(uv)) = (g.normals.as_ref(), g.uv_sets.first()) else { continue };
            assert_eq!(g.vertices.as_ref().unwrap().len(), s.vertices.len());
            let tex = s.texture.replace('\\', "/").to_lowercase(); let tex = tex.strip_prefix("data/").unwrap_or(&tex).to_owned();
            let img = lodwright_dds::decode(&std::fs::read(format!("{root}/{tex}")).or_else(|_| std::fs::read(format!("{root}/textures/{tex}"))).unwrap_or_else(|e| panic!("{tex}: {e}"))).unwrap().levels.into_iter().next().unwrap();
            let (w, h) = (img.width() as usize, img.height() as usize);
            let px = img.rgba();
            let mut groups = [(0f64, [0f64; 4], 0f64, 0u32, [1f32, 1.0, 0.0, 0.0]); 2];
            for t in &s.triangles {
                let v = t.map(|i| s.vertices[i as usize]);
                let c = [(v[0][0]+v[1][0]+v[2][0])/3.0 + s.origin[0], (v[0][1]+v[1][1]+v[2][1])/3.0 + s.origin[1]];
                if !points.iter().any(|p| (p.0-c[0]).abs() < radius && (p.1-c[1]).abs() < radius) { continue }
                let e1 = [v[1][0]-v[0][0], v[1][1]-v[0][1], v[1][2]-v[0][2]];
                let e2 = [v[2][0]-v[0][0], v[2][1]-v[0][1], v[2][2]-v[0][2]];
                let cr = [e1[1]*e2[2]-e1[2]*e2[1], e1[2]*e2[0]-e1[0]*e2[2], e1[0]*e2[1]-e1[1]*e2[0]];
                let area = (cr[0]*cr[0]+cr[1]*cr[1]+cr[2]*cr[2]).sqrt() as f64 / 2.0;
                if area <= 0.0 { continue }
                let nz: f32 = t.iter().map(|&i| { let q = n[i as usize]; q[2] }).sum::<f32>() / 3.0;
                let k = usize::from(nz <= 0.5);
                let u = t.map(|i| uv[i as usize]);
                let mut rgba = [0f64; 4];
                let steps = 6;
                let mut m = 0.0;
                for i in 0..=steps { for j in 0..=(steps - i) {
                    let (p, q) = (i as f32 / steps as f32, j as f32 / steps as f32);
                    let r = 1.0 - p - q;
                    let (x, y) = (u[0][0]*p + u[1][0]*q + u[2][0]*r, u[0][1]*p + u[1][1]*q + u[2][1]*r);
                    let (xi, yi) = (((x.rem_euclid(1.0) * w as f32) as usize).min(w-1), ((y.rem_euclid(1.0) * h as f32) as usize).min(h-1));
                    let o = (yi * w + xi) * 4;
                    for c in 0..4 { rgba[c] += f64::from(px[o + c]); }
                    m += 1.0;
                }}
                let gr = &mut groups[k];
                gr.0 += area; for c in 0..4 { gr.1[c] += rgba[c] / m * area; }
                gr.2 += f64::from(nz) * area; gr.3 += 1;
                for q in u { gr.4[0] = gr.4[0].min(q[0]); gr.4[1] = gr.4[1].min(q[1]); gr.4[2] = gr.4[2].max(q[0]); gr.4[3] = gr.4[3].max(q[1]); }
            }
            for (k, gr) in groups.iter().enumerate() {
                if gr.3 == 0 { continue }
                let c = gr.1.map(|x| x / gr.0);
                println!("{block} {} {}: tris {} area {:.0} rgb {:.0},{:.0},{:.0} luma {:.0} alpha {:.0} mean_nz {:.2} uv [{:.3},{:.3} .. {:.3},{:.3}]", tex.rsplit('/').next().unwrap(), if k==0 {"up"} else {"side"}, gr.3, gr.0, c[0],c[1],c[2], 0.299*c[0]+0.587*c[1]+0.114*c[2], c[3], gr.2/gr.0, gr.4[0],gr.4[1],gr.4[2],gr.4[3]);
            }
        }
    }
}
