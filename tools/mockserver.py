#!/usr/bin/env python3
"""Mock Mojang/Fabric/Adoptium/Microsoft/Xbox/Modrinth server for testing the launcher offline.
Run: python3 tools/mockserver.py [port]   then point the ARCH_*_URL variables at http://127.0.0.1:<port>/..."""
import hashlib, io, json, sys, tarfile, zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse, parse_qs

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18765
BASE = f"http://127.0.0.1:{PORT}"
routes = {}      # path -> (content-type, bytes)
log = []

def sha1(b): return hashlib.sha1(b).hexdigest()
def sha256(b): return hashlib.sha256(b).hexdigest()
def sha512(b): return hashlib.sha512(b).hexdigest()
def put(path, data, ct="application/octet-stream"):
    if isinstance(data, (dict, list)): data = json.dumps(data).encode(); ct = "application/json"
    if isinstance(data, str): data = data.encode()
    routes[path] = (ct, data); return data

def make_zip(files):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        for n, d in files.items(): z.writestr(n, d)
    return b.getvalue()

def lib(name, path, data, rules=None, extra=None):
    put(f"/libs/{path}", data)
    d = {"name": name, "downloads": {"artifact": {"path": path, "url": f"{BASE}/libs/{path}", "sha1": sha1(data), "size": len(data)}}}
    if rules: d["rules"] = rules
    if extra: d.update(extra)
    return d

