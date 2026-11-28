// SPDX-License-Identifier: GPL-3.0-only
//! Plan v1: what `lodwright plan --json` prints.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The tool that produced a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ToolInfo {
    /// Always `lodwright`.
    pub name: String,
    /// The tool version (`SemVer`, see `VERSIONING.md`).
    pub version: String,
}

impl ToolInfo {
    /// This tool at `version`.
    #[must_use]
    pub fn new(version: &str) -> Self {
        Self {
            name: crate::TOOL_NAME.to_owned(),
            version: version.to_owned(),
        }
    }
}

/// What `generate` can do today: the kinds of files it writes, then how it runs (worlds, scheduling, memory and
/// determinism). The run flags are optional keys: a document without them reads them as false.
#[allow(clippy::struct_excessive_bools)] // one flag per capability is the contract
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Capabilities {
    /// Writes terrain meshes (`.nif`).
    pub terrain_mesh: bool,
    /// Writes terrain textures.
    pub terrain_texture: bool,
    /// Writes the LOD settings file.
    pub settings: bool,
    /// Writes object LOD (`.nif` blocks and the atlas).
    pub object_lod: bool,
    /// Writes tree LOD.
    pub tree_lod: bool,
    /// A request that names no world builds every world of the load order, one world at a time.
    #[serde(default)]
    pub all_worlds: bool,
    /// The output bytes do not depend on the number of worker threads (`limits.threads`). Terrain blocks are the only
    /// work spread over threads; `lodwright-gen`'s `the_thread_count_does_not_change_a_single_byte` shows it for them,
    /// and object and tree LOD are built on one thread per world.
    #[serde(default)]
    pub thread_count_independent: bool,
    /// `limits.memory_mib` refuses, before anything is written, a run whose plugins suggest it needs more.
    #[serde(default)]
    pub memory_budget_preflight: bool,
    /// `limits.memory_mib` is also held while the run goes on: each world's terrain step gets as many workers as
    /// the budget leaves room for (same bytes). Measured on Linux, best effort elsewhere.
    #[serde(default)]
    pub memory_budget_held: bool,
    /// The result reports the run's peak resident size (`peak_memory_mib`); measured on Linux only.
    #[serde(default)]
    pub peak_memory_reported: bool,
    /// A cancelled run leaves a manifest of its finished blocks, and the next run with the same request keeps them
    /// (`lodwright-api`'s `a_cancel_after_the_first_block_leaves_a_manifest_the_next_call_resumes_from`).
    #[serde(default)]
    pub resume_after_cancel: bool,
    /// A killed run (no cancel, for example the process ended) resumes to the bytes of an uninterrupted run.
    #[serde(default)]
    pub resume_after_kill: bool,
}

impl Capabilities {
    /// This build: terrain meshes, terrain textures, the settings file, object LOD and tree LOD are written; every
    /// world is built when none is named; the bytes do not depend on the thread count; the memory budget is
    /// held while running; peak memory is reported on Linux; a cancelled run and a killed run both resume from the
    /// staging folder.
    #[must_use]
    pub fn current() -> Self {
        Self {
            terrain_mesh: true,
            terrain_texture: true,
            settings: true,
            object_lod: true,
            tree_lod: true,
            all_worlds: true,
            thread_count_independent: true,
            memory_budget_preflight: true,
            memory_budget_held: true,
            peak_memory_reported: cfg!(target_os = "linux"),
            resume_after_cancel: true,
            resume_after_kill: true,
        }
    }

    /// The names of the file kinds `generate` does not write, in a fixed order. The run flags are not listed: they
    /// say how a run behaves, not what it can produce.
    #[must_use]
    pub fn missing(&self) -> Vec<String> {
        [
            ("terrain_mesh", self.terrain_mesh),
            ("terrain_texture", self.terrain_texture),
            ("settings", self.settings),
            ("object_lod", self.object_lod),
            ("tree_lod", self.tree_lod),
        ]
        .into_iter()
        .filter(|(_, present)| !present)
        .map(|(name, _)| name.to_owned())
        .collect()
    }
}

/// Inclusive cell bounds of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bounds {
    /// Smallest cell x.
    pub west: i32,
    /// Smallest cell y.
    pub south: i32,
    /// Largest cell x.
    pub east: i32,
    /// Largest cell y.
    pub north: i32,
}

/// Totals of one level of one world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LevelPlan {
    /// Cells per block edge.
    pub level: u32,
    /// Blocks at this level.
    pub blocks: u64,
    /// Vertices over all blocks.
    pub vertices: u64,
    /// Triangles over all blocks.
    pub triangles: u64,
    /// Largest height error over all blocks, in world units.
    pub max_error: f64,
}

