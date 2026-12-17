"""Replace icon groups in a Windows executable using the supplied ICO."""
import ctypes
from ctypes import wintypes
from pathlib import Path
import struct
import sys

if sys.platform != 'win32' or len(sys.argv) not in (3,4):
    raise SystemExit('Usage on Windows: set-windows-icon.py executable icon.ico [--chromium]')
chromium = len(sys.argv) == 4 and sys.argv[3] == '--chromium'
if len(sys.argv) == 4 and not chromium: raise SystemExit('Unknown option')
exe, ico = map(lambda p: Path(p).resolve(), sys.argv[1:3])
data = ico.read_bytes()
reserved, kind, count = struct.unpack_from('<HHH', data)
if reserved or kind != 1 or not count:
    raise ValueError('Invalid ICO')
entries = [struct.unpack_from('<BBBBHHII',data,6+16*i) for i in range(count)]
kernel = ctypes.WinDLL('kernel32',use_last_error=True)
kernel.BeginUpdateResourceW.argtypes = [wintypes.LPCWSTR,wintypes.BOOL]
kernel.BeginUpdateResourceW.restype = wintypes.HANDLE
kernel.UpdateResourceW.argtypes = [wintypes.HANDLE,ctypes.c_void_p,ctypes.c_void_p,wintypes.WORD,ctypes.c_void_p,wintypes.DWORD]
kernel.UpdateResourceW.restype = wintypes.BOOL
kernel.EndUpdateResourceW.argtypes = [wintypes.HANDLE,wintypes.BOOL]
kernel.EndUpdateResourceW.restype = wintypes.BOOL
handle = kernel.BeginUpdateResourceW(str(exe),False)
if not handle: raise ctypes.WinError(ctypes.get_last_error())
language = 1033 if chromium else 0
group_name = ctypes.c_wchar_p('IDR_MAINFRAME') if chromium else None
def update(kind, ident, payload):
    buf = ctypes.create_string_buffer(payload)
    if not kernel.UpdateResourceW(handle,kind,ident,language,buf,len(payload)):
        raise ctypes.WinError(ctypes.get_last_error())
try:
    group = bytearray(struct.pack('<HHH',0,1,count))
    for i,(w,h,colors,r,planes,bits,size,offset) in enumerate(entries):
        if offset+size > len(data): raise ValueError('Truncated ICO')
        ident = 30000+i
        update(3,ident,data[offset:offset+size])
        group.extend(struct.pack('<BBBBHHIH',w,h,colors,r,planes,bits,size,ident))
    update(14,ctypes.cast(group_name,ctypes.c_void_p) if chromium else 1,bytes(group))
except BaseException:
    kernel.EndUpdateResourceW(handle,True)
    raise
if not kernel.EndUpdateResourceW(handle,False):
    raise ctypes.WinError(ctypes.get_last_error())
print('Embedded icon in',exe)
