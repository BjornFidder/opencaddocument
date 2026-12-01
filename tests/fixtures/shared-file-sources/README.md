# Native shared file source fixtures

`saved-font.ifcx` exercises retained native saved-picture font bindings. Its
MLeader label intentionally has no direct ATTDEF binding; ordinary stateless
CAD export diagnoses that label. It belongs to the dedicated preserving-context
and physical font tests in `ifcx_shared_file_sources.rs`, rather than the root
fixture set whose contract requires lossless stateless CAD cycles.
