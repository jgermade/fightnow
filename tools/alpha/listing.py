#!/usr/bin/env python3
"""Lists a part of the 68000 program of Street Fighter Alpha 3, to read what a move does.

Usage: tools/alpha/listing.py [--plain] CODE FROM TO    (addresses in hexadecimal)

CODE is made with `fightnow-viewer program roms/sfa3.zip CODE DATA`. Without --plain, what each move repeats is folded into
a word (STEP, SHOW 12, NEXT...), and `@name` is a field of the player: NAMES and CALLS have them. Addresses are written only
where something jumps to, with the parts of the move that start there. It needs Python's capstone.
What it writes comes from the ROM: keep it in dumps/ or .tmp/, and never commit it.
"""
import os
import re
import sys

from capstone import CS_ARCH_M68K, CS_MODE_M68K_000, Cs

plain = "--plain" in sys.argv
arguments = [a for a in sys.argv[1:] if a != "--plain"]
if len(arguments) != 3:
    sys.exit(__doc__)
b = open(arguments[0], "rb").read()
A, E = (int(a, 16) for a in arguments[1:])
md = Cs(CS_ARCH_M68K, CS_MODE_M68K_000)

if plain:
    while A < E:
        i = next(md.disasm(b[A : A + 12], A, 1), None)
        print(f"{A:06x} {i.mnemonic} {i.op_str}" if i else f"{A:06x} dc.w ${b[A : A + 2].hex()}")
        A += i.size if i else 2
    sys.exit()

# Fields of a player, by where they are.
NAMES = {'2b':'char','132':'style','82':'STR','81':'KICK','80':'LOW','7':'sub','33':'fl','35':'mark','83':'DIR','c':'?','b':'flip','2c9':'want','a9':'atk','21c':'dist','10':'x','14':'y','40':'vx','44':'vy','48':'ax','4c':'ay','31':'AIR','3c':'way','125':'CPU','5b':'HITOK','2c8':'crouch','20a':'20a','64':'floor','371':'stick','378':'press','372':'held','6':'act'}
# Routines, by address.
CALLS = {'2a710':'ANIM4','2a75e':'ANIMown','2a758':'ANIM3','2a708':'ANIMc','2ef6c':'GAIN','2aebc':'CLR','2f5ac':'NORMAL','2a7ea':'STEP','2baf2':'STAND','2bb26':'CROUCH','2b1fc':'BTN','38e4':'SND','2aa08':'FALL','369c':'LANDSND','2ef54':'?ef54'}
CALLS.update({'20674':'SND1','2068c':'SND2','2f6f8':'CPUCANCEL','2e35a':'OTHER.23f=5','80e8e':'DUST','2f9be':'PUT','2fcd4':'FLASHEND'})

def fix(s):
    s=re.sub(r'\$([0-9a-f]+)\(a6\)',lambda m:'@'+NAMES.get(m[1],m[1]),s)
    s=re.sub(r'\$([0-9a-f]+)(\.l|\(pc\))?(?![0-9a-f(])',lambda m:CALLS.get(m[1],'$'+m[1]),s)
    return s.replace('#$','#').replace('.b ',' ').replace('jsr ','call ').replace('jmp ','goto ').replace('addq','add').replace('bsr.w','call').replace('bra.w','goto').replace('bra.b','goto')

W=lambda a:int.from_bytes(b[a:a+2],'big'); L=lambda a:int.from_bytes(b[a:a+4],'big',signed=True)
def hx(v): return ('-' if v<0 else '')+'%x'%abs(v)

