# Contracts

lodwright emits JSON documents that other tools read. Each document is a contract and says so. lodwright owns these
Contracts: plan, request, result, manifest, verify and the progress events. Their published schemas are authoritative:
each is under `schemas/`, printed by `lodwright schema <name>` and published with every release.
Raul's Trusty Toolbox keeps the registry: which Contracts exist, which versions each Known-good set speaks, and a
snapshot of each such version (ADR-0009 in
[rauls-trusty-toolbox](https://github.com/JorisJonkers-dev/rauls-trusty-toolbox/tree/main/docs/adr)). The Toolbox
(`raul`), not a mod manager, drives lodwright through them (ADR-0007 there).

Each document carries:

* `schema_version`: an integer. It rises when a key is removed, renamed or retyped, or when a value is added to an enum
  that is not open. A new optional key does not raise it, so a reader ignores keys it does not know.
* `contract`: the name of the contract, `<tool>-<noun>`. A reader refuses a document whose name is not the one it asked
  for. Today: `lodwright-plan` (`lodwright plan --json`), `lodwright-result` (`lodwright generate --json`, and the error
  document of a failed `--json` command), `lodwright-request` (read by `generate --request`), `lodwright-manifest`
  (`manifest.json` in the output folder), `lodwright-verify` (`lodwright verify --json`), `lodwright-defaults`
  (`lodwright defaults --json`) and `lodwright-bands` (`lodwright bands --json`). All are typed in
  `crates/lodwright-contract`; their schemas are under `schemas/` and require `contract` with the constant name.

The progress events (`lodwright-events`) are single JSON lines, not documents: they carry neither `schema_version` nor
`contract`. Their schema (`lodwright schema events`) describes one line, and the handshake gives their version.

## Handshake

`lodwright contracts --json` prints every contract this build emits and the schema versions it can emit, and exits 0:

```json
{"contracts":[{"name":"lodwright-plan","versions":[1]},{"name":"lodwright-result","versions":[1]},{"name":"lodwright-request","versions":[1]},{"name":"lodwright-manifest","versions":[1]},{"name":"lodwright-verify","versions":[1]},{"name":"lodwright-events","versions":[1]},{"name":"lodwright-defaults","versions":[1]},{"name":"lodwright-bands","versions":[1]},{"name":"lodwright-api","versions":[1]}]}
```

`lodwright --version --json` lists the same contracts.

`lodwright-api` is not a document: it is the version of the in-process library API (`crates/lodwright-api`,
`lodwright_api::API_VERSION`). It rises when a call, a type or an error code of that API changes in a way an existing
caller would notice.

A consumer picks the highest version both sides list that is not above the version it was tested with, and refuses a
tool whose list lacks that version. This build emits only the newest version of each contract.

## Open enums

An enum in a published schema whose values may grow carries `"x-open-enum": true`, and a reader treats an unknown value
as "other". An enum without the mark is closed: adding a value to it is a version change.

## Request and manifest

`lodwright generate --request FILE` reads a `lodwright-request` document (schema: `lodwright schema request`): data
folder, plugins in load order, worlds (empty: all), output folder, terrain levels, object LOD on or off, inclusion rules
(exclude or keep by plugin, exclude by record or by model glob) and limits (threads, a memory budget). The request
digest (`arguments_digest` in the result) covers every field. The library entry point for the same work is
`lodwright_api::generate`, which takes the same request; the command is a wrapper over it.

### Memory budget

`limits.memory_mib` is checked twice. Before anything is read, a run whose plugins alone suggest more (four times their
file sizes) is refused as `memory_limit`. While the run goes, each world's terrain step gets as many workers as the
budget leaves room for: the limit, minus what the process holds at that moment (with the world's land textures loaded),
minus the world's height raster, divided by what one worker needs: the largest block textures of the request (each with
its mip chain and encoded file) plus 8 MiB for the block mesh and its planner. It never drops below one worker, and a
result warning names each world that ran with fewer workers than asked for. The worker count never changes a byte of the
output, so a run under a budget writes the same files as one without.

The resident size is read on Linux (`VmRSS`), where the result also reports the peak (`peak_memory_mib`). On Windows
and macOS the preflight estimate stands in for it, so the budget is measured on Linux and best effort elsewhere. Object
and tree LOD run on one thread per world and are not scaled. The budget is a target, not a hard cap: a single worker
that needs more than is left still runs. The Toolbox labels it advisory.

### Request defaults

`lodwright defaults --json` and `lodwright_api::request_defaults()` give the same `lodwright-defaults` document (schema:
`lodwright schema defaults`): the terrain `levels` a request may list, and every option a user can set, in request
order. Each option has its dotted `key` in the request (`terrain.water`; `terrain.levels.quality` for a per-level
setting), its `kind` (`switch`, `integer`, `number`, `list`; an open enum), its `default` (`null` where the default is
"the machine decides" or "no limit"), for a per-level option its `per_level` defaults, the `minimum`, `maximum` and
`power_of_two` that `Request::validate` checks, its `tier` (1: every user; 2: per-level terrain settings; 3: an option a
later release added, behind the advanced gate) and `since`, the release that introduced it. The defaults and ranges
are read from the code that applies them (the request's `Default`, the terrain settings of `lodwright-core` and the
constants `validate` uses), and a test fails when the table and that code disagree.

A request lists a terrain level whole: to change one setting of a level, a caller writes that level with the other
settings at their `per_level` defaults, and leaves `terrain.levels` empty while nothing differs from the defaults (so
the request digest stays the default one).

A consumer that links an older lodwright without this call, or reads a handshake without `lodwright-defaults`, shows
no default label and offers no tier 2 or tier 3 row. Adding the call changed no existing call, type or error code, so
`lodwright-api` stays at version 1.

### Land texture tiling

`terrain.texture_scales` (empty by default, written only when set) says how often a land texture repeats across a
cell quadrant in the terrain diffuse maps, by the land texture's absolute `FormID` as eight hex digits, for example
`{"0000ABCD": 2.0}`; a texture that is not listed repeats once, as before. Each scale lies between 0.0625 and 16
(`TEXTURE_SCALE_RANGE`). No source is known for a per-texture scale in the game's records, so this is lodwright's own
setting, not a value read from the plugins. A scale other than 1 enters the digest of every terrain block that uses the
texture, so changing it rebuilds those blocks and keeps the others; with no scale set, block digests and output are the
same as before the option existed.

### Specular in the normal map alpha

`terrain.levels[].specular_alpha` (off by default, written only when on; tier 3, since 0.7.0) carries specular in the
alpha channel of that level's terrain normal maps, which are then written as BC3 (DXT5) instead of BC1. The value is the
`SNAM` specular exponent of the land textures under each pixel, blended with the same opacities as the diffuse map and
scaled to 0 to 255 over the lowest and highest exponent of the load order; a texture without an exponent counts as the
lowest value and the result carries a warning naming it, and when no land texture has an exponent at all the alpha stays
opaque with one warning. This is lodwright's own design (`docs/spec/textures.md`, section 4); whether the game uses it
is an owner check. Off, the files are byte-identical to earlier versions and the block digests do not change; on, the
exponents enter the digest of that level's blocks only.

### Terrain faces under the water

`terrain.drop_under_water` (a number of world units, 0 to 100000; absent by default, written only when set; tier 3,
since 0.9.0) leaves out terrain faces that the water hides: a face is left out when its three corners all lie at least
that many units below the water plane of the cell its centre is in (cells without water keep all their faces). Vertices
no kept face uses are left out too. If that would leave a block no face, the block keeps all of them. Own design
(`docs/spec/terrain-lod.md`, section 7). Skirts, when on, are added after the drop. Absent, output and digests are as
before; set, the offset enters the digest of every terrain block. The result's vertex and triangle counts of a block
are the ones written.

### Walls under the water outline

`terrain.water_walls` (a switch, on by default, written only when off; tier 3, since 0.14.0; on by default and meaning
the game's borders from the release after 0.15.2) writes what the game's own level blocks do where water meets a
block's border: a vertical wall from the water height down to -14098 (the height the game's water outlines drop to)
along every border side that has water, and at level 4 a plane that reaches 32 units past the south and west borders
and past the north border (the east border stays), so that two planes overlap across a seam. Measured on the game's
own blocks (`game-lod-water-walls`): no wall stands inside a level 4 block. In the engine, a lake that crosses block
seams shows a pale band along the loaded cells' edge and a dotted line at the seam without them, and neither with them
(`high-lake-mead`, same camera, game's own against ours, opened). Earlier releases wrote walls under the inside
outlines of the water and none on the border; that is not what the game does and is gone. Off, the water planes are
exactly the rectangles; the switch enters the digest of every terrain block that has water.

### Shared corners of the water planes

`terrain.water_shared_vertices` (a switch, off by default, written only when on; tier 3, since 0.14.0) writes a corner
that two rectangles of a water plane have in common once, at levels 8 to 32 (level 4 keeps one rectangle per
cell segment). The triangles are the same corner for corner, so the water overlap and the covered ground do not change;
only the number of vertices in the file falls. Off, output and digests are as before; on, the switch enters the digest
of every terrain block that has water.

### Water planes as polygons

`terrain.water_polygons` (a switch, off by default, written only when on; tier 3, since 0.14.0) writes the water plane
of a block at levels 8 to 32 as polygons: the squares of equal water height that touch along an edge are one region,
its outline is traced (holes included), reduced to its corners and triangulated, so a vertex that only lies on a straight
run is not written and the plane covers exactly the same squares at the same heights. The water overlap and depth of
`verify` do not change; the number of vertices in the file falls (the figures are on the pull request). Level 4 keeps
one rectangle per cell segment. A block whose outline cannot be triangulated keeps the rectangle plane (the sum of the
triangle areas is checked against the wet squares); the switch takes precedence over `terrain.water_shared_vertices`.
Own design (an outline of the wet squares, not a copy of anything), not yet looked at in the game: the owner decides.
Off, output and digests are as before; on, the switch enters the digest of every terrain block that has water.

### Far-land tiles the game ships

`terrain.compose_shipped_tiles` (a switch, off by default, written only when on; tier 3, since 0.16.0) composes every
diffuse tile from the land textures. Off, a diffuse tile is left out of the output (the mesh and the normal map are
written as always) and the game's own tile of that name is the one the engine draws, when all of this holds:

- an archive of the game (an archive that does not belong to a plugin outside the game's own masters, never a loose
  file and never a mod's archive) holds a tile of that name, and the game's `lodsettings` file for the world starts the
  block grid a whole number of 32 cell blocks from ours, so the tile covers the same cells;
- no plugin outside the game's own masters changed the land under it. The game's own masters are Fallout: New Vegas and
  its add-ons, Fallout 3 and its add-ons and the two plugins of the Tale of Two Wastelands package (`FalloutNV.esm`,
  `DeadMoney.esm`, `HonestHearts.esm`, `OldWorldBlues.esm`, `LonesomeRoad.esm`, `GunRunnersArsenal.esm`,
  `CaravanPack.esm`, `ClassicPack.esm`, `MercenaryPack.esm`, `TribalPack.esm`, `Fallout3.esm`, `Anchorage.esm`,
  `ThePitt.esm`, `BrokenSteel.esm`, `PointLookout.esm`, `Zeta.esm`, `TaleOfTwoWastelands.esm`, `YUPTTW.esm`). The load
  order is compared with the same load order in which every other plugin is an empty shell: a cell counts as changed
  when its `LAND` record exists on one side only, or its heights, vertex colours or texture layers differ, or a land
  texture its layers name resolves to another file. A tile with a changed cell is written (4, 8, 16 and 32 cells a
  side at the four levels): the game's own picture with the composed one written into the squares of the changed cells
  only. Where composed and shipped pictures disagree over the tile's unchanged cells, each changed cell's composed
  pixels are first brought to the mean and spread per channel of the shipped pixels of that cell and the patch is
  feathered two pixels inside its edge. A tile whose every cell changed, or that the game does not ship, is composed. A cell also counts as changed when a land texture
  it uses is a file that does not come from a game archive: each texture is resolved through the load order's loose
  files and archives as the game does, and a loose file or a file from an archive that is not the game's (a name
  that starts with a game plugin's name or `Fallout - `) wins over the game's.

The game ships tiles at all four levels in every world measured (Fallout 3's `Wasteland` and the Mojave's
`WastelandNV` have 1024, 256, 64 and 16 tiles at levels 4, 8, 16 and 32), and the Capital Wasteland's are baked
pictures of the finished land with objects, rubble and shade painted in (mean luminance about 62 and 11 of spread at
every level against about 80 and 14 for a tile composed from the land textures), which a composition from land
textures does not reproduce. The result document's `tiles` object and its `reason` count the tiles left to the game
and the tiles composed. The shipped diffuse tiles of a block enter that block's digest as one line only; `verify`
accepts a diffuse tile that the manifest does not name.

### Skirts at block borders

`terrain.levels[].skirts` (on by default, written only when off; tier 3, since 0.9.0; on by default from the release after 0.15.2) closes the gap to a neighbouring
block, of the same or another level, the way the game's own blocks do: under every border vertex a second vertex at
the constant height -14098 and two triangles per border edge, facing away from the block (`game-lod-block-borders`,
`docs/spec/terrain-lod.md` section 5). Blocks are not coupled, so no neighbour data enters a digest; the switch enters the
digest of that level's blocks only, and off the files and digests are as before. The skirt vertices count against the
level's vertex cap: the surface is meshed with the room that is left. Without them the game shows its background colour through the cracks between blocks of different levels (thin pale slivers
on mountain ridges in a high view of the Strip with the full set of levels, gone with the skirts on); with the game's own
level 32 meshes in their place the slivers are gone too.

### Where the terrain block grid starts

Not a request option: terrain blocks of every level are placed on a grid that starts at the cell of the world's minimum
corner (`NAM0`) instead of cell 0, 0, as the game's own tree does (`docs/spec/terrain-lod.md`, section 3). Block names
and manifest keys change for worlds whose minimum corner cell is not a multiple of the level (since 0.8.1): a first run
after the update rebuilds and renames those worlds' terrain blocks. Worlds that start on the grid keep their names,
files and digests.

### Object faces under the ground and the water

`objects.drop_under_terrain` and `objects.drop_under_water` (both off by default, written only when on) leave out
object LOD faces that cannot be seen: a face whose three corners all lie below the ground at their positions (the
cell's height samples, interpolated between the four around each corner), or below the water height of a cell that has
water. A face that crosses the surface is kept. Vertices that no kept face uses are left out too, so the UVs of the
others stay where they were in the atlas. This is lodwright's own design, not a rule of the game's files. With either
option on, the result counts the faces left out (`dropped_faces`: `under_terrain`, `under_water`; a face under both
counts as under the ground). With both off, the output and the request digest are the same as before the options
existed.

### Adding a request option

The request digest is the `sha256` of the request's JSON as lodwright writes it, and the manifest keeps it to answer
`up_to_date`. A key that is written even when it holds its default would change the digest of every existing request,
so every output folder would be rebuilt once for no reason, and a settings round trip that writes defaults out would
never be `up_to_date`. So a key added to the request after release 0.4.2:

* is optional when read (`#[serde(default)]`), and its default keeps the output byte for byte as it was;
* is not written while it holds its default (`skip_serializing_if`: `Option::is_none`, `Vec::is_empty`,
  `std::ops::Not::not` for a switch that is off by default, or a comparison with the default value);
* goes into a terrain block's digest when it changes what that block's files hold;
* gets a row in `request_defaults()` (`crates/lodwright-api/src/defaults.rs`) with its tier and the release that
  introduced it.

The keys that existed at 0.4.2 are always written, as they were then; making them optional on output would change
the digest of every request. The test `the_default_request_keeps_its_released_digest`
(`crates/lodwright-contract/tests/contract.rs`) holds the digest of a default request at its released value and is
not rewritten by `UPDATE_GOLDEN`; the golden `request_default.json` next to it shows the JSON that digest covers. A
change that fails it is a change of every existing output folder's state, not a test to refresh.

A new optional key does not raise `schema_version`, but it does change `schemas/lodwright-request.v1.json`: the test
`committed_schemas_equal_the_generated_ones` fails until the schema file is regenerated (`UPDATE_GOLDEN=1`) and the
regenerated file is part of the same pull request. The Toolbox checks every request it builds against its snapshot of
that schema, so a new option can be used from the Toolbox only after a release and a Component bump that refreshes the
snapshot. Options land one pull request at a time, because each one edits the request type, the schema file and this
page.

The run leaves `manifest.json` (`lodwright-manifest`: request digest, inputs digest, every file with size and digest) in
the output folder. A later run with the same request over the same plugin contents finds it and the files it lists and
answers `up_to_date` without writing. The manifest also lists every terrain block with a digest of what its files
depend on (the generator version, the level settings, the water and land texture switches, the block's heights and,
per cell, the water height, the land layers and the pixels of the land textures they name). A run with a different
request or input keeps a block whose digest is unchanged and whose files still have the recorded digests, builds the
others, and the old manifest's files it neither kept nor wrote are gone after the swap (below). The result's `blocks` counts the blocks built
(`generated`) and kept (`up_to_date`); each block event carries `up_to_date`. Object and tree LOD are rebuilt in full
whenever the run does not end as `up_to_date`, and the manifest records no digests for their blocks (decision `docs/decisions/2026-11-20-object-and-tree-blocks-are-rebuilt-in-full.md`). An output folder that is not empty and has no manifest is refused
(`output_not_empty`) unless `--overwrite` is given.

Nothing is written, replaced or removed outside the output folder. The folder may itself be a link: it is refused
when it points into the data folder, and when either the link or the folder it points to lies in a git working tree. Below it, a folder on a file's path that is a link is
refused (`output_link`, nothing is written through it). A temporary file is always created new, so a link already at
its path is removed, never followed. A manifest that lists an absolute path or one with `..` is not trusted and is
treated as no manifest.

### Packing the output into an archive

`output.pack` (a switch, off by default, written only when on; tier 3, since 0.15.0) packs the generated files into
one BSA archive with a stub plugin of the same name, instead of leaving them loose. Off, output and digests are as
before. The switch is read when the run is made and is a step after the generation, so it is **not** part of the
request digest (`arguments_digest` is the same with it on and off) and changes no block digest: a run that switches it
on over a loose output keeps every block (`blocks.up_to_date` counts them) and only packs.

* The output folder then holds `Lodwright LOD.bsa`, `Lodwright LOD.esp` and `manifest.json`, and nothing loose; it
  never holds both forms. Switching the switch off applies at the next generate, which builds the loose files again.
  A file in the output folder that the previous manifest did not list is the user's and stays.
* The manifest lists the files on disk: the archive and the stub, each with its size and digest. It lists no block, so
  a run after a packed one builds every block again (the loose files the blocks were kept from are gone). `up_to_date`
  holds for a packed output when the request digest and the inputs are unchanged, the archive and the stub are intact,
  and the form matches the request: a packed manifest (an archive at the top of the folder) against `output.pack` off,
  or the other way round, is not up to date.
* The archive is a v104 BSA written by `lodwright_assets::pack` (names lower case with backslashes, records in
  hash order, no embedded names), the stub a plugin with no record and one master, the first plugin of the load order with the size of its file
  (`lodwright_assets::stub`; the game opens the archives of a plugin only when its master list is not empty, so a
  stub without a master would never load its archive). Object
  and tree textures are stored compressed, everything else stored (a performance choice, not a format fact). No
  `.override` marker is written (it would need the JIP LN plugin). `manifest.json` is never in the archive. The
  archive base name is fixed, `Lodwright LOD`.
* Packing runs last, in the staging folder, and the staging folder replaces the output only when the run succeeds: a
  run killed or failing during packing leaves the previous output exactly as it was (`pack_failed`, `pack_too_large`
  when the files do not fit one archive of 4 GiB or hold a file over 1 GiB, or `output_failed`).
* Progress: a `pack` phase sits between the last world and `manifest` (library step `pack`, label `lod.pack`) with
  a 5 percent share of the run; it has a start event and then one event per file read (`done` and `total`, no `level`
  or `world`). Like `read_plugins` and `manifest` it has no line in the events file.
* Not yet the default: the engine load check of the archive on the target engine decides that (issue 132).

### Staging, cancel and kill

A run builds into a staging folder next to the output folder, `<output>.lodwright-staging`, and replaces the output
folder only when every world and step has finished. The output folder is therefore never half written: after a
cancel, a kill (`SIGKILL`, a crash, power loss) or a failed run it is the previous complete output, untouched (apart from the two-rename window of the swap, below). Blocks
the previous output holds and whose digests are unchanged are hard linked into staging (copied where links are not
possible).

- **Checkpoint.** After each world (every step of it) and on a cancel, the run writes `checkpoint.json` into staging
  through a temporary file and a rename: the request digest, the inputs digest and every file and terrain block
  finished so far. A file is listed only after it is in place. The checkpoint is never part of the output.
- **Resume.** The next run finds the staging folder. A checkpoint for the same request digest and inputs digest is
  resumed: the terrain blocks it lists whose files still have the recorded digests are kept, the rest is built. Any
  other staging folder (another request or other inputs, no checkpoint) is removed and the run starts clean. The
  finished folder equals the one an uninterrupted run writes, file for file, because a block's bytes depend only on its
  inputs. Object and tree LOD of a world interrupted part-way are built again for that world; the checkpoint is
  written per world, so a kill inside a world's terrain step repeats that step.
- **Swap.** The finished staging folder holds exactly the manifest's files; the previous output folder is renamed to
  `<output>.lodwright-old`, staging takes its name and the old folder is removed. A directory cannot be renamed over
  a non-empty one, so this is two renames; a kill between them leaves no output folder and an `.lodwright-old` folder,
  and the next run puts that folder back before anything else. Top-level entries of the previous output that the new
  output does not have (a file the user keeps there) are carried over. Staging and the output folder must be on the same
  file system.
- **Space.** Before building, the run compares the free space of the output's file system with the size of the
  previous output (less what staging already holds) and refuses with `output_no_space` when it cannot fit. It does
  not apply where the platform does not report free space.
- The two sibling names `<output>.lodwright-staging` and `<output>.lodwright-old` are reserved. `plan` reports
  `resume_after_kill` as true.

Version note. This changes where a run writes and when the output folder appears, not a document: the capability
flag `resume_after_kill` already existed, no manifest, request or result key was added, removed or retyped, and
`output_no_space` is a new value of an open error code string. `schema_version` of every document stays 1 (a later
optional manifest field would not raise it either), and no call, type or existing error code of the library changed, so
`lodwright-api` stays at version 1. A consumer built for the earlier contract keeps working and sees a run that no longer
touches the output folder until it has finished.

Not yet in the contract (see `docs/interrupted-runs.md`): the lock that refuses two runs on one output folder, the
swap marker and the `fsync` of files and folders.

## Verify

`lodwright verify <folder> --json` prints a `lodwright-verify` document (schema: `lodwright schema verify`): `ok` (no
errors), how many terrain blocks, object blocks, tree blocks, textures and settings files were checked, `errors` (what is
wrong with the folder) and `differences` (how it differs from `--reference`, empty without one). Each finding is a path
relative to the folder and a sentence for people; callers match on the path and the counts, never on the sentence.
Nothing read from a file is copied into the report: only file names and numbers.

With `--reference`, the report also carries four optional keys, measured per block present on both sides (names compared
in lower case):

* `water`: for every terrain block with water on either side, the IoU (intersection over union) of the ground the
  two water planes cover seen from above. It is sampled at the centres of a 400 by 400 grid over the bounds of both
  planes, the same definition the 0.3.0 Release test used, so numbers stay comparable; 0 when only one side has water.
  The summary gives the blocks, the `threshold`, how many are `under_threshold`, the `lowest` and the `mean`; every
  measured number is rounded to three decimals. `threshold` is `--water-iou` when given, otherwise 0.95 (the G5 goal), and only
  `--water-iou` turns a block under it into a difference (and so exit 1).
* `terrain`: for every terrain block mesh present on both sides, how far the ground heights differ. The ground of both
  meshes (the first shape of the block) is sampled on a 33 by 33 grid over the bounds of the block's mesh, at the points
  both meshes cover, and the absolute height difference is taken in game units: per block the `max` and the `mean`, and
  in the summary the blocks compared, the `tolerance`, how many blocks are `over_tolerance`, the largest `max` and the
  mean of the means, plus `per_level` like the water summary. Numbers are rounded to three decimals. `tolerance` is
  `--height-tolerance U` when given, otherwise 1 unit, and only `--height-tolerance` turns a block over it into a
  difference (and so exit 1). A block pair that shares no sampled point is left out. Versions of this document stay at 1:
  the key is optional and readers ignore keys they do not know.
* `objects`: for every object block, the vertex and triangle counts on both sides and the number of vertices with no
  vertex of the reference's block within 0.05 units, in any order; `exact` when the counts are equal and that number is
  0. A block that is not exact is reported, never a difference: the Release test lists such blocks with a reason.
* `correlation`: for every terrain block whose diffuse texture (`textures/landscape/lod/<world>/diffuse/`) is in both
  folders, the Pearson correlation per colour channel (`r`, `g`, `b`; alpha is not compared) of the decoded pixels with
  the reference's, from -1 to 1, and the same for the normal map (`normals/`) when both sides have it. This is the
  number the issue #91 acceptance asks for: how closely the generated terrain diffuse follows the game's own. A channel
  that is flat in both images correlates as 1 when both hold the same value and as 0 otherwise; a channel flat in only
  one is 0. A pair that differs in size, or cannot be decoded, is left out (`verify` reports those files elsewhere).
  `per_block` lists every pair; `diffuse` and `normals` give the summary over all blocks (`blocks`, the `mean` and the
  `lowest` per channel) and `per_level` repeats it per terrain level, smallest first. Numbers are rounded to three
  decimals. It never turns into a difference and never changes the exit code. The text report prints
  `texture correlation:` and `texture correlation level L:` lines.

With `--reference`, `water.per_level` repeats the water summary per terrain level (blocks, how many are under the
threshold, lowest and mean), smallest level first; the text report prints one `water level L:` line each. These are the
numbers a release lists per level when it ships with known differences.

`--known-differences FILE` (only with `--reference`) reads a list of accepted differences. One entry per line, three
fields separated by tabs: the block path as `verify` prints it, the release expected to remove the difference, and the
reason; blank lines and lines starting with `#` are ignored, and paths compare in lower case:

```text
# path	release	reason
meshes/landscape/lod/wastelandnv/wastelandnv.level4.x-8.y12.nif	0.7.0	water outline not built yet (#151)
```

A difference whose path the list names moves from `differences` to `known` (with its problem, the reason and the
release) and no longer makes the run exit 1; a difference the list does not name still does. A listed path that no
longer differs is reported in `stale`, so the list does not grow forever. A list that cannot be read or has a line
without its three fields is a usage error (exit 2) naming the line. The list holds block paths and words only, never
data from the game.

Exit codes of `verify`, the same in `lodwright --help` and `docs/TESTING.md`:

| Code | Meaning |
| --- | --- |
| 0 | clean: no error in the folder and, with `--reference`, no difference |
| 1 | findings: at least one error or difference; the report is still printed |
| 2 | usage error: no folder, an unknown option, an option without its value, or a folder or reference inside a git working tree without `--allow-in-repo` (nothing is read) |
| 3 | unreadable folder: the folder or the reference is missing, not a folder, or cannot be listed; nothing is printed on stdout |

`ok` in the report says only that the folder has no errors; the exit code also counts the differences.

### Bands

`lodwright bands <verify.json> ... [--json]` reads the `verify --json` reports of several runs of the same inputs and
prints, per statistic, the minimum, the maximum and how many runs report it (`lodwright-bands`, schema: `lodwright
schema bands`). The statistics are the report's counts (`terrain_blocks`, `errors`, `differences` and so on),
`water.blocks`, `water.under_threshold`, `water.lowest`, `water.mean`, `terrain.blocks`, `terrain.over_tolerance`,
`terrain.max`, `terrain.mean`, `terrain.max:<path>` per block, `objects.blocks`, `objects.exact`, and per
block `water.iou:<path>` and `objects.unmatched_vertices:<path>`. Every value is rounded to three decimals first, so the
order of float operations never widens a band; a band whose minimum equals its maximum is an exact match. A file that
is not a verify report is a failure (exit 1); no file is a usage error (exit 2).

## Progress events

`lodwright generate --events FILE` (either form of the command; `-` for stderr) writes one JSON line per finished
block, in the order the blocks finish:

```json
{"event":"block","kind":"objects","world":"Island","level":4,"done":1,"of":2,"up_to_date":false}
```

* `kind` is `terrain`, `objects` or `trees` (an open enum). A line without `kind` was written before the key existed
  and is a terrain block.
* `level` is the number of cells along a block edge: the terrain level, 4 for an object block, 8 for a tree block.
* `done` and `of` count the blocks of that kind and level in that world; `of` is known before the first of them
  finishes, and `done` reaches it. Object blocks count each block file the world's objects fall into, so a block
  with high-priority objects counts twice (its normal and its `high` file); a block whose objects all turn out to be
  left out (for example over the vertex limit, with a warning) still counts, without a file.
* A reader that meets a `kind` it does not know treats the line as progress of an unnamed kind (the Rust type reads
  it as `BlockKind::Other`).
* `up_to_date` is true for a terrain block kept from an earlier run; object and tree blocks are always rebuilt, so
  it is false for them.

### Run-wide progress (since 0.14.0)

`done` and `of` restart for every kind, level and world, so a bar built from them goes up and down. Every event
(the library's and the file's lines) therefore also carries the run's own numbers, all additive and all optional for
a reader:

* `phase` (file lines; the library event names it `step`): the phase name, `terrain`, `objects` or `trees` for a block
  line. `read_plugins` and `manifest` have no block lines; their library events carry the same numbers.
* `phase_index`, `phase_count`: the phase of the run, from 1, and how many there are. A phase is one step of one
  world; the run is `read_plugins`, then each enabled step of each world in order, then `manifest`. A run on one world
  with all three steps has five phases. The very first event (reading the plugins) has no `phase_count`: the worlds are
  not known before the plugins are read.
* `phase_done`, `phase_total`: progress inside the phase. The total of a phase never changes during the run; the
  unit is a share of the run (see below), not a block.
* `run_done`, `run_total`: run-wide progress. `run_total` is 10000 on every event of a run and `run_done` never
  decreases, also when terrain blocks finish out of order. Show `run_done / run_total`.

The shares are fixed: reading the plugins 3 percent, the manifest 2 percent, packing 5 percent when `output.pack` is on (a `pack` phase before the manifest), the rest split across the phases by the
weights terrain 3, objects 4, trees 3 (estimates from a run of ten plugins; they decide the shape of the bar, never
its direction). Inside a terrain phase the levels share the phase by the area of their blocks (a level of 4 cells
has sixty-four times the blocks of a level of 32), so the bar does not stall at the first level. A level the world
is too small for is skipped and its share is added when the next one starts. The numbers carry no time estimate.
`run_done` reaches `run_total` only with the result (a run that finds its output up to date emits the read event
only): a reader treats the result as 100 percent.

Per world, the terrain lines come first (level by level), then the object lines, then the tree lines. The terrain
blocks of a level finish on several workers, so with more than one worker their lines may arrive with `done` out of
order; a reader that shows progress keeps the highest `done` it has seen. Object and tree lines come in order.

The library reports the same thing through its progress callback (`lodwright_api::Progress`): each step starts with
a `ProgressEvent` without counts, and each finished block is a `ProgressEvent` with `step` (`terrain`, `objects` or
`trees`), `world`, `level`, `done` and `total`. `ProgressEvent::block_line` turns such an event into the line above,
and the command writes exactly those lines, so the file and the callback cannot disagree. A caller that maps the
callback, as the Toolbox does, should:

* treat an event with `done` and `total` as progress of its step (`label_key`: `lod.terrain`, `lod.objects`,
  `lod.trees`), and every other event as the start of its step;
* word `level` by step: a terrain level for `lod.terrain`, nothing user-facing for object and tree blocks (it is
  the block size, not a quality level);
* treat a step it does not know as the start of an unnamed step, not as an error.

Object and tree block events were added without changing a type, a field or an error code of the library, so
`lodwright-api` stays at version 1: a caller built for the earlier events keeps compiling and sees more progress
events.
