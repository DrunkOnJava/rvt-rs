"""Every f64 in a .rvt's partitions (read as the crate reads them) within a relative 1e-7 (absolute 1e-7 near 0) of
any named target. Usage: find_values.py RVT name=value ..."""
import os, sys
import numpy as np
import olefile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rvtstream import partition
rvt = sys.argv[1]
targets = [(a.split("=")[0], float(a.split("=")[1])) for a in sys.argv[2:]]
ole = olefile.OleFileIO(rvt)
for entry in ole.listdir(streams=True):
    if entry[0] != "Partitions" or len(entry) != 2:
        continue
    buf, _ = partition(ole, "/".join(entry))
    for align in range(8):
        n = (len(buf) - align) // 8
        if n <= 0:
            continue
        arr = np.frombuffer(buf, dtype="<f8", count=n, offset=align)
        for name, v in targets:
            tol = max(abs(v) * 1e-7, 1e-7)
            with np.errstate(invalid="ignore"):
                for k in np.nonzero(np.abs(arr - v) < tol)[0]:
                    print(f"{'/'.join(entry)} @ {align + 8 * int(k)}: {name} {float(arr[k])!r}")