# Goes through the code, and finds the tables of jumps and of data on the way.
out=[];targets={};tables={};data={}
a=A
while a<E:
    if a in tables:
        n=tables[a]; t=[a+W(a+2*k) for k in range(n)]
        for k,x in enumerate(t): targets.setdefault(x,[]).append('P%x'%(2*k))
        out.append((a,'TABLE '+' '.join('%x'%(x&0xffff) for x in t))); a+=2*n; continue
    if a in data:
        k,n=data[a]
        if n is None:
            nxt=[t for t in list(targets)+list(tables)+[d for d in data if d!=a] if t>a]
            u={'l':4,'w':2,'b':1}[k]; n=max(1,(min(nxt+[a+0x40])-a)//u)
        if k=='l': out.append((a,'DATAl '+' '.join(hx(L(a+4*i)) for i in range(n)))); a+=4*n
        elif k=='w': out.append((a,'DATAw '+' '.join('%x'%W(a+2*i) for i in range(n)))); a+=2*n
        else: out.append((a,'DATAb '+b[a:a+n].hex(' '))); a+=n+(n&1)
        continue
    i=next(md.disasm(b[a:a+12],a,1),None)
    if i is None: out.append((a,'dw%s'%b[a:a+2].hex())); a+=2; continue
    m=re.search(r'\$([0-9a-f]+)\(pc, d(\d)\.w\)',i.op_str)
    if m:
        t=int(m[1],16)
        if i.mnemonic in('jmp','jsr'):
            f=W(t); n=f//2 if f<0x40 and f%2==0 else 2; tables[t]=n
        elif t>=a and t not in tables:
            k={'l':'l','w':'w','b':'b'}[i.mnemonic[-1]]
            if not any(t>d and t<d+{'l':4,'w':2,'b':1}[data[d][0]]*(data[d][1] or 1) for d in data): data.setdefault(t,(k,None))
    m=re.match(r'\$([0-9a-f]+)$',i.op_str.split(', ')[-1])
    if i.mnemonic[0]=='b' and m and i.mnemonic[:2] not in('bt','bs','bc') or i.mnemonic in('bcs.b','bcs.w','bcc.b','bcc.w') or i.mnemonic[:3]in('bra','dbr'):
        t=int(m[1],16)
        if A<=t<E: targets.setdefault(t,[]).append('*')
    s=fix(i.mnemonic+' '+i.op_str)
    out.append((a,s)); a+=i.size
    # size of data: up to the next target or data
    if a in data and data[a][1] is None:
        nxt=[t for t in list(targets)+list(tables)+[d for d in data if d!=a] if t>a]
        end=min(nxt+[a+0x40]); u={'l':4,'w':2,'b':1}[data[a][0]]
        data[a]=(data[a][0],max(1,(end-a)//u))
lines=[]
for a,s in out: lines.append((('\n%x[%s] '%(a&0xffff,','.join(sorted(set(targets[a]))))) if a in targets else '')+s)
t='; '.join(lines)

# What is repeated: first the short idioms, and then those made of them.
R=[(r'move\.l @vx, d0; add\.l d0, @x(?![\w])','X+=VX'),(r'move\.l @vy, d0; add\.l d0, @y(?![\w])','Y+=VY'),(r'move\.l @ax, d0; add\.l d0, @vx','VX+=AX'),(r'move\.l @ay, d0; add\.l d0, @vy','VY+=AY'),
(r'move @sub, d0; move\.w \$\w+\(pc, d0\.w\), d1; goto \$\w+\(pc, d1\.w\); ',''),
(r'moveq #([0-9a-f]+), d0; goto ANIM3',r'SHOW \1'),(r'moveq #([0-9a-f]+), d0; goto ANIMc',r'SHOWc \1'),
(r'add #2, @sub','NEXT'),(r'move #([0-9a-f]+), @sub',r'PART \1'),
(r'(moveq #0, d0; )?move @STR, d0; lsr #1, d0; add #([0-9a-f]+), d0; call GAIN',r'GAIN S/2+\2'),(r'moveq #([0-9a-f]+), d0; call GAIN',r'GAIN \1'),
(r'(moveq #0, d0; )?move @STR, d0; lsr #1, d0; addi? #([0-9a-f]+), d0; goto ANIM3',r'SHOW S/2+\2'),
(r'move @STR, d(\d); ext\.w d\1; lsl\.w #(\d), d\1',r'd\1=STR<<\2'),
(r'move\.l #([0-9a-f]{8}), ',lambda m:'mvl #'+hx(int(m[1],16)-(1<<32)),),(r'move\.l #([0-9a-f]+), ',r'mvl #\1 '),
(r'move #1, @ce','CE=1'),(r'clr @ce','CE=0'),(r'call STEP','STEP'),(r'goto STEP','STEP.'),
(r'tst @flip; bne \$\w+; neg\.l d0; ?\n?(\w+\[\*\] )?','d0=ahead; '),(r'tst @flip; bne \$\w+; neg\.w d0; ?\n?(\w+\[\*\] )?','d0=ahead; '),
(r'\$([0-9a-f])([0-9a-f]{4})(?![0-9a-f])',lambda m:m[2] if m[1]=='%x'%(A>>16) else '$'+m[1]+m[2]),(r'clr @AIR; ',' AIR=0; '),(r'move #1, @AIR','AIR=1'),
(r'moveq','mvq'),(r'move\.l','mvl'),(r'move\.w','mvw'),(r'move ','mv '),(r'btst\.l','btst')]
for p,r in R: t=re.sub(p,r,t)
def cast(t):
    o=[]
    for x in t.split('; '):
        if re.search(r'@(flip|e|\?|26|x|y|59|5a|3e|STR), \$\w+\(a4\)|mvw a6, \$36|mvw a4, @a4',x): continue
        if x.strip(): o.append(re.sub(r'\(a4\)','',x))
    return ' '.join(o)
E2=[
(r'call [$]1c1c8; beq(?:\.w)? (\w+); add #1, \(a4\); ((?:(?!call [$]1c1c8|\n).)*?)add #1, @238',lambda m:'CAST{'+cast(m[2])+'}'),
(r'mvl @vx, d0; d0=ahead; add\.l d0, @x; VX\+=AX','XA'),
(r'mvl @vx, d0; d0=ahead; add\.l d0, @x','XV'),
(r'mvw @floor, d0; cmp\.w @y, d0','FL?'),
(r'mvq #ff, d0; tst @3f; beq \w+; mvq #1, d0; \n\w+\[[^\]]*\] mv d0, @ab','FREEZE'),
(r'(clr @ab; )?call FLASHEND; tst @3f; bne \w+; mv @STR, d0; lsr #1, d0; \n\w+\[\*\] mv (\w+)\(pc, d0\.w\), @25d; (\n\w+\[\*\] )?',lambda m:('UN' if m[1] else 'un')+'FREEZE+SAFE %s; '%m[2]),
(r'mvq #\w+, d0; mvq #\w+, d1; (call|goto) \\S*2e36',''),
(r'mvw d0, @y; mvq #0, d0; mvw d0, @16; (?:mv d0, @AIR|clr @AIR)','LANDW'),
(r'mvw @floor, @y; clr\.w @16;  AIR=0','LANDW'),
(r' AIR=0; mvw d0, @y','LANDF'),
(r'X\+=VX; Y\+=VY; VY\+=AY','FREE'),
(r'Y\+=VY; VY\+=AY','YV'),
(r'(mvq #0, d0; )?mv @STR, d0; add\.w d0, d0; (add\.w d0, d0; )?',lambda m:'d0=STR*%d; '%(4 if m[2] else 2)),
(r'mv @aa, d0; mvw \w+\(pc, d0\.w\), d1; goto \w+\(pc, d1\.w\); ',''),
*(() if os.environ.get('SOUNDS') else ((r'call LANDSND; ?',''),(r'call DUST; ?',''),(r'call SND1; ?',''),(r'mvq #\w+, d0; call SND; ?',''))),  # with SOUNDS, they stay
(r'call SND2; ?','THREAT; '),
(r'tst @fl; bpl(\.w)? ','ifPlaying '),(r'tst @fl; bmi(\.w)? ','ifOver '),
(r'tst @mark; beq(\.w)? ','ifNoMark '),(r'tst @mark; bne(\.w)? ','ifMark '),
(r'call OTHER.23f=5; goto STAND','SAVESTAND'),
(r'call [$]804da; call [$]2f53c','SPEND'),(r'call [$]2f53c','SPEND'),
]
for p,r in E2: t=re.sub(p,r,t)
print(t)