/// One planned block: present only with `--blocks`. Names are relative to the output folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlannedBlock {
    /// Cells per block edge.
    pub level: u32,
    /// Cell x of the south-west cell.
    pub x: i32,
    /// Cell y of the south-west cell.
    pub y: i32,
    /// Sampling step in cells.
    pub step: u64,
    /// Vertices of the block mesh.
    pub vertices: u64,
    /// Triangles of the block mesh.
    pub triangles: u64,
    /// Height error of the block, in world units.
    pub max_error: f64,
    /// Relative path of the mesh file.
    pub mesh: String,
    /// Relative path of the diffuse texture.
    pub diffuse: String,
    /// Relative path of the normal texture.
    pub normal: String,
    /// Width and height of the diffuse texture.
    pub texture_size: [u32; 2],
    /// Mip levels of the textures.
    pub mips: u32,
}

/// What one planned block costs to write: the numbers of the plan that decide its size and its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockCost {
    /// Vertices of the block mesh.
    pub vertices: u64,
    /// Triangles of the block mesh.
    pub triangles: u64,
    /// Edge of the diffuse map in pixels.
    pub diffuse_size: u32,
    /// Edge of the normal map in pixels.
    pub normal_size: u32,
}

/// Bytes a vertex takes in a block's mesh file: position, normal, UV, colour and tangent space, rounded up.
pub const MESH_BYTES_PER_VERTEX: u64 = 64;
/// Bytes a triangle takes in a block's mesh file: three 16-bit indices.
pub const MESH_BYTES_PER_TRIANGLE: u64 = 6;
/// Bytes a block's mesh file takes besides its vertices and triangles: the file's header, strings and blocks.
pub const MESH_BYTES_FIXED: u64 = 2_048;
/// Bytes of a `DDS` file's header.
pub const DDS_HEADER_BYTES: u64 = 128;
/// CPU seconds to plan one thousand vertices of a block (the terrain planner's work).
pub const CPU_SECONDS_PER_THOUSAND_VERTICES: f64 = 0.05;
/// CPU seconds to compose and compress one million pixels of a texture.
pub const CPU_SECONDS_PER_MEGAPIXEL: f64 = 1.5;
/// Seconds per world that do not use more than one thread: the land tiles, the shipped-tile plan, the settings file.
pub const SERIAL_SECONDS_PER_WORLD: f64 = 20.0;
/// Seconds of a run that do not depend on the worlds: reading the plugins and the archives, and writing the manifest.
pub const SERIAL_SECONDS_PER_RUN: f64 = 10.0;
/// Share of the threads that do useful work on average, in percent: the workers share memory bandwidth and the disk.
pub const PARALLEL_EFFICIENCY_PERCENT: u64 = 70;
/// What the objects, trees and pack steps add to the time of the terrain, in percent. The measured runs of
/// `docs/performance.md` spend 15 to 36 percent beyond the terrain blocks; this takes the high end and some more.
pub const OTHER_STEPS_PERCENT: u64 = 40;

/// What a run is expected to write and to take, from the plan. **An estimate**, made to err on the long and large
/// side: the constants above are round figures read from the measured runs of `docs/performance.md`, not a model of
/// the machine, and the plan only knows the terrain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Estimate {
    /// Bytes of the terrain files (meshes, diffuse and normal maps) the run writes. The textures are counted exactly
    /// (BC1 with every mip level); the meshes are counted by [`MESH_BYTES_PER_VERTEX`] and its neighbours. The
    /// settings file, object LOD, tree LOD and the manifest are not counted: the plan does not know them.
    pub output_bytes: u64,
    /// The seconds the run is expected to take with `threads` workers, terrain plus an allowance
    /// ([`OTHER_STEPS_PERCENT`]) for the steps the plan does not know.
    pub expected_seconds: u64,
    /// CPU seconds of the parallel work, the part `threads` divides.
    pub cpu_seconds: u64,
    /// Seconds of the work one thread does alone.
    pub serial_seconds: u64,
    /// The worker threads the duration assumes.
    pub threads: u32,
    /// What the figures cover: `terrain` for now. A reader must not read them as the size of the whole output.
    pub covers: Vec<String>,
}

/// Size of a BC1 `DDS` file of `size` x `size` pixels with every mip level down to 1 x 1.
#[must_use]
pub fn bc1_file_bytes(size: u32) -> u64 {
    let mut total = DDS_HEADER_BYTES;
    let mut edge = u64::from(size.max(1));
    loop {
        let blocks = edge.div_ceil(4);
        total += blocks * blocks * 8;
        if edge == 1 {
            return total;
        }
        edge /= 2;
    }
}

