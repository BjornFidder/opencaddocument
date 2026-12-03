"""Independent V4 fixture author; Python standard library only, no Rust output."""
import struct, hashlib
from pathlib import Path

def pack(x):
    if x is None: return b'\xc0'
    if isinstance(x,bool): return bytes([0xc3 if x else 0xc2])
    if isinstance(x,float): return b'\xcb'+struct.pack('>d',x)
    if isinstance(x,int):
        if -32<=x<128: return bytes([x&255])
        return b'\xcf'+struct.pack('>Q',x) if x>=0 else b'\xd3'+struct.pack('>q',x)
    if isinstance(x,str):
        b=x.encode();return (bytes([0xa0+len(b)]) if len(b)<32 else b'\xd9'+bytes([len(b)]))+b
    if isinstance(x,list): return bytes([0x90+len(x)])+b''.join(map(pack,x))
    if isinstance(x,dict):
        n=len(x);return (bytes([0x80+n]) if n<16 else b'\xde'+struct.pack('>H',n))+b''.join(pack(k)+pack(v) for k,v in x.items())
    raise ValueError(x)

def vector(x,y,z): return dict(x=float(x),y=float(y),z=float(z))
def key(kind,handle): return dict(kind=kind,handle=handle)
def common():
    return dict(handle=16,layer='0',layer_handle=None,color='ByLayer',line_weight='ByLayer',linetype='ByLayer',linetype_handle=None,
      linetype_scale=1.0,transparency='by_layer',color_name=None,invisible=False,extended_data=dict(records=[]),reactors=[],
      xdictionary_handle=None,owner_handle=5,color_book_handle=None,full_visual_style_handle=None,face_visual_style_handle=None,
      edge_visual_style_handle=None,material_flags=0,material_handle=None,shadow_flags=0,plotstyle_flags=0,plotstyle_handle=None,
      entity_mode=2,r12_metadata=None)
def requirement(slot,handle,name,disposition):
    return dict(source=key('entity',16),slot=[slot],source_handle=handle,source_name=name,disposition=disposition)
def fixture(family,geometry):
    geometry=dict(common=common(),**geometry)
    return dict(model_schema='acadrust-leaf-1',namespace='independent-v4',roots=[key('entity',16)],
      records=[dict(key=key('entity',16),payload=['entity',{family:geometry}])],
      requirements=[requirement('owner',5,'*Model_Space',['context','model_space']),
        requirement('layer',None,'0',['missing']),requirement('linetype',None,'ByLayer',['context','by_layer'])],
      report=[dict(source=key('entity',16),slot=['layer'],code='missing_dependency',message='layer absent')],
      context=dict(insertion_units=4,linetype_scale=0x3ff0000000000000,point_display=None))
if __name__=='__main__':
    for name,geometry in [('Ray',dict(base_point=vector(2,3,4),direction=vector(1,0,0))),
       ('Circle',dict(center=vector(2,3,4),radius=2.5,normal=vector(0,1,0),thickness=-0.0))]:
        body=pack(fixture(name,geometry));data=b'OCADSEL\0'+struct.pack('>HBI',4,1,len(body))+body
        path=Path(__file__).with_name(name.lower()+'.msgpack');path.write_bytes(data)
        print(path.name,len(data),hashlib.sha256(data).hexdigest())
