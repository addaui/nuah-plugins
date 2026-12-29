# SPDX-License-Identifier: Apache-2.0
# Runs code.py once: calls its `main(input, files)` if there is one, and writes what came of it for whoever started the room.
import errno, inspect, json, linecache, os, socket, stat, sys, threading, time, traceback, types, warnings

ANSWER, FILES, MOST = int(os.environ.pop("RUN_ANSWER")), int(os.environ.pop("RUN_FILES")), int(os.environ.pop("RUN_COUNT"))
# how kept code is run: `load` looks whether `main` is there, `call` does not go on without it
HOW = os.environ.pop("RUN_HOW", "")
# when the code itself began. The clock is taken now: the code may change what `time` says
clock, began = time.time, None
class Problem(Exception):
    def __init__(self, kind, says, kept=None):
        self.kind, self.says, self.kept = kind, says, kept or says

def plain(o):
    # numbers and lists of numpy and pandas
    for way in ("item", "tolist") if getattr(o, "size", 1) == 1 else ("tolist",):
        if hasattr(o, way): return getattr(o, way)()
    if hasattr(o, "to_dict"): return o.to_dict()
    if hasattr(o, "isoformat"): return o.isoformat()
    raise TypeError(f"{type(o).__name__} is not something JSON knows")
def content(v):
    if isinstance(v, str): return v.encode()
    if isinstance(v, (bytes, bytearray, memoryview)): return bytes(v)
    if hasattr(v, "getvalue"): return content(v.getvalue())
    if isinstance(v, os.PathLike): return open(v, "rb").read()
    raise Problem("files", f"A file is text or bytes, not {type(v).__name__}")
def left(given):
    all = {}
    for n in sorted(os.listdir("out")) if os.path.isdir("out") else []:
        at = os.path.join("out", n)
        if stat.S_ISREG(os.lstat(at).st_mode): all[n] = open(at, "rb").read(FILES + 1)
    for n, v in given.items():
        if "/" in n or n in ("", ".", ".."): raise Problem("files", "A file has a name, not a path")
        all[n] = content(v)
    if len(all) > MOST: raise Problem("files", f"At most {MOST} files can be handed back")
    if sum(map(len, all.values())) > FILES: raise Problem("files", f"The files are larger than {FILES >> 20} MB together")
    return all
def leave(done, files=()):
    over = int(clock() * 1000)
    done["began"], done["over"] = began or over, over
    with open("result.bin", "wb") as f:
        for n in files: f.write(files[n])
    done["files"] = [{"name": n, "size": len(files[n])} for n in files]
    with open("result.json", "w") as f: json.dump(done, f)

source = ""
def broke(e):
    # said whole to whoever sent the code; what is kept names the kind and the line, never the code
    linecache.cache["code.py"] = (len(source), None, source.splitlines(True), "code.py")
    frames = [f for f in traceback.extract_tb(e.__traceback__) if os.path.basename(f.filename) == "code.py"]
    line = e.lineno if isinstance(e, SyntaxError) else frames[-1].lineno if frames else None
    shown = traceback.TracebackException.from_exception(e)
    shown.stack = traceback.StackSummary.from_list(frames)
    return Problem("error", "".join(shown.format())[-4000:], next(t.__name__ for t in type(e).__mro__ if t.__module__ != "__main__") + (f" in line {line}" if line else ""))

def outside(e):
    # whether it broke because there is no way out while it is loaded
    seen, todo = [], [e]
    while todo:
        e = todo.pop()
        if not isinstance(e, BaseException) or any(e is s for s in seen): continue
        seen.append(e)
        if isinstance(e, (ConnectionError, socket.gaierror, TimeoutError)): return True
        if isinstance(e, OSError) and e.filename is None and e.errno in (errno.ENETUNREACH, errno.EHOSTUNREACH, errno.ENETDOWN, errno.EADDRNOTAVAIL, errno.EAFNOSUPPORT, errno.EACCES, errno.EPERM): return True
        todo += [e.__cause__, e.__context__, getattr(e, "reason", None)]
    return False

def broke_shortly(e):
    kept = broke(e).kept
    linecache.cache.pop("code.py", None)
    return kept

def run():
    global source, began
    source = open("code.py", encoding="utf-8").read()
    # with the file gone, nothing that prints where it broke can print the line itself into the log
    os.unlink("code.py")
    os.makedirs("out", exist_ok=True)
    # a warning shows the line it is about; that line is code
    warnings.formatwarning = lambda m, c, f, n, l=None: f"{os.path.basename(f)}:{n}: {c.__name__}\n"
    code = types.ModuleType("__main__")
    code.__file__ = "code.py"
    sys.modules["__main__"], sys.argv = code, ["code.py"]
    threading.excepthook = lambda a: a.exc_value and print("A thread broke:", broke_shortly(a.exc_value), file=sys.stderr)
    began = int(clock() * 1000)
    exec(compile(source, "code.py", "exec"), code.__dict__)
    main = getattr(code, "main", None)
    if HOW and not inspect.isfunction(main): raise Problem("no_main", "There is no main to call. Write it as: def main(input): return ...")
    if HOW == "load": return {"loaded": True}, {}
    takes = len([p for p in inspect.signature(main).parameters.values() if p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD, p.VAR_POSITIONAL)]) if inspect.isfunction(main) else 0
    if not takes and HOW != "call": return {"none": True}, left({})
    given = [json.load(open("input.json")), {n: n for n in json.load(open("files.json"))}]
    many = any(p.kind == p.VAR_POSITIONAL for p in inspect.signature(main).parameters.values())
    answer = main(*(given if many else given[:takes]))
    if inspect.iscoroutine(answer):
        import asyncio
        answer = asyncio.run(answer)
    files = {}
    if isinstance(answer, tuple) and len(answer) == 2 and isinstance(answer[1], dict) and all(isinstance(k, str) for k in answer[1]): answer, files = answer
    files = left(files)
    try: text = json.dumps(answer, default=plain, allow_nan=False)
    except (TypeError, ValueError, RecursionError) as e: raise Problem("not_json", f"The answer cannot be written as JSON: {e}", "The answer cannot be written as JSON")
    if len(text.encode()) > ANSWER: raise Problem("too_big", f"The answer is larger than {ANSWER >> 20} MB. Hand it back as a file")
    return {"answer": json.loads(text)}, files

code = 1
try:
    leave(*run()); code = 0
except Problem as p: leave({"problem": {"kind": p.kind, "says": p.says, "kept": p.kept}})
except SystemExit as e:
    code = e.code if isinstance(e.code, int) else 0 if e.code is None else 1
    says = f"The code ended itself with {code}"
    if code == 0: leave({"none": True}, left({}))
    else: leave({"problem": {"kind": "ended", "says": f"{says}: {e.code}" if isinstance(e.code, str) else says, "kept": says}})
except BaseException as e:
    p = broke(e)
    if HOW == "load" and outside(e): p = Problem("outside", f"{p.says}\nIt goes outside while it is loaded, and then the way out is closed. Move this into main", f"{p.kept}: it goes outside while it is loaded. Move this into main")
    leave({"problem": {"kind": p.kind, "says": p.says, "kept": p.kept}})
sys.stdout.flush(); sys.stderr.flush()
os._exit(code & 255)
