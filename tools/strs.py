import re, sys, os
def strings(path, n=5, wide=True):
    b=open(path,'rb').read()
    out=[]
    pat = re.compile(rb'[\x20-\x7e]{%d,}'%n)
    for m in pat.finditer(b):
        s=m.group().decode('latin1')
        out.append((m.start(),'A',s))
    if wide:
        patw = re.compile((rb'(?:[\x20-\x7e]\x00){%d,}'%n))
        for m in patw.finditer(b):
            s=m.group().replace(b'\x00',b'').decode('latin1')
            out.append((m.start(),'W',s))
    out.sort()
    return out
if __name__=='__main__':
    path=sys.argv[1]; n=int(sys.argv[2]) if len(sys.argv)>2 else 5
    for off,t,s in strings(path,n):
        print(f"{off:08x} {t} {s}")
