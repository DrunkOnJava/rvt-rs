"""Time several rvt-ifc builds on one machine, in turn, and their peak memory. usage: try_speed.py ROUNDS NAME=BIN... -- MODEL...
NAME=python:DIR runs the wheel installed in DIR through this Python instead."""
import ctypes, os, subprocess, sys, tempfile, time

rounds = int(sys.argv[1])
split = sys.argv.index("--")
builds = [a.split("=", 1) for a in sys.argv[2:split]]
models = sys.argv[split + 1 :]
flags = [
    ("everything", []),
    ("--no-saved-meshes", ["--no-saved-meshes"]),
    ("--no-saved-meshes --no-reinforcement", ["--no-saved-meshes", "--no-reinforcement"]),
]
out = os.path.join(tempfile.mkdtemp(), "model.ifc")
WHEEL = "import sys; sys.path.insert(0, sys.argv[1]); import rvt; open(sys.argv[3], 'w', encoding='utf-8').write(rvt.rvt_to_ifc(sys.argv[2]))"


class Counters(ctypes.Structure):
    _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32), ("peak", ctypes.c_size_t)] + [
        (f"other{i}", ctypes.c_size_t) for i in range(7)
    ]


def run(binary, model, extra):
    wheel = binary.startswith("python:")
    if wheel and extra:
        return None
    command = [sys.executable, "-c", WHEEL, binary[7:], model, out] if wheel else [binary, model, "-o", out, *extra]
    started = time.perf_counter()
    with open(os.devnull, "w") as null:
        process = subprocess.Popen(command, stdout=null, stderr=null)
        if os.name == "nt":
            code = process.wait()
            took = time.perf_counter() - started
            held = Counters(cb=ctypes.sizeof(Counters))
            ctypes.windll.kernel32.K32GetProcessMemoryInfo(
                ctypes.c_void_p(int(process._handle)), ctypes.byref(held), held.cb
            )
            peak = held.peak
        else:
            _, status, usage = os.wait4(process.pid, 0)
            took = time.perf_counter() - started
            code = process.returncode = os.waitstatus_to_exitcode(status)
            peak = usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
    return (took, peak / 2**20) if code == 0 else None


print(f"{os.cpu_count()} cores. Seconds: the shortest of {rounds} runs. In brackets the peak memory of that run, MB.\n")
print("| model | options | " + " | ".join(name for name, _ in builds) + " |")
print("|---|---|" + "---:|" * len(builds))
for model in models:
    run(builds[-1][1], model, [])  # the file into memory
    for label, extra in flags:
        times = {name: [] for name, _ in builds}
        for _ in range(rounds):
            for name, binary in builds:
                times[name].append(run(binary, model, extra))
        cells = []
        for name, _ in builds:
            read = [t for t in times[name] if t is not None]
            cells.append("%.2f (%.0f)" % min(read) if read else "-")
        print(f"| {os.path.basename(model)} | {label} | " + " | ".join(cells) + " |", flush=True)
