"""Verify the packaged app and browser icon resources against the Darkwolf ICO."""
import ctypes
from ctypes import wintypes
from pathlib import Path
import struct
import sys

if sys.platform != 'win32' or len(sys.argv) != 3:
    raise SystemExit('Usage on Windows: verify-windows-icons.py <stage> <icon.ico>')

stage = Path(sys.argv[1]).resolve()
ico = Path(sys.argv[2]).read_bytes()
reserved, kind, count = struct.unpack_from('<HHH', ico)
if reserved or kind != 1 or not count:
    raise SystemExit('Invalid source icon')
images = []
for index in range(count):
    *attributes, size, offset = struct.unpack_from('<BBBBHHII', ico, 6 + index * 16)
    images.append((tuple(attributes), ico[offset:offset + size]))

kernel = ctypes.WinDLL('kernel32', use_last_error=True)
kernel.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
kernel.LoadLibraryExW.restype = wintypes.HMODULE
kernel.FindResourceExW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD]
kernel.FindResourceExW.restype = wintypes.HANDLE
kernel.LoadResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
kernel.LoadResource.restype = wintypes.HANDLE
kernel.LockResource.argtypes = [wintypes.HANDLE]
kernel.LockResource.restype = ctypes.c_void_p
kernel.SizeofResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
kernel.SizeofResource.restype = wintypes.DWORD
kernel.FreeLibrary.argtypes = [wintypes.HMODULE]

def resource(module, resource_type, name, language):
    name_pointer = (ctypes.cast(ctypes.c_wchar_p(name), ctypes.c_void_p)
                    if isinstance(name, str) else ctypes.c_void_p(name))
    found = kernel.FindResourceExW(module, ctypes.c_void_p(resource_type), name_pointer, language)
    if not found:
        raise ctypes.WinError(ctypes.get_last_error())
    size = kernel.SizeofResource(module, found)
    loaded = kernel.LoadResource(module, found)
    pointer = kernel.LockResource(loaded)
    if not size or not pointer:
        raise ctypes.WinError(ctypes.get_last_error())
    return ctypes.string_at(pointer, size)

for filename, name, language in (
    ('Darkwolf.exe', 1, 0), ('darkwolf-updater.exe', 1, 0),
    ('chrome.exe', 'IDR_MAINFRAME', 1033), ('chrome.dll', 101, 1033),
):
    # Load resources as data without executing the browser binary.
    module = kernel.LoadLibraryExW(str(stage / filename), None, 0x2)
    if not module:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        group = resource(module, 14, name, language)
        if struct.unpack_from('<HHH', group) != (0, 1, count):
            raise SystemExit(f'{filename}: icon group mismatch')
        for index, (attributes, data) in enumerate(images):
            *actual, size, icon_id = struct.unpack_from('<BBBBHHIH', group, 6 + index * 14)
            if tuple(actual) != attributes or size != len(data) or resource(module, 3, icon_id, language) != data:
                raise SystemExit(f'{filename}: icon image {index} mismatch')
        print(f'Verified Darkwolf icon in {filename}', flush=True)
    finally:
        kernel.FreeLibrary(module)