impl Estimate {
    /// The estimate for `blocks` of one world, with `threads` workers (at least 1).
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub fn of_blocks(blocks: &[BlockCost], threads: u32) -> Self {
        let mut bytes = 0_u64;
        let mut cpu = 0.0_f64;
        for b in blocks {
            bytes += MESH_BYTES_FIXED
                + b.vertices * MESH_BYTES_PER_VERTEX
                + b.triangles * MESH_BYTES_PER_TRIANGLE
                + bc1_file_bytes(b.diffuse_size)
                + bc1_file_bytes(b.normal_size);
            let pixels = u64::from(b.diffuse_size).pow(2) + u64::from(b.normal_size).pow(2);
            cpu += b.vertices as f64 / 1000.0 * CPU_SECONDS_PER_THOUSAND_VERTICES
                + pixels as f64 / 1e6 * CPU_SECONDS_PER_MEGAPIXEL;
        }
        Self::with_times(
            bytes,
            cpu.ceil() as u64,
            SERIAL_SECONDS_PER_WORLD.ceil() as u64,
            threads,
        )
    }

    /// The estimate of a run of `parts` (one per world): sizes and work add up, the run's own serial time is added
    /// once.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn combine(parts: &[Self], threads: u32) -> Self {
        Self::with_times(
            parts.iter().map(|p| p.output_bytes).sum(),
            parts.iter().map(|p| p.cpu_seconds).sum(),
            parts.iter().map(|p| p.serial_seconds).sum::<u64>()
                + SERIAL_SECONDS_PER_RUN.ceil() as u64,
            threads,
        )
    }

    fn with_times(output_bytes: u64, cpu_seconds: u64, serial_seconds: u64, threads: u32) -> Self {
        let threads = threads.max(1);
        let parallel = cpu_seconds * 100 / (u64::from(threads) * PARALLEL_EFFICIENCY_PERCENT);
        let terrain = serial_seconds + parallel.max(u64::from(cpu_seconds > 0));
        Self {
            output_bytes,
            expected_seconds: (terrain * (100 + OTHER_STEPS_PERCENT)).div_ceil(100),
            cpu_seconds,
            serial_seconds,
            threads,
            covers: vec!["terrain".to_owned()],
        }
    }
}

/// The plan of one world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WorldPlan {
    /// Editor id of the world.
    pub name: String,
    /// Absolute form id, eight upper-case hex digits.
    pub form_id: String,
    /// Cells with terrain.
    pub cells: u64,
    /// Cell bounds; omitted for a world without cells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Bounds>,
    /// Largest height difference across a shared cell edge, in world units.
    pub max_seam_error: f64,
    /// Relative path of the LOD settings file.
    pub settings_path: String,
    /// One entry per level.
    pub levels: Vec<LevelPlan>,
    /// The blocks; present only when asked for with `--blocks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<PlannedBlock>>,
    /// What this world is expected to write and take (see [`Estimate`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
}

/// Plan v1. It holds numbers and relative output names only: no game content, no absolute path from the data
/// folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Plan {
    /// The document version; 1.
    #[schemars(extend("const" = 1))]
    pub schema_version: u32,
    /// The contract name, `lodwright-plan`: a reader refuses a document that names another.
    #[schemars(extend("const" = "lodwright-plan"))]
    pub contract: String,
    /// The tool that printed this plan.
    pub tool: ToolInfo,
    /// SHA-256 of the normalised arguments.
    pub arguments_digest: String,
    /// SHA-256 over the sizes and contents of the plugins, in load order (never the content itself).
    pub inputs_digest: String,
    /// What `generate` can do today.
    pub capabilities: Capabilities,
    /// One entry per selected world.
    pub worlds: Vec<WorldPlan>,
    /// Human-readable remarks.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// What the whole plan is expected to write and take (see [`Estimate`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
}

