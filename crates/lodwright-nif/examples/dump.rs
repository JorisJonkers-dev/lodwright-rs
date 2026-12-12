use lodwright_nif::{Body, NifFile};
fn main() {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap();
        let nif = match NifFile::read(&bytes) { Ok(n) => n, Err(e) => { println!("{path}\tERR {e}"); continue; } };
        let types: Vec<String> = nif.blocks.iter().map(|b| String::from_utf8_lossy(&nif.header.block_types[b.type_index as usize]).into_owned()).collect();
        let uv2 = nif.header.bethesda.as_ref().map_or(0, |b| b.0);
        let mut line = format!("{path}\t{}\t{uv2}\t{}\t{}", nif.header.user_version, types.join(","), nif.roots.len());
        for b in &nif.blocks {
            if let Body::TriShapeData(d) = &b.body {
                let g = &d.geometry;
                let v = g.vertices.as_deref().unwrap_or(&[]);
                let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for p in v { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); }
                line += &format!("\tD[v{} t{} uv{} n{} c{} kf{} x{}..{} y{}..{}]", v.len(), d.num_triangles, g.uv_sets.len(), g.normals.is_some() as u8, g.vertex_colors.is_some() as u8, g.keep_flags, x0, x1, y0, y1);
                // skirts
                let size = x1.max(y1);
                let on_border = |p: &[f32;3]| p[0] == 0.0 || p[1] == 0.0 || p[0] == size || p[1] == size;
                let (mut border, mut with) = (0, 0);
                for p in v.iter().filter(|p| p[2] != -14098.0 && on_border(p)) {
                    border += 1;
                    if v.iter().any(|q| q[0] == p[0] && q[1] == p[1] && q[2] == -14098.0) { with += 1; }
                }
                line += &format!("B[{border},{with}]");
            }
        }
        let root = &nif.blocks[0];
        match &root.body {
            Body::Node(n) => line += &format!("\tROOT node t{:?}", n.av.translation),
            Body::Opaque(b) => line += &format!("\tROOT opaque {} t[{},{},{}]", b.len(), f32::from_le_bytes(b[16..20].try_into().unwrap()), f32::from_le_bytes(b[20..24].try_into().unwrap()), f32::from_le_bytes(b[24..28].try_into().unwrap())),
            _ => line += "\tROOT other",
        }
        for (i, b) in nif.blocks.iter().enumerate() {
            let name = &types[i];
            if name == "BSShaderTextureSet" || name == "NiAdditionalGeometryData" {
                if let Body::Opaque(bytes) = &b.body {
                    if name == "BSShaderTextureSet" {
                        let text: String = bytes.iter().map(|c| if c.is_ascii_graphic() || *c == b' ' { *c as char } else { '|' }).collect();
                        line += &format!("\t{name}:{}", text);
                    } else { line += &format!("\tAD:{}", bytes.len()); }
                }
            }
            if let Body::TriShapeData(d) = &b.body {
                if i == 4 {
                    let g = &d.geometry; let v = g.vertices.as_deref().unwrap_or(&[]);
                    let size = v.iter().fold(0f32, |m, p| m.max(p[0]).max(p[1]));
                    let mut dev = 0f32;
                    if let Some(uv) = g.uv_sets.first() { for (p, t) in v.iter().zip(uv) { dev = dev.max((t[0] - (1.0 - p[0] / size)).abs()).max((t[1] - p[1] / size).abs()); } }
                    line += &format!("\tUVDEV {dev}");
                }
            }
        }
        println!("{line}");
    }
}
