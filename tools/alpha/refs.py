"""Where the program uses a field: refs.py FIELD... (hexadecimal, from the player or the board)."""
import sys,re
from capstone import *
c=open('dumps/code','rb').read()
md=Cs(CS_ARCH_M68K,CS_MODE_M68K_000)
for a in sys.argv[1:]:
    neg=a.startswith('-'); f=int(a.lstrip('-'),16); w=(-f if neg else f)&0xffff; name=('-$%x('%f if neg else '$%x('%f)
    pat=w.to_bytes(2,'big'); i=c.find(pat,0x400); print('==',a)
    while i!=-1 and i<0x98000:
        if i%2==0:
            for b in (2,4,6,8):
                x=next(md.disasm(c[i-b:i+8],i-b,1),None)
                if x and name in x.op_str and x.size>=b+2: print(hex(i-b),x.mnemonic,x.op_str);break
        i=c.find(pat,i+1)
