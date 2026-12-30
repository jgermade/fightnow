"""What changes of a player in each step of a recording: changes.py NAME STEP 400|800|c00 [COUNT]."""
import sys
n,i,p=sys.argv[1],int(sys.argv[2]),int(sys.argv[3],16)
c=int(sys.argv[4]) if len(sys.argv)>4 else 2
b=open('dumps/alpha-steps-moves-%s.bin'%n,'rb').read()
REC=4+0x1400+24*30+52
g=lambda j:b[j*REC+4+p:j*REC+4+p+0x400]
for j in range(i-c+1,i+1):
    a,z=g(j-1),g(j)
    print(j,' '.join('%x:%02x>%02x'%(k,a[k],z[k]) for k in range(0x400) if a[k]!=z[k]))
r=g(i)
print(' '.join('%x:%02x'%(k,r[k]) for k in range(0x200,0x250) if r[k]))
