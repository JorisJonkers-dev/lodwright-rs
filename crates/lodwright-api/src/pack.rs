// SPDX-License-Identifier: GPL-3.0-only
//! The packing step of a run: the generated files of the staging folder become one BSA archive, its stub plugin and
//! its empty `.override` marker.
//!
//! It runs last, in the staging folder, after every world is finished and before the manifest is written. The loose
//! files it packed are removed from staging only after the archive and the stub are written, and staging replaces
//! the output folder only when the whole run succeeds (`docs/interrupted-runs.md`): a run killed here leaves the
//! previous output untouched, and its staging folder is pruned or rebuilt by the next run.

use std::path::Path;

use lodwright_assets::pack::{self, PackError, PackSource, StreamError};
use lodwright_assets::stub::{PackedNames, stub_plugin};
use lodwright_contract::ManifestFile;

use crate::Error;

/// The base name of the archive, its stub plugin and its marker: `Lodwright LOD.bsa`, `.esp` and `.override`.
pub(crate) const ARCHIVE_BASE: &str = "Lodwright LOD";

/// Whether a manifest describes a packed output: it lists an archive in the output folder itself (a loose output
/// keeps every file in a folder below it).
pub(crate) fn is_packed(files: &[ManifestFile]) -> bool {
    files.iter().any(|f| {
        !f.path.contains('/')
            && Path::new(&f.path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("bsa"))
    })
}

/// Whether a file is stored compressed: an object or tree texture is (a performance choice from the guide that
/// `docs/spec/game-pickup.md` cites, not a format fact); terrain meshes and textures, object and tree block files
/// and the settings file are stored.
fn compress(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    Path::new(&lower)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dds"))
        && (lower.contains("/blocks/") || lower.contains("/trees/"))
}

fn failed(what: &str, detail: impl std::fmt::Display) -> Error {
    Error::new("output_failed", what).with_detail(detail.to_string())
}

fn pack_error(e: &PackError) -> Error {
    match e {
        PackError::ArchiveTooLarge { .. } | PackError::FileTooLarge { .. } => Error::new(
            "pack_too_large",
            "a generated LOD file does not fit an archive; generate without packing",
        )
        .with_detail(e.to_string()),
        _ => Error::new("pack_failed", "the generated files could not be packed")
            .with_detail(e.to_string()),
    }
}

/// The most bytes of files one archive takes. The format addresses 4 GiB (`MAX_ARCHIVE_SIZE`), but archives past 2 GiB
/// are known to fail in Fallout: New Vegas, whose loader reads sizes and offsets as signed 32-bit numbers. The budget
/// stays below 2 GiB by a margin for the archive's records and names, and it counts files at their full size, so a
/// compressed file always takes less than it was counted for.
pub(crate) const ARCHIVE_BUDGET: u64 = (2 << 30) - (64 << 20);

/// The name of the `n`th archive (from 0): `Lodwright LOD`, then `Lodwright LOD - 2`, `Lodwright LOD - 3` and so on.
/// The game opens every `Data\<plugin>*.bsa` of a plugin (`fnv-archive-loading`), so the one stub plugin loads them all.
pub(crate) fn archive_base(n: usize) -> String {
    if n == 0 {
        ARCHIVE_BASE.to_owned()
    } else {
        format!("{ARCHIVE_BASE} - {}", n + 1)
    }
}

/// Splits `sources` into runs, in order, that each fit [`ARCHIVE_BUDGET`]; a file larger than the budget gets an
/// archive of its own (the writer refuses it if it passes the format's own limits).
fn split(sources: Vec<PackSource>, budget: u64) -> Vec<Vec<PackSource>> {
    let mut parts: Vec<Vec<PackSource>> = Vec::new();
    let mut size = 0_u64;
    for source in sources {
        let len = source.len;
        match parts.last_mut() {
            Some(part) if size.saturating_add(len) <= budget => part.push(source),
            _ => {
                parts.push(vec![source]);
                size = 0;
            }
        }
        size = size.saturating_add(len);
    }
    parts
}

