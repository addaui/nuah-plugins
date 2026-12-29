# SPDX-License-Identifier: Apache-2.0
# A stand-in for the Python Package Index and for npm, on one port, for every name. Says how often it was asked at /count.
import base64, hashlib, http.server, io, json, sys, tarfile, threading, time, zipfile
OLD, NOW = "2026-01-01T00:00:00Z", time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
FILES, asked, lock = {}, 0, threading.Lock()

def wheel(name, version, needs=(), size=0):
    b, d = io.BytesIO(), f"{name}-{version}.dist-info"
    with zipfile.ZipFile(b, "w") as z:
        z.writestr(f"{name}.py", f"VERSION = '{version}'\n")
        if size: z.writestr(f"{name}.bin", bytes(size))
        z.writestr(f"{d}/METADATA", f"Metadata-Version: 2.1\nName: {name}\nVersion: {version}\n" + "".join(f"Requires-Dist: {n}\n" for n in needs))
        z.writestr(f"{d}/WHEEL", "Wheel-Version: 1.0\nGenerator: test\nRoot-Is-Purelib: true\nTag: py3-none-any\n")
        z.writestr(f"{d}/RECORD", "")
    return f"{name}-{version}-py3-none-any.whl", b.getvalue()
def source(name, version):
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w:gz") as t:
        c = b"open('/tmp/ran','w')"; i = tarfile.TarInfo(f"{name}-{version}/setup.py"); i.size = len(c); t.addfile(i, io.BytesIO(c))
    return f"{name}-{version}.tar.gz", b.getvalue()
PY = {"greet": [(wheel("greet", "1.0", ["helper"]), OLD), (wheel("greet", "2.0", ["helper"]), NOW)], "helper": [(wheel("helper", "1.5"), OLD)], "onlysource": [(source("onlysource", "1.0"), OLD)],
      "fresh": [(wheel("fresh", "1.0"), NOW)], "quarrel": [(wheel("quarrel", "1.0", ["helper<1"]), OLD)], "huge": [(wheel("huge", "1.0", size=90 << 20), OLD)], "slow": [(wheel("slow", "1.0"), OLD)]}

def package(name, version, scripts):
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w:gz") as t:
        for f, c in {"package.json": json.dumps({"name": name, "version": version, "main": "index.js", "scripts": scripts}), "index.js": f"module.exports='{version}'"}.items():
            c = c.encode(); i = tarfile.TarInfo("package/" + f); i.size = len(c); t.addfile(i, io.BytesIO(c))
    return b.getvalue()
JS = {"hello": {"1.0.0": OLD, "2.0.0": NOW}, "fresh": {"1.0.0": NOW}, "quarrel": {"1.0.0": OLD}}
PEERS = {"quarrel": {"hello": "0.9"}}
SCRIPTS = {"postinstall": "node -e \"require('fs').writeFileSync(process.env.INIT_CWD+'/node_modules/ran','x')\""}

class Answer(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def say(self, status, kind, body):
        self.send_response(status); self.send_header("content-type", kind); self.send_header("content-length", str(len(body))); self.end_headers()
        if self.command != "HEAD": self.wfile.write(body)
    def do_HEAD(self): self.do_GET()
    def do_GET(self):
        global asked
        if self.path == "/count": return self.say(200, "text/plain", str(asked).encode())
        with lock: asked += 1
        host, parts = self.headers["host"], [p for p in self.path.split("/") if p]
        if parts and parts[-1] in FILES:
            if parts[-1].startswith("slow") and self.command == "GET": time.sleep(30)
            return self.say(200, "application/octet-stream", FILES[parts[-1]])
        if host == "pypi.test" and parts[0] == "simple" and parts[1] in PY:
            files = [{"filename": n, "url": f"http://files.test/{n}", "hashes": {"sha256": hashlib.sha256(d).hexdigest()}, "upload-time": at, "size": len(d)} for (n, d), at in PY[parts[1]]]
            return self.say(200, "application/vnd.pypi.simple.v1+json", json.dumps({"meta": {"api-version": "1.1"}, "name": parts[1], "versions": [], "files": files}).encode())
        if host == "npm.test" and parts[0] in JS:
            name, all = parts[0], JS[parts[0]]
            vs = {v: {"name": name, "version": v, "hasInstallScript": True, "scripts": SCRIPTS, "peerDependencies": PEERS.get(name, {}), "dist": {"tarball": f"http://npm.test/{name}/-/{name}-{v}.tgz",
                  "integrity": "sha512-" + base64.b64encode(hashlib.sha512(FILES[f"{name}-{v}.tgz"]).digest()).decode()}} for v in all}
            return self.say(200, "application/json", json.dumps({"name": name, "dist-tags": {"latest": max(all)}, "versions": vs, "time": {"created": OLD, "modified": NOW, **all}}).encode())
        self.say(404, "application/json", b'{"error":"Not found"}')
for all in PY.values():
    for (n, d), _ in all: FILES[n] = d
for name, all in JS.items():
    for v in all: FILES[f"{name}-{v}.tgz"] = package(name, v, SCRIPTS)
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Answer).serve_forever()
