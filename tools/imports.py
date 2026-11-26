import struct,sys
b=open(sys.argv[1],'rb').read()
def u16(o): return struct.unpack_from('<H',b,o)[0]
def u32(o): return struct.unpack_from('<I',b,o)[0]
e=u32(0x3c); coff=e+4; nsec=u16(coff+2); optsz=u16(coff+16); opt=coff+20
pe32p = u16(opt)==0x20b
ddoff=opt+(112 if pe32p else 96)
impva=u32(ddoff+8); impsz=u32(ddoff+12)
secs=[]
so=opt+optsz
for i in range(nsec):
    o=so+i*40; secs.append((u32(o+12),u32(o+8),u32(o+20),u32(o+16)))
def va2off(va):
    for v,vs,r,rs in secs:
        if v<=va<v+max(vs,rs): return va-v+r
    return None
io=va2off(impva); out={}
i=0
while True:
    o=io+i*20
    oft=u32(o); name=u32(o+12); ft=u32(o+16)
    if name==0 and ft==0: break
    no=va2off(name); dll=b[no:b.find(b'\0',no)].decode()
    thunk = oft if oft else ft
    to=va2off(thunk); names=[]
    j=0
    while True:
        v=u32(to+j*4)
        if v==0: break
        if not (v & 0x80000000):
            fo=va2off(v+2); names.append(b[fo:b.find(b'\0',fo)].decode())
        j+=1
    out[dll]=names
    i+=1
for d,n in out.items():
    if 'WINUSB' in d.upper() or 'HID' in d.upper():
        print(d, '->', n)
