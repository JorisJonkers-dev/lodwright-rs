// SPDX-License-Identifier: GPL-3.0-only
//! Local probe: copy one asset (loose or from an archive) of a data folder to a file. readasset <data> <load-order> <path> <out>
#![allow(missing_docs)]
use lodwright_gen::{Assets, FolderAssets};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let names = lodwright_api::load::parse_load_order(&std::fs::read_to_string(&a[2]).unwrap());
    let fa = FolderAssets::open(std::path::Path::new(&a[1]), &names).unwrap();
    println!("{:?}", fa.winner(&a[3]));
    std::fs::write(&a[4], fa.read(&a[3]).expect("no such asset")).unwrap();
}