/// Round an error in world units to three decimals, as the documents print it.
#[must_use]
pub fn round_error(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::{BlockCost, Capabilities, Estimate, bc1_file_bytes, round_error};
    use lodwright_testkit::{covers, ids};

    #[test]
    fn every_capability_is_missing_today() {
        assert_eq!(
            Capabilities::default().missing(),
            [
                "terrain_mesh",
                "terrain_texture",
                "settings",
                "object_lod",
                "tree_lod"
            ]
        );
    }

    #[test]
    fn a_present_capability_is_not_listed_as_missing() {
        let caps = Capabilities {
            settings: true,
            ..Capabilities::default()
        };
        assert!(!caps.missing().contains(&"settings".to_owned()));
    }

    #[test]
    fn this_build_writes_every_file_kind() {
        assert_eq!(Capabilities::current().missing(), Vec::<String>::new());
    }

    #[test]
    fn this_build_builds_every_world_and_its_bytes_do_not_depend_on_the_thread_count() {
        let caps = Capabilities::current();
        assert!(caps.all_worlds);
        assert!(caps.thread_count_independent);
    }

    #[test]
    fn this_build_checks_the_memory_budget_before_the_run_and_holds_it_while_running() {
        let caps = Capabilities::current();
        assert!(caps.memory_budget_preflight);
        assert!(caps.memory_budget_held);
    }

    #[test]
    fn this_build_reports_peak_memory_on_linux_only() {
        assert_eq!(
            Capabilities::current().peak_memory_reported,
            cfg!(target_os = "linux")
        );
    }

    #[test]
    fn this_build_resumes_after_a_cancel_and_after_a_kill() {
        let caps = Capabilities::current();
        assert!(caps.resume_after_cancel);
        assert!(caps.resume_after_kill);
    }

    #[test]
    fn the_run_flags_are_never_listed_as_missing() {
        let caps = Capabilities {
            terrain_mesh: true,
            terrain_texture: true,
            settings: true,
            object_lod: true,
            tree_lod: true,
            ..Capabilities::default()
        };
        assert_eq!(caps.missing(), Vec::<String>::new());
    }

    #[test]
    fn a_document_without_the_run_flags_reads_them_as_false() {
        let text = r#"{"terrain_mesh":true,"terrain_texture":true,"settings":true,"object_lod":true,"tree_lod":true}"#;
        let caps: Capabilities = serde_json::from_str(text).unwrap();
        assert_eq!(
            caps,
            Capabilities {
                terrain_mesh: true,
                terrain_texture: true,
                settings: true,
                object_lod: true,
                tree_lod: true,
                ..Capabilities::default()
            }
        );
    }

    #[test]
    fn errors_round_to_three_decimals() {
        assert!((round_error(1.234_56) - 1.235).abs() < 1e-12);
        assert!((round_error(0.0)).abs() < 1e-12);
    }

    #[test]
    fn a_bc1_file_is_its_header_plus_eight_bytes_per_four_by_four_block_of_every_mip() {
        // 4 x 4: one block, then 2 x 2 and 1 x 1 each take one block
        assert_eq!(bc1_file_bytes(4), 128 + 3 * 8);
        // 8 x 8: 4 blocks, then 1 each for 4, 2 and 1
        assert_eq!(bc1_file_bytes(8), 128 + (4 + 1 + 1 + 1) * 8);
        // 256 x 256: 4096 + 1024 + 256 + 64 + 16 + 4 blocks, then 1 each for 4, 2 and 1
        assert_eq!(
            bc1_file_bytes(256),
            128 + (4096 + 1024 + 256 + 64 + 16 + 4 + 3) * 8
        );
    }

    fn block() -> BlockCost {
        BlockCost {
            vertices: 1000,
            triangles: 1800,
            diffuse_size: 256,
            normal_size: 128,
        }
    }

    #[test]
    fn the_size_of_a_block_adds_its_mesh_and_both_textures() {
        covers(&[ids::contract::documents::PLAN_ESTIMATE]);
        let e = Estimate::of_blocks(&[block()], 1);
        let want = 2_048 + 1000 * 64 + 1800 * 6 + bc1_file_bytes(256) + bc1_file_bytes(128);
        assert_eq!(e.output_bytes, want);
        assert_eq!(e.covers, ["terrain"]);
    }

    #[test]
    fn more_threads_shorten_the_parallel_work_and_never_the_serial_work() {
        covers(&[ids::contract::documents::PLAN_ESTIMATE]);
        let blocks = vec![block(); 2000];
        let one = Estimate::of_blocks(&blocks, 1);
        let eight = Estimate::of_blocks(&blocks, 8);
        assert_eq!(
            (one.cpu_seconds, one.serial_seconds),
            (eight.cpu_seconds, eight.serial_seconds)
        );
        assert!(eight.expected_seconds < one.expected_seconds);
        assert!(
            eight.expected_seconds > eight.serial_seconds,
            "the allowance and the parallel part come on top"
        );
        assert_eq!(
            Estimate::of_blocks(&blocks, 0).threads,
            1,
            "no threads means one"
        );
    }

    #[test]
    fn an_empty_plan_has_no_bytes_and_only_the_serial_time() {
        let e = Estimate::of_blocks(&[], 4);
        assert_eq!((e.output_bytes, e.cpu_seconds), (0, 0));
        assert_eq!(e.expected_seconds, 28);
    }

    #[test]
    fn a_plan_of_two_worlds_adds_their_sizes_and_work_and_counts_the_run_overhead_once() {
        let a = Estimate::of_blocks(&[block(); 100], 4);
        let b = Estimate::of_blocks(&[block(); 300], 4);
        let both = Estimate::combine(&[a.clone(), b.clone()], 4);
        assert_eq!(both.output_bytes, a.output_bytes + b.output_bytes);
        assert_eq!(both.cpu_seconds, a.cpu_seconds + b.cpu_seconds);
        assert_eq!(
            both.serial_seconds,
            a.serial_seconds + b.serial_seconds + 10
        );
    }
}
