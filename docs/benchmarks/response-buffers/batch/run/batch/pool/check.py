import os, mmap, struct,runpy
m=mmap.mmap(os.open('os/logs/ffi.bin',os.O_RDWR),0)
try:
 struct.pack_into('<q',m,60104,1)
 start=struct.unpack_from('<q',m,1205*16+8)[0]
 runpy.run_path('batch/pool/secured.py')
 end=struct.unpack_from('<q',m,1205*16+8)[0]
 print('Native pages during check',end-start)
 assert end-start>=80
finally:
 struct.pack_into('<q',m,60104,0)
