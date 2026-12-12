// SPDX-License-Identifier: GPL-3.0-only
//! Local probe: the segment table of every BSSegmentedTriShape of an object block. segdump <file>
#![allow(missing_docs)]
use lodwright_nif::{Body, NifFile};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = NifFile::read(&std::fs::read(&a[1]).unwrap()).unwrap();
    for (i, b) in f.blocks.iter().enumerate() {
        let name = String::from_utf8_lossy(&f.header.block_types[b.type_index as usize]).into_owned();
        if let Body::Opaque(bytes) = &b.body {
            if name == "BSSegmentedTriShape" {
                // find the table from the end: count u32 then 9 bytes each; try counts 1..16
                for n in 1..=16usize {
                    let at = bytes.len().wrapping_sub(4 + n * 9);
                    if at < bytes.len() && u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize == n {
                        let segs: Vec<(u32, u32)> = (0..n).map(|k| {
                            let s = at + 4 + k * 9;
                            (u32::from_le_bytes(bytes[s + 1..s + 5].try_into().unwrap()), u32::from_le_bytes(bytes[s + 5..s + 9].try_into().unwrap()))
                        }).collect();
                        println!("{i} segments {n}: {:?}", segs);
                        break;
                    }
                }
            }
        }
        if let Body::TriShapeData(d) = &b.body {
            println!("{i} data verts {} tris {}", d.geometry.vertices.as_ref().map_or(0, Vec::len), d.triangles.as_ref().map_or(0, Vec::len));
        }
    }
}