/// Pack `files` (paths relative to `stage`) into `<ARCHIVE_BASE>.bsa`, and `<ARCHIVE_BASE> - 2.bsa` and so on when they
/// do not fit one archive ([`ARCHIVE_BUDGET`]), with one stub plugin and an empty `.override` marker beside each
/// archive; remove the loose files and return the manifest entries of what was written. The marker is written for
/// every load order: without it the archive loses to an earlier archive that holds the same paths. The stub names
/// `master` (the first plugin of the load order) with the size of its file, because the game opens a plugin's archives
/// only when it has a master. `progress` gets the number of files read into the archives, so it reaches the total only
/// when every file is in. At most one file and its compressed copy are held in memory.
///
/// # Errors
/// `output_failed` when a file cannot be read, written or removed; `pack_too_large` when a file does not fit an
/// archive; `pack_failed` for any other refusal of the writer.
pub(crate) fn pack_staging(
    stage: &Path,
    files: &[ManifestFile],
    master: (&str, u64),
    progress: impl FnMut(u64, u64),
) -> Result<Vec<ManifestFile>, Error> {
    pack_staging_within(stage, files, master, ARCHIVE_BUDGET, progress)
}

/// [`pack_staging`] with the archive budget given, so a test can split small files.
pub(crate) fn pack_staging_within(
    stage: &Path,
    files: &[ManifestFile],
    master: (&str, u64),
    budget: u64,
    mut progress: impl FnMut(u64, u64),
) -> Result<Vec<ManifestFile>, Error> {
    let names = PackedNames::new(ARCHIVE_BASE).map_err(|e| failed("bad archive name", e))?;
    // worlds share the tree billboard textures, so the list can name one file several times: it is packed once
    let mut seen = std::collections::HashSet::with_capacity(files.len());
    let files: Vec<&ManifestFile> = files
        .iter()
        .filter(|f| seen.insert(f.path.to_ascii_lowercase()))
        .collect();
    let total = files.len() as u64;
    let mut sources = Vec::with_capacity(files.len());
    for file in &files {
        let len = std::fs::metadata(stage.join(&file.path))
            .map_err(|e| failed(&format!("cannot read {} to pack it", file.path), e))?
            .len();
        sources.push(PackSource {
            path: file.path.clone(),
            len,
            compress: compress(&file.path),
        });
    }
    let write = |name: &str, bytes: &[u8]| {
        lodwright_gen::write_output_file(stage, name, bytes)
            .map(|r| ManifestFile {
                path: r.path,
                bytes: r.bytes,
                digest: r.digest,
            })
            .map_err(|e| failed(&format!("cannot write {name}"), e))
    };
    let mut packed = Vec::new();
    let mut done = 0;
    for (n, part) in split(sources, budget).iter().enumerate() {
        let part_names =
            PackedNames::new(&archive_base(n)).map_err(|e| failed("bad archive name", e))?;
        packed.push(write_archive(
            stage,
            &part_names.archive,
            part,
            &mut |_| {
                done += 1;
                progress(done, total);
            },
        )?);
        // source: fnv-archive-loading
        packed.push(write(&part_names.marker, b"")?);
    }
    packed.insert(1, write(&names.plugin, &stub_plugin(master.0, master.1))?);
    // only now, with every archive on disk, do the loose files go
    for file in &files {
        std::fs::remove_file(stage.join(&file.path))
            .map_err(|e| failed(&format!("cannot remove {} after packing it", file.path), e))?;
    }
    remove_empty_folders(stage);
    Ok(packed)
}

/// Writes the archive `name` in `stage` from `sources`; `read_one` is told of every file read into it.
fn write_archive(
    stage: &Path,
    name: &str,
    sources: &[PackSource],
    read_one: &mut dyn FnMut(usize),
) -> Result<ManifestFile, Error> {
    // One file and its compressed copy are in memory at a time: compressed copies wait in a spool file beside the
    // archive until the index is written, the stored files are read again as their turn comes.
    let spool_path = stage.join(format!("{ARCHIVE_BASE}.spool"));
    let _ = std::fs::remove_file(&spool_path);
    let mut spool = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&spool_path)
        .map_err(|e| failed("cannot make the pack spool", e))?;
    let mut refused = None;
    let archive = lodwright_gen::write_output_stream(stage, name, |out| {
        let mut out = std::io::BufWriter::with_capacity(1 << 20, out);
        // the writer reads every file once, as its turn comes: the count of files read is the progress
        let mut read = |at: usize| {
            let data = std::fs::read(stage.join(&sources[at].path))?;
            read_one(at);
            Ok(data)
        };
        match pack::write_streamed(sources, &mut read, &mut spool, &mut out) {
            Ok(_) => std::io::Write::flush(&mut out),
            Err(e) => {
                let message = e.to_string();
                refused = Some(e);
                Err(std::io::Error::other(message))
            }
        }
    });
    drop(spool);
    let _ = std::fs::remove_file(&spool_path);
    match (archive, refused) {
        (_, Some(StreamError::Pack(e))) => Err(pack_error(&e)),
        (_, Some(e @ StreamError::Io { .. })) => Err(failed("cannot pack the generated files", e)),
        (Err(e), None) => Err(failed(&format!("cannot write {name}"), e)),
        (Ok(r), None) => Ok(ManifestFile {
            path: r.path,
            bytes: r.bytes,
            digest: r.digest,
        }),
    }
}

