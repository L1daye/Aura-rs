import struct, sys, os, json

def u16(b,o): return struct.unpack_from('<H',b,o)[0]
def u32(b,o): return struct.unpack_from('<I',b,o)[0]
def u64(b,o): return struct.unpack_from('<Q',b,o)[0]

def analyze(path):
    b = open(path,'rb').read()
    r = {'path':path,'size':len(b)}
    if b[:2] != b'MZ': r['err']='not PE'; return r
    e = u32(b,0x3c)
    if b[e:e+4] != b'PE\0\0': r['err']='no PE sig'; return r
    coff = e+4
    mach = u16(b,coff); nsec = u16(b,coff+2); tds = u32(b,coff+4)
    optsz = u16(b,coff+16); chars = u16(b,coff+18)
    opt = coff+20
    magic = u16(b,opt)
    pe32p = magic == 0x20b
    r.update(machine={0x14c:'x86',0x8664:'x64',0xaa64:'arm64'}.get(mach,hex(mach)),
             sections=nsec, timestamp=tds, subsystem=u16(b,opt+68),
             dll=bool(chars & 0x2000), pe32plus=pe32p)
    # data directories
    ddoff = opt + (112 if pe32p else 96)
    dirs = {}
    names = ['export','import','resource','exception','security','reloc','debug','arch','globalptr','tls','loadcfg','boundimport','iat','delayimport','clr','reserved']
    for i,n in enumerate(names):
        va = u32(b,ddoff+i*8); sz = u32(b,ddoff+i*8+4)
        if va or sz: dirs[n]=(va,sz)
    r['dirs']=dirs
    # sections
    secoff = opt+optsz
    secs=[]
    for i in range(nsec):
        o = secoff+i*40
        nm = b[o:o+8].rstrip(b'\0').decode('latin1')
        vsz=u32(b,o+8); va=u32(b,o+12); rsz=u32(b,o+16); raw=u32(b,o+20)
        secs.append({'name':nm,'va':va,'vsz':vsz,'raw':raw,'rsz':rsz})
    r['sections_list']=secs
    def off2va(x): return x
    def va2off(va):
        for s in secs:
            if s['va'] <= va < s['va']+max(s['vsz'],s['rsz']):
                return va - s['va'] + s['raw']
        return None
    # CLR header -> .NET
    if 'clr' in dirs:
        c = va2off(dirs['clr'][0])
        if c is not None:
            mdrva = u32(b, c+8)
            flags = u32(b, c+16)
            r['dotnet']={'md_rva':mdrva,'flags':hex(flags)}
            mo = va2off(mdrva)
            if mo is not None:
                # metadata root: BSJB
                if b[mo:mo+4]==b'BSJB':
                    verlen = u32(b,mo+12)
                    ver = b[mo+16:mo+16+verlen].rstrip(b'\0').decode('latin1')
                    r['dotnet']['runtime']=ver
    # imports
    if 'import' in dirs:
        io = va2off(dirs['import'][0])
        dlls=[]
        if io is not None:
            i=0
            while True:
                o=io+i*20
                if o+20>len(b): break
                oft=u32(b,o); name=u32(b,o+12); ft=u32(b,o+16)
                if name==0 and ft==0: break
                no=va2off(name)
                if no is None: break
                end=b.find(b'\0',no)
                dlls.append(b[no:end].decode('latin1'))
                i+=1
        r['import_dlls']=dlls
    # exports
    if 'export' in dirs:
        eo = va2off(dirs['export'][0])
        if eo is not None:
            nnames=u32(b,eo+24); namesrva=u32(b,eo+32)
            no=va2off(namesrva)
            exps=[]
            for i in range(min(nnames,400)):
                nr=u32(b,no+i*4); so=va2off(nr)
                if so is None: break
                en=b.find(b'\0',so)
                exps.append(b[so:en].decode('latin1'))
            r['exports']=exps
    return r

for p in sys.argv[1:]:
    print(json.dumps(analyze(p), indent=1, ensure_ascii=False))
