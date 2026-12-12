// SPDX-License-Identifier: GPL-3.0-only
//! Local probe: print the material blocks and the shader property bytes of a NIF. nifdump <file>
#![allow(missing_docs)]
use lodwright_nif::{Body, NifFile};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = NifFile::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    for (i, b) in f.blocks.iter().enumerate() {
        match &b.body {
            Body::MaterialProperty(m) => println!("{i} material spec {:?} emis {:?} gloss {} alpha {} emult {}", m.specular, m.emissive, m.glossiness, m.alpha, m.emissive_mult),
            Body::Opaque(bytes) => println!("{i} {} {:02x?}", String::from_utf8_lossy(&f.header.block_types[b.type_index as usize]), &bytes[..bytes.len().min(48)]),
            other => println!("{i} {:?}", std::mem::discriminant(other)),
        }
    }
}