fn remove_empty_folders(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            remove_empty_folders(&entry.path());
            let _ = std::fs::remove_dir(entry.path()); // only succeeds when empty
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ARCHIVE_BASE, ARCHIVE_BUDGET, archive_base, compress, is_packed, pack_staging,
        pack_staging_within, split,
    };
    use lodwright_assets::pack::{MAX_ARCHIVE_SIZE, PackSource};
    use lodwright_contract::ManifestFile;
    use lodwright_testkit::{covers, ids};

    fn file(path: &str) -> ManifestFile {
        ManifestFile {
            path: path.into(),
            bytes: 1,
            digest: "sha256:x".into(),
        }
    }

    #[test]
    fn only_object_and_tree_textures_are_compressed() {
        covers(&[ids::generate::pack::PACK_COMPRESSION_CHOICE]);
        for (path, expected) in [
            ("textures/landscape/lod/w/diffuse/a.dds", false),
            ("meshes/landscape/lod/w/blocks/a.nif", false),
            ("textures/landscape/lod/w/blocks/a.dds", true),
            ("textures/landscape/lod/w/trees/a.dds", true),
            ("lodsettings/w.dlodsettings", false),
        ] {
            assert_eq!(compress(path), expected, "{path}");
        }
    }

    #[test]
    fn a_manifest_is_packed_when_it_lists_an_archive_at_the_root() {
        assert!(is_packed(&[
            file("Lodwright LOD.bsa"),
            file("Lodwright LOD.esp")
        ]));
        assert!(!is_packed(&[file("meshes/a.nif"), file("textures/a.dds")]));
        assert!(!is_packed(&[file("textures/inner.bsa")]));
    }

    fn source(path: &str, len: u64) -> PackSource {
        PackSource {
            path: path.into(),
            len,
            compress: false,
        }
    }

    #[test]
    fn the_budget_keeps_an_archive_under_two_gibibytes() {
        const { assert!(ARCHIVE_BUDGET < 1 << 31) };
        const { assert!(ARCHIVE_BUDGET < MAX_ARCHIVE_SIZE) };
        assert_eq!(archive_base(0), "Lodwright LOD");
        assert_eq!(archive_base(1), "Lodwright LOD - 2");
        assert_eq!(archive_base(2), "Lodwright LOD - 3");
    }

    #[test]
    fn files_are_split_in_order_into_archives_within_the_budget() {
        let lens = |parts: &[Vec<PackSource>]| -> Vec<Vec<u64>> {
            parts
                .iter()
                .map(|p| p.iter().map(|s| s.len).collect())
                .collect()
        };
        let parts = split(
            vec![
                source("a/1", 4),
                source("a/2", 5),
                source("a/3", 1),
                source("a/4", 7),
                source("a/5", 20),
            ],
            10,
        );
        assert_eq!(lens(&parts), [vec![4, 5, 1], vec![7], vec![20]]);
        assert_eq!(split(Vec::new(), 10).len(), 0);
        // the owner's run: 9.6 GB of LOD becomes five archives of under 2 GiB each
        let big: Vec<PackSource> = (0..9566)
            .map(|i| source(&format!("a/{i}"), 1_000_000))
            .collect();
        let parts = split(big, ARCHIVE_BUDGET);
        assert_eq!(parts.len(), 5);
        assert!(
            parts
                .iter()
                .all(|p| p.iter().map(|s| s.len).sum::<u64>() <= ARCHIVE_BUDGET)
        );
    }

    #[test]
    fn files_past_one_archive_go_into_more_archives_that_the_one_stub_loads() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("lodwright-pack-split-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("meshes/a")).unwrap();
        for name in ["x", "y", "z"] {
            std::fs::write(dir.join(format!("meshes/a/{name}.nif")), b"mesh").unwrap();
        }
        let files = vec![
            file("meshes/a/x.nif"),
            file("meshes/a/y.nif"),
            file("meshes/a/z.nif"),
        ];
        let mut seen = Vec::new();
        let packed = pack_staging_within(&dir, &files, ("Island.esm", 5), 8, |done, of| {
            seen.push((done, of));
        })
        .unwrap();
        assert_eq!(seen, [(1, 3), (2, 3), (3, 3)]);
        let names: Vec<&str> = packed.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            names,
            [
                "Lodwright LOD.bsa",
                "Lodwright LOD.esp",
                "Lodwright LOD.override",
                "Lodwright LOD - 2.bsa",
                "Lodwright LOD - 2.override"
            ]
        );
        assert!(is_packed(&packed));
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "Lodwright LOD - 2.bsa",
                "Lodwright LOD - 2.override",
                "Lodwright LOD.bsa",
                "Lodwright LOD.esp",
                "Lodwright LOD.override"
            ]
        );
        // the stub's name is the start of every archive's name: the game opens `Data\Lodwright LOD*.bsa` for it
        assert!(
            left.iter()
                .filter(|n| std::path::Path::new(n.as_str())
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("bsa")))
                .all(|n| n.starts_with("Lodwright LOD"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn packing_replaces_the_loose_files_with_the_archive_and_the_stub() {
        covers(&[ids::generate::pack::PACK_SWITCH]);
        let dir = std::env::temp_dir().join(format!("lodwright-pack-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("meshes/a")).unwrap();
        std::fs::write(dir.join("meshes/a/x.nif"), b"mesh").unwrap();
        std::fs::create_dir_all(dir.join("lodsettings")).unwrap();
        std::fs::write(dir.join("lodsettings/w.dlodsettings"), b"s").unwrap();
        let files = vec![file("meshes/a/x.nif"), file("lodsettings/w.dlodsettings")];
        let mut seen = Vec::new();
        let packed = pack_staging(&dir, &files, ("Island.esm", 5), |done, of| {
            seen.push((done, of));
        })
        .unwrap();
        assert_eq!(seen, [(1, 2), (2, 2)]);
        let names: Vec<&str> = packed.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            names,
            [
                format!("{ARCHIVE_BASE}.bsa"),
                format!("{ARCHIVE_BASE}.esp"),
                format!("{ARCHIVE_BASE}.override")
            ]
        );
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "Lodwright LOD.bsa",
                "Lodwright LOD.esp",
                "Lodwright LOD.override"
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Worlds share the tree billboard textures, so a run's list names such a file once per world.
    #[test]
    fn a_file_that_several_worlds_list_is_packed_once() {
        covers(&[ids::generate::pack::PACK_COMPRESSION_CHOICE]);
        let dir =
            std::env::temp_dir().join(format!("lodwright-pack-unit-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("textures/landscape/trees")).unwrap();
        std::fs::write(dir.join("textures/landscape/trees/shared.dds"), b"tree").unwrap();
        std::fs::create_dir_all(dir.join("meshes/a")).unwrap();
        std::fs::write(dir.join("meshes/a/x.nif"), b"mesh").unwrap();
        let shared = "textures/landscape/trees/shared.dds";
        let files = vec![file(shared), file("meshes/a/x.nif"), file(shared)];
        let mut seen = Vec::new();
        let packed = pack_staging(&dir, &files, ("Island.esm", 5), |done, of| {
            seen.push((done, of));
        })
        .unwrap();
        assert_eq!(packed.len(), 3);
        assert_eq!(seen, [(1, 2), (2, 2)]);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "Lodwright LOD.bsa",
                "Lodwright LOD.esp",
                "Lodwright LOD.override"
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_fails_mid_pack_leaves_no_spool_no_temp_file_and_no_full_progress() {
        covers(&[ids::generate::pack::PACK_FAILURE_IS_SAFE]);
        let dir =
            std::env::temp_dir().join(format!("lodwright-pack-unit-mid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("meshes/a")).unwrap();
        std::fs::write(dir.join("meshes/a/x.nif"), b"mesh").unwrap();
        // a folder where a file is listed: its size can be read, its bytes cannot
        std::fs::create_dir_all(dir.join("meshes/a/y.nif")).unwrap();
        let files = vec![file("meshes/a/x.nif"), file("meshes/a/y.nif")];
        let mut seen = Vec::new();
        let err = pack_staging(&dir, &files, ("Island.esm", 5), |done, of| {
            seen.push((done, of));
        })
        .unwrap_err();
        assert_eq!(err.code, "output_failed", "{err:?}");
        assert!(seen.iter().all(|&(done, of)| done < of), "{seen:?}");
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["meshes"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unreadable_file_fails_before_anything_is_written() {
        covers(&[ids::generate::pack::PACK_FAILURE_IS_SAFE]);
        let dir =
            std::env::temp_dir().join(format!("lodwright-pack-unit-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let err = pack_staging(
            &dir,
            &[file("meshes/gone.nif")],
            ("Island.esm", 5),
            |_, _| {},
        )
        .unwrap_err();
        assert_eq!(err.code, "output_failed");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