# ---------------- vanilla 1.21.1 (modern format)
client = put("/dl/client-1.21.1.jar", make_zip({"META-INF/MANIFEST.MF": "Manifest-Version: 1.0\n"}))
logcfg = put("/dl/client-1.12.xml", "<Configuration/>")
a1, a2 = b"asset-one", b"asset-two-bigger"
for a in (a1, a2): put(f"/resources/{sha1(a)[:2]}/{sha1(a)}", a)
idx = put("/dl/17.json", {"objects": {"minecraft/lang/en_us.json": {"hash": sha1(a1), "size": len(a1)}, "icons/icon.png": {"hash": sha1(a2), "size": len(a2)}}})
v121 = {
    "id": "1.21.1", "type": "release", "mainClass": "net.minecraft.client.main.Main", "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
    "downloads": {"client": {"url": f"{BASE}/dl/client-1.21.1.jar", "sha1": sha1(client), "size": len(client)}},
    "assetIndex": {"id": "17", "url": f"{BASE}/dl/17.json", "sha1": sha1(idx), "size": len(idx), "totalSize": 100},
    "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "file": {"id": "client-1.12.xml", "url": f"{BASE}/dl/client-1.12.xml", "sha1": sha1(logcfg), "size": len(logcfg)}}},
    "libraries": [
        lib("com.mojang:logging:1.0.0", "com/mojang/logging/1.0.0/logging-1.0.0.jar", make_zip({"a.class": "x"})),
        lib("com.example:winonly:1.0", "com/example/winonly/1.0/winonly-1.0.jar", make_zip({"w.class": "x"}), rules=[{"action": "allow", "os": {"name": "windows"}}]),
        lib("org.lwjgl:lwjgl:3.3.3:natives-linux", "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar", make_zip({"liblwjgl.so": "elf"}), rules=[{"action": "allow", "os": {"name": "linux"}}]),
        lib("org.lwjgl:lwjgl:3.3.3:natives-linux-arm64", "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux-arm64.jar", make_zip({"liblwjgl.so": "arm"}), rules=[{"action": "allow", "os": {"name": "linux", "arch": "arm64"}}]),
    ],
    "arguments": {
        "jvm": ["-Djava.library.path=${natives_directory}", {"rules": [{"action": "allow", "os": {"name": "osx"}}], "value": ["-XstartOnFirstThread"]},
                "-Dminecraft.launcher.brand=${launcher_name}", "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"],
        "game": ["--username", "${auth_player_name}", "--version", "${version_name}", "--gameDir", "${game_directory}", "--assetsDir", "${assets_root}",
                 "--assetIndex", "${assets_index_name}", "--uuid", "${auth_uuid}", "--accessToken", "${auth_access_token}", "--userType", "${user_type}",
                 {"rules": [{"action": "allow", "features": {"is_demo_user": True}}], "value": "--demo"},
                 {"rules": [{"action": "allow", "features": {"has_custom_resolution": True}}], "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]}],
    },
}
put("/v/1.21.1.json", v121)

# ---------------- vanilla 1.12.2 (legacy format: natives + minecraftArguments + virtual assets)
client12 = put("/dl/client-1.12.2.jar", make_zip({"META-INF/MANIFEST.MF": "x"}))
idx12 = put("/dl/legacy.json", {"virtual": True, "objects": {"minecraft/sounds/a.ogg": {"hash": sha1(a1), "size": len(a1)}}})
nat = make_zip({"libjinput-linux64.so": "so", "META-INF/junk.txt": "no"})
put("/libs/net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-linux.jar", nat)
v122 = {
    "id": "1.12.2", "type": "release", "mainClass": "net.minecraft.client.main.Main",
    "downloads": {"client": {"url": f"{BASE}/dl/client-1.12.2.jar", "sha1": sha1(client12), "size": len(client12)}},
    "assetIndex": {"id": "legacy", "url": f"{BASE}/dl/legacy.json", "sha1": sha1(idx12), "size": len(idx12)},
    "assets": "legacy",
    "minecraftArguments": "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userType ${user_type} --versionType ${version_type}",
    "libraries": [
        lib("com.mojang:old:1.0", "com/mojang/old/1.0/old-1.0.jar", make_zip({"o.class": "x"})),
        {"name": "net.java.jinput:jinput-platform:2.0.5", "natives": {"linux": "natives-linux", "windows": "natives-windows", "osx": "natives-osx"},
         "extract": {"exclude": ["META-INF/"]},
         "downloads": {"classifiers": {"natives-linux": {"path": "net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-linux.jar", "url": f"{BASE}/libs/net/java/jinput/jinput-platform/2.0.5/jinput-platform-2.0.5-natives-linux.jar", "sha1": sha1(nat), "size": len(nat)}}}},
    ],
}
put("/v/1.12.2.json", v122)

put("/mc/game/version_manifest_v2.json", {"latest": {"release": "1.21.1", "snapshot": "1.21.1"}, "versions": [
    {"id": "1.21.1", "type": "release", "url": f"{BASE}/v/1.21.1.json", "sha1": sha1(json.dumps(v121).encode())},
    {"id": "1.12.2", "type": "release", "url": f"{BASE}/v/1.12.2.json", "sha1": sha1(json.dumps(v122).encode())}]})

# ---------------- Fabric
put("/fabric/v2/versions/game", [{"version": "1.21.1", "stable": True}])
put("/fabric/v2/versions/loader/1.21.1", [{"loader": {"version": "0.16.5", "stable": True}}, {"loader": {"version": "0.16.6-beta", "stable": False}}])
fl = make_zip({"fabric.class": "x"}); put("/maven/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar", fl)
put("/fabric/v2/versions/loader/1.21.1/0.16.5/profile/json", {
    "id": "fabric-loader-0.16.5-1.21.1", "inheritsFrom": "1.21.1", "type": "release", "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
    "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
    "libraries": [{"name": "net.fabricmc:fabric-loader:0.16.5", "url": f"{BASE}/maven/"}]})

# ---------------- Adoptium: a tar.gz containing a fake "java" (shell script)
fake = """#!/bin/sh
case "$*" in
  *-XshowSettings*) echo "    java.version = 21.0.2" >&2; echo "    sun.arch.data.model = 64" >&2; exit 0;;
esac
echo "FAKE_JAVA_ARGS: $@"
exit 0
"""
tb = io.BytesIO()
with tarfile.open(fileobj=tb, mode="w:gz") as t:
    ti = tarfile.TarInfo("jdk-21.0.2+13-jre/bin/java"); ti.size = len(fake); ti.mode = 0o755; t.addfile(ti, io.BytesIO(fake.encode()))
tgz = put("/dl/OpenJDK21-jre.tar.gz", tb.getvalue())
put("/adopt/v3/assets/latest/21/hotspot", [{"binary": {"package": {"link": f"{BASE}/dl/OpenJDK21-jre.tar.gz", "name": "OpenJDK21-jre.tar.gz", "checksum": sha256(tgz), "size": len(tgz)}}}])

# ---------------- Microsoft / Xbox / Minecraft services
put("/ms/token", {"access_token": "MS_ACCESS", "refresh_token": "MS_REFRESH_NEW", "expires_in": 3600})
put("/xbl/user/authenticate", {"Token": "XBL_TOKEN", "DisplayClaims": {"xui": [{"uhs": "UHS123"}]}})
put("/xsts/xsts/authorize", {"Token": "XSTS_TOKEN", "DisplayClaims": {"xui": [{"uhs": "UHS123"}]}})
put("/mcs/authentication/login_with_xbox", {"access_token": "MC_ACCESS_TOKEN_VALUE", "expires_in": 86400})
put("/mcs/minecraft/profile", {"id": "0123456789abcdef0123456789abcdef", "name": "MsPlayer"})

# ---------------- Modrinth
sodium = put("/dl/sodium-1.jar", make_zip({"sodium.class": "x"}))
fabapi = put("/dl/fabric-api.jar", make_zip({"fapi.class": "x"}))
def mver(pid, fname, data, deps=()):
    return {"id": "v-" + pid, "project_id": pid, "version_type": "release", "dependencies": [{"project_id": d, "dependency_type": "required"} for d in deps],
            "files": [{"primary": True, "filename": fname, "url": f"{BASE}/dl/{fname}", "hashes": {"sha512": sha512(data), "sha1": sha1(data)}}]}
put("/modrinth/project/sodium/version", [mver("sodium", "sodium-1.jar", sodium, ["fabric-api"])])
put("/modrinth/project/fabric-api/version", [mver("fabric-api", "fabric-api.jar", fabapi)])
# Thumbnails in several formats (PNG, JPEG, WebP, GIF, a large PNG) to test the icon pipeline.
import os as _os
_IMG = _os.environ.get("MOCK_IMG_DIR", "")
_names = ["a.png", "b.jpg", "c.webp", "d.png", "e.webp", "f.gif"]
if _IMG and _os.path.isdir(_IMG):
    for _n in _names:
        _p = _os.path.join(_IMG, _n)
        if _os.path.isfile(_p): put("/img/" + _n, open(_p, "rb").read(), "image/" + _n.rsplit(".", 1)[1])
def _hit(i, slug, title, icon):
    return {"slug": slug, "project_id": slug, "title": title, "description": "Mock project number %d" % i, "author": "tester", "downloads": 1000 * (i + 1), "icon_url": icon, "project_type": "mod"}
_hits = [_hit(i, "p%d" % i, "Project %d (%s)" % (i, _names[i % 6].split(".")[1]), (BASE + "/img/" + _names[i % 6]) if _IMG else "") for i in range(18)]
_hits[0]["slug"] = "sodium"; _hits[0]["project_id"] = "sodium"; _hits[0]["title"] = "Sodium"
put("/modrinth/search", {"total_hits": 18, "hits": _hits})
modjar = put("/dl/packmod.jar", make_zip({"p.class": "x"}))
def mrpack(name, path):
    idx = {"formatVersion": 1, "game": "minecraft", "name": name, "versionId": "1.0", "dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.5"},
           "files": [{"path": path, "hashes": {"sha1": sha1(modjar), "sha512": sha512(modjar)}, "env": {"client": "required", "server": "required"}, "downloads": [f"{BASE}/dl/packmod.jar"], "fileSize": len(modjar)}]}
    return make_zip({"modrinth.index.json": json.dumps(idx), "overrides/config/pack.toml": "hello=1", "client-overrides/options.txt": "gamma:1.0"})
pk = put("/dl/mypack.mrpack", mrpack("My Pack", "mods/packmod.jar"))
put("/modrinth/project/mypack/version", [{"id": "v-pack", "project_id": "mypack", "version_type": "release", "dependencies": [], "files": [{"primary": True, "filename": "mypack.mrpack", "url": f"{BASE}/dl/mypack.mrpack", "hashes": {"sha512": sha512(pk)}}]}])
put("/dl/evil.mrpack", mrpack("Evil", "../../evil.txt"))

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def _do(self):
        p = urlparse(self.path); path = p.path
        log.append((self.command, path))
        body = None
        if self.command == "POST":
            n = int(self.headers.get("Content-Length", 0)); body = self.rfile.read(n)
        if path == "/__log":
            self._send(200, "application/json", json.dumps(log).encode()); return
        key = path
        if key.startswith("/adopt/v3/assets/latest/") and key not in routes: key = "/adopt/v3/assets/latest/21/hotspot"
        if key in routes:
            ct, data = routes[key]; self._send(200, ct, data)
        else:
            self._send(404, "text/plain", b"not found")
    do_GET = do_POST = _do
    def _send(self, code, ct, data):
        self.send_response(code); self.send_header("Content-Type", ct); self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)

if __name__ == "__main__":
    print(f"mock listening on {BASE}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
