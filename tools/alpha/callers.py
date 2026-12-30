"""Who calls or jumps to an address: callers.py ADDRESS..."""
import sys
c=open('dumps/code','rb').read()
W=lambda a:int.from_bytes(c[a:a+2],'big')
for x in sys.argv[1:]:
  t=int(x,16);r=[]
  for a in range(0x2000,0xc0000,2):
    if W(a) in(0x6100,0x6000,0x6700,0x6600,0x6a00,0x6b00) and a+2+int.from_bytes(c[a+2:a+4],'big',signed=True)==t:r.append(hex(a))
    if 0x60<=W(a)>>8<=0x6f and W(a)&255 and a+2+int.from_bytes(c[a+1:a+2],'big',signed=True)==t:r.append(hex(a)+'s')
    if W(a) in(0x4eb9,0x4ef9) and int.from_bytes(c[a+2:a+6],'big')==t:r.append(hex(a)+'j')
  print(x,r)
