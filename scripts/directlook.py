"""Prepare the DirectLook runtime from the official v1.3.5 Windows x64 portable release."""
from pathlib import Path
import gzip, hashlib, sys, zipfile
src = Path(sys.argv[1])
if hashlib.sha256(src.read_bytes()).hexdigest() != "36dd7a4bacb038250134dc4ae70440381e5509d9f772e8ca731f799dfd6b97da":
    raise SystemExit("Unexpected RustyFiles archive")
root = Path(__file__).resolve().parents[1]
with zipfile.ZipFile(src) as archive:
    data = archive.read("current/rustyfiles.exe")
    (root / "DirectLook-LICENSE.txt").write_bytes(archive.read("current/LICENSE"))
    (root / "payload").mkdir(exist_ok=True)
    (root / "payload/directlook.gz").write_bytes(gzip.compress(data, compresslevel=6, mtime=0))
