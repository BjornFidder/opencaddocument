# Independent V4 fixtures

Run `python make_fixtures.py` with Python 3 (standard library only). The author does not consume Rust writer output. Maps use named model fields, externally tagged EntityType variants, and float64 (0xcb) geometry; legacy context scale remains u64 bits. Ray uses WCS [2,3,4], unit X. Circle uses OCS [2,3,4], normal [0,1,0], radius 2.5 and negative-zero thickness. Both deliberately describe a missing layer. The complete dependency ledger remains validated on read.

Model schema: acadrust-leaf-1; reviewed provider acadrust b4406bf5f00f113e8580e32c3ff8095b1d1bf322. Frames retain the OCADSEL header, version4, kind1, and a big-endian u32 body length.

Also qualified against acadrust c978b989a9f218e281cf923ce1d2668ee4640bd7. The retained entity/type/handle-census sources are unchanged from the authoring revision.
