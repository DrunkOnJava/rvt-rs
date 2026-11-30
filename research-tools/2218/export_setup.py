"""#2218 step 2: the IFC export setups a .rvt stores (JSON in a partition, UTF-16), and their georeferencing keys.
Usage: export_setup.py RVT"""
import json, os, re, sys
import olefile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rvtstream import partition
ole = olefile.OleFileIO(sys.argv[1])
for entry in ole.listdir(streams=True):
    if entry[0] != "Partitions" or len(entry) != 2:
        continue
    buf, _ = partition(ole, "/".join(entry))
    for m in re.finditer(rb"\{\x00\"\x00(?:[\x20-\x7e]\x00|\n\x00|\r\x00|\t\x00){40,}", buf):
        text = m.group().decode("utf-16-le")
        end = text.rfind("}")
        try:
            setup = json.loads(text[: end + 1])
        except ValueError:
            continue
        if not isinstance(setup, dict):
            continue
        keys = {k: v for k, v in setup.items() if re.search(r"Geo|Site|Coord|CRS|EPSG|Elevation|Name|IFCVersion", k)}
        print(f"{'/'.join(entry)} @ {m.start()}: {len(setup)} keys; " + json.dumps(keys)[:900])
