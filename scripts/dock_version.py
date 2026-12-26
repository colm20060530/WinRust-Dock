"""Stamp the private build after linking and before embedding its payload."""
from pathlib import Path
import ctypes as c,struct,subprocess,sys,tempfile
from ctypes import wintypes as w
k=c.WinDLL('kernel32',use_last_error=True)
start=k.BeginUpdateResourceW
start.argtypes=[w.LPCWSTR,w.BOOL];start.restype=w.HANDLE
write=k.UpdateResourceW
write.argtypes=[w.HANDLE,c.c_void_p,c.c_void_p,w.WORD,c.c_void_p,w.DWORD]
end=k.EndUpdateResourceW
end.argtypes=[w.HANDLE,w.BOOL]
rc=r'D:\Windows Kits\10\bin\10.0.19041.0\x64\rc.exe'
import shutil
rc=shutil.which('rc.exe') or rc
def stamp(exe,tmp):
 name=exe.name
 code=f'''LANGUAGE 9,1
1 VERSIONINFO
FILEVERSION 1,0,2,0
PRODUCTVERSION 1,0,2,0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "WinRust Dock - {exe.stem}"
   VALUE "ProductName", "WinRust Dock"
   VALUE "FileVersion", "1.0.2"
   VALUE "ProductVersion", "1.0.2"
   VALUE "OriginalFilename", "{name}"
   VALUE "LegalCopyright", "WinRust contributors - MIT OR Apache-2.0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
'''
 (tmp/'v.rc').write_text(code,encoding='ascii')
 subprocess.run([rc,'/nologo','v.rc'],cwd=tmp,check=True)
 res=(tmp/'v.res').read_bytes()
 n,h=struct.unpack_from('<II',res,32)
 data=res[32+h:32+h+n]
 assert len(data)==n and n>100
 obj=start(str(exe.resolve()),False)
 if not obj:raise c.WinError(c.get_last_error())
 if not write(obj,16,1,1033,data,n):
  err=c.get_last_error();end(obj,True);raise c.WinError(err)
 if not end(obj,False):raise c.WinError(c.get_last_error())
with tempfile.TemporaryDirectory(dir=Path.cwd().parent) as tmp:
 for arg in sys.argv[1:]:stamp(Path(arg),Path(tmp))

