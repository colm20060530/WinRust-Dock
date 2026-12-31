"""Reject missing, stale or duplicated components before signing a WinRust installer."""
from pathlib import Path
import sys


def verify(image: bytes, root: Path) -> None:
    entries = (root / "payload.txt").read_text(encoding="utf-8-sig").splitlines()
    names = [line.split("=", 1)[0].strip() for line in entries
             if line.strip() and not line.lstrip().startswith("#")]
    if not names or len(set(n.casefold() for n in names)) != len(names):
        raise ValueError("Empty payload list or duplicate component name")
    for name in names:
        data = (root / "payload" / name).read_bytes()
        if not data.startswith(b"MZ"):
            raise ValueError(f"Invalid executable: {name}")
        count = image.count(data)
        if count != 1:
            raise ValueError(f"{name}: expected exactly one matching copy, found {count}")
    print(f"Verified {len(names)} embedded components, one copy each")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).read_bytes(), Path(__file__).resolve().parents[1])
