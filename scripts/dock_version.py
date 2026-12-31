"""Stamp WinRust components and verify the final installer before signing."""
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
# Preserve the application's DPI, compatibility and common-controls declarations.
k.LoadLibraryExW.restype=k.FindResourceW.restype=k.LoadResource.restype=k.LockResource.restype=c.c_void_p
def administrator_manifest(exe):
 import re
 h=c.c_void_p(k.LoadLibraryExW(str(exe.resolve()),None,0x22))
 if not h:raise c.WinError(c.get_last_error())
 try:
  r=c.c_void_p(k.FindResourceW(h,1,24))
  if r:
   data=c.string_at(k.LockResource(c.c_void_p(k.LoadResource(h,r))),k.SizeofResource(h,r))
   xml=data.decode('utf-8-sig').rstrip('\x00')
  else:
   xml='<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"></assembly>'
 finally:
  k.FreeLibrary(h)
 level='<requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>'
 if '<requestedExecutionLevel' in xml:
  xml=re.sub(r'<requestedExecutionLevel\b[^>]*/>',level,xml)
 else:
  assert '<trustInfo' not in xml and '</assembly>' in xml
  trust='<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>'+level+'</requestedPrivileges></security></trustInfo>'
  xml=xml.replace('</assembly>',trust+'</assembly>')
 if xml.count(level)!=1:raise ValueError(exe)
 return xml.encode('utf-8')

def stamp(exe,tmp):
 name=exe.name
 code=f'''LANGUAGE 9,1
1 VERSIONINFO
FILEVERSION 1,0,12,0
PRODUCTVERSION 1,0,12,0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "WinRust Dock - {exe.stem}"
   VALUE "ProductName", "WinRust Dock"
   VALUE "FileVersion", "1.0.12"
   VALUE "ProductVersion", "1.0.12"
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
 if Path(rc).is_file():
  subprocess.run([rc,'/nologo','v.rc'],cwd=tmp,check=True)
 else:
  subprocess.run(['windres.exe','-i','v.rc','-O','res','-o','v.res'],cwd=tmp,check=True)
 res=(tmp/'v.res').read_bytes()
 n,h=struct.unpack_from('<II',res,32)
 data=res[32+h:32+h+n]
 assert len(data)==n and n>100
 manifest=administrator_manifest(exe)
 obj=start(str(exe.resolve()),False)
 if not obj:raise c.WinError(c.get_last_error())
 if not write(obj,24,1,1033,manifest,len(manifest)) or not write(obj,16,1,1033,data,n):
  err=c.get_last_error();end(obj,True);raise c.WinError(err)
 if not end(obj,False):raise c.WinError(c.get_last_error())
with tempfile.TemporaryDirectory(dir=Path.cwd().parent) as tmp:
 for arg in sys.argv[1:]:
  exe=Path(arg)
  stamp(exe,Path(tmp))
  if exe.name.casefold() == "winrust.exe":
   from verify_payload import verify
   verify(exe.read_bytes(),Path(__file__).resolve().parents[1])

