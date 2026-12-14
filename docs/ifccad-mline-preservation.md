# MLINE, RAY and XLINE preservation in layouts and local block definitions

Enable `mline-pilot` to capture supported MLINE, RAY and XLINE roots into one shared package per
layout or local block definition when writing IFCCAD. Each live opaque
entity has a reciprocal complete record in preservation envelope 2. Its
`storageBacking` selects a subject-free Shared record. The Shared record
uses provider `opencaddocument` and payload schema
`opencaddocument.document-selection`, kind `AdapterSnapshot`.
MLINE-only packages use revision `mline-selection-1`: ModelSpace uses payload
version 1, PaperSpace version 2, and local block definitions version 3.
Packages containing RAY or XLINE use revision `typed-selection-1` and payload
version 4 in every owner scope, as described below.
The bytes use the corresponding [DocumentSelection storage](selection-storage.md).

The Shared source key is the selection namespace. An entity record uses
`<namespace>/entity/<positive-decimal-source-handle>`. Import verifies the
namespace, actual frame version, provider profile and all captured root families. It requests only live opaque roots,
with current native layer, appearance and draw order in their owning layout
or definition. A shared package is scoped to one owner. Supported style
dependencies are shared within the selection. Root-local capture diagnostics
report missing dependencies and typed capture exclusions.

A `root-linetype` binding with a missing native target blocks that root.
Present resources follow their session identity. The original typed ID stays
reserved when a resource disappears. Native appearance takes precedence for
the rendered linetype once the declared binding is satisfied.

Use `Ifccad::import_ifccad_preserving` and keep its context with the editable
Document. Pass it to `Ifccad::export_ifccad_preserving` on save. Applied roots
are captured again from the current Document. Blocked roots keep their
original package bytes, live records and owner. Layout and block identities
follow their CAD handles during a session. A local block member is restored in
definition coordinates and all existing INSERTs use that definition with their
current transforms. Resource reuse and creation follow the existing
DocumentSelection safety rules. Save reports an error if an owner with
retained roots is unavailable. Deleting an applied root removes its
live root; an older package retained for another root may still contain its
historical capture. The core can transport unknown provider shapes. Editable
import covers supported MLINE, RAY and XLINE roots in ModelSpace, PaperSpace and local block
definitions.

Before a CAD destination or recovery snapshot that omits the context, consult
`context.requires_ifccad_preservation(&current_document)`. The narrower
`blocked_entities()` iterator describes roots without geometry. It does not
include [blocked polyline supplements](ifccad-polyline-preservation.md), which
can retain usable native geometry while their original source metadata still
needs an IFCCAD save.


## Typed selection profile

Packages containing RAY or XLINE use provider revision `typed-selection-1`,
payload version 4 and the `acadrust-leaf-1` model schema. The provider name,
payload schema/kind and preservation envelope remain unchanged. MLINE-only
capture retains the legacy provider and owner-specific V1/V2/V3 encoding.
Mixed MLINE/RAY/XLINE roots share a V4 backing per capture owner. Import rejects
metadata/frame disagreements, unsupported families (even unclaimed roots),
duplicate root claims and cross-owner backings. It is not an unknown-provider
forwarder.

An edited live root may create a fresh package while a blocked root still needs
its original backing. Only live opaque claims grant restoration; historical
roots in that old backing cannot resurrect deleted entities. Current native
layer, appearance, linetype scale and visibility remain authoritative.

RAY/XLINE remain opaque IFCCAD entities without native geometry or finite bounds.
No synthetic endpoint or far-point bounding box is exported. Their typed CAD
geometry is reconstructed using DocumentSelection. Complex linetypes, selected
INSERTs, automatic block-closure copying and raw/private codec data remain outside
this adapter's coverage. Keep `mline-pilot` enabled for this route; feature/API
renaming is a separate compatibility change.
