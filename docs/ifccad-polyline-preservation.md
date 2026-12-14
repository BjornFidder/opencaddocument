# Classic POLYLINE supplement preservation

The `mline-pilot` feature adds classic Polyline2D source metadata beside one
editable native IFCCAD PlanarPolyline. The native entity, its owner/order and
current common properties remain authoritative. There is no extra rendered
entity. The IFCCAD envelope/profile/CBOR contracts do not change.

## Provider record

The provider is `opencaddocument`, revision `polyline2d-supplement-1`. Each root
has one inline Entity/Supplement/CodecTyped record, with absent subject and
storage backing. Its `native-polyline` soft binding points at the native entity
ID and names the exact source-root key. The payload schema is
`opencaddocument.polyline2d-supplement`, version1, kind AdapterSnapshot. Its
bytes contain one V5 DocumentSelection frame and exactly one Polyline2D root.
The current native resources are used on restoration; snapshot common/resource
fields are source provenance, not instructions to overwrite live properties.

A condition on the same target uses predicate
`opencaddocument.polyline2d-correspondence`, version1. Its baseline is a strict
MessagePack named map with exactly these fields:

| Field | Type |
| --- | --- |
| vertices | array of two-u64 arrays |
| bulges | array of u64 |
| widths | array of two-u64 arrays |
| closed, plinegen | boolean |
| elevation, thickness | u64 |
| normal | three-u64 array |

Every u64 geometry value stores binary64 bits. The baseline describes the
production-import projection of the native polyline actually emitted at capture,
not a second copy of the original source geometry. Counts match the source
snapshot. The payload and baseline share the DocumentSelection resource budget:
64MiB, 262144 container entries, 1048576 values/string bytes and depth16.
Unknown/duplicate fields, trailing data and inconsistent known records fail.
Unknown provider revisions or payload/condition versions in this recognized family are transport-only;
unrelated providers retain the existing explicit unsupported boundary.

## Correspondence and restoration

Unchanged ordered geometry is eligible. A finite uniform OCS translation is
eligible only when subtraction from vertex0/parent elevation followed by exact
binary64 forward addition reproduces every current vertex and elevation.
All other guarded values remain unchanged. No tolerance, approximate matching,
rotation/scale inference or nearest-vertex search is used. Repeated points may
be stored unchanged; an ambiguous translated case blocks.

An eligible result uses current geometry/common data plus original source
metadata and vertex IDs. It retains the imported parent CAD handle, inbound
references, owner membership and draw-order position. VERTEX/SEQEND receive
fresh identities using the global checked reservation. Reprojection must prove
unchanged geometry against the current CAD polyline through the same production
export/import mapping. Both sides use the same projection depth; existing frame
rounding is not interpreted as a restoration edit. The historical correspondence
guard remains exact. Original width defaults are reused only when they
also preserve effective widths. Missing original default/override field
presence is not reconstructed. Fitted/mesh/nonplanar content and child
attachments remain outside selection coverage.

A blocked or missing target stays usable or absent respectively. Its original
source record, payload and condition are retained by the drawing's
IfccadRoundtripContext, with a located explanation. Repeated preserving saves do
not rebase the baseline, recapture a blocked LWPOLYLINE or resurrect an orphan.
Undo may restore eligibility against the original baseline. A live classic CAD
entity with actual vertex IDs is current typed source data and may be captured
again after a CAD edit. This differs from replaying old IDs onto native-derived
geometry. Keep each context with its own drawing; context-free conversion cannot
promise retention of blocked/unknown records.

DWG retains classic POLYLINE form. The current modern DXF writer also retains
POLYLINE/VERTEX/SEQEND for file-read/restored geometry, while newly authored
ordinary polylines may still down-save to LWPOLYLINE. Physical tests compare
effective widths and exact ordered vertex IDs. This contribution does not
override that codec policy; its public development pin includes the classic
VERTEX ID fix in [acadrust #1338](https://github.com/hakanaktt/acadrust/pull/1338)
and must move to the official merge before integration. Explorer adoption and
published-browser qualification follow separately from the adapter contribution.


## Consumer save boundary

Applications must consult
`IfccadRoundtripContext::requires_ifccad_preservation(&current_document)` before
saving to an ordinary CAD format or an autosave/recovery format that omits the
context. A blocked supplement retains usable CAD geometry; the existing
`blocked_entities()` iterator concerns roots without geometry and is insufficient
for this decision. It keeps its existing diagnostic meaning.

The predicate examines the current document so deleting a previously restored
root or changing its kind cannot leave a stale safe-to-save flag. Unknown source
versions always require preserving save. Known live classic source data may be
saved as CAD when it carries the metadata itself. Consumer changes and actual
host qualification are tracked separately from this Document implementation.

## Review gallery

Generate a compact gallery using this adapter revision:

```text
cargo run --locked --features serde,mline-pilot --example polyline_preservation_gallery -- OUTPUT_DIRECTORY
```

The directory must be empty. It contains strict-read IFCX/CBOR files with four
restored A roots, four blocked B supplements and native LINE controls across
ModelSpace, two PaperSpace layouts and Inner nested in Outer. One Outer
occurrence is moved and rotated; the other retains its current placement.
Generation also verifies fresh native reopen and actual DWG/DXF readback.

Use `--verify INPUT SAVED` to check a preserving native save, or
`--verify-cad INPUT PREVIEW.dwg` (also `.dxf`) to check a CAD geometry preview.
The CAD files cannot carry B's retained supplement and are not preservation
destinations. An older host that lacks this provider cannot qualify these files;
published Explorer adoption is a separate integration stage.
