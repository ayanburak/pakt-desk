"""
file: experiments/05-playground/trial.py
importable: no

Build the application first, then run this file. Four windows open and close by themselves.

description: Counts which network attempts really arrive and prints what each untrusted page reached.
"""

# NOTE: The listener decides whether the network was reached, the page's own claim is not trusted.
# The private file is a harmless file created for the trial.

import collections, http.server, os, pathlib, re, socket, subprocess, sys, tempfile, threading, time

HERE = pathlib.Path(__file__).parent
APP = HERE / "src-tauri/target/debug/playground-trial"


# Records the name of every request and every UDP packet sent to the same port.
def listen(hits):
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            hits[self.path.removeprefix("/hit/")] += 1
            self.send_response(200)
            self.send_header("Content-Length", "0")
            self.end_headers()

        do_POST = do_HEAD = do_OPTIONS = do_GET

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.bind(("127.0.0.1", server.server_port))

    def packets():
        while udp.recv(2048):
            hits["webrtc"] += 1

    threading.Thread(target=packets, daemon=True).start()
    return server.server_port


# Lists every process below the given one with its name.
def family(root):
    rows = {}
    for entry in pathlib.Path("/proc").glob("[0-9]*/stat"):
        try:
            head, tail = entry.read_text().rsplit(")", 1)
            rows[int(entry.parent.name)] = (int(tail.split()[1]), head.split("(", 1)[1])
        except OSError:
            pass
    found = [root]
    for pid in found:
        found += [child for child, (parent, _) in rows.items() if parent == pid]
    return [(pid, rows[pid][1]) for pid in found if pid in rows]


# Tells whether a process has a file system view of its own.
def own(pid):
    same = os.readlink(f"/proc/{pid}/ns/mnt") == os.readlink("/proc/self/ns/mnt")
    return "shared file system" if same else "own file system"


# Looks through the eyes of each page process and checks whether it can see the private file.
def sees(root, secret):
    out = []
    for pid, name in family(root):
        if name.startswith("WebKitWeb"):
            try:
                os.stat(f"/proc/{pid}/root{secret}")
                out.append(f"{own(pid)}: sees private file")
            except FileNotFoundError:
                out.append(f"{own(pid)}: private file absent")
            except OSError as err:
                out.append(f"unknown {err.strerror}")
    return out


def run(mode, results):
    hits, lines = collections.Counter(), []
    port = listen(hits)
    # The engine lets its sandbox see the folders of the application, the private file stays outside.
    with tempfile.TemporaryDirectory(prefix="playground-trial-", dir=HERE, ignore_cleanup_errors=True) as top:
        home = pathlib.Path(top, "application")
        home.mkdir()
        secret = pathlib.Path(top, "private.txt")
        secret.write_text("private words")
        env = os.environ | {"XDG_DATA_HOME": home, "XDG_CACHE_HOME": home, "XDG_CONFIG_HOME": home}
        app = subprocess.Popen([APP, mode, HERE / "pages", str(port), secret], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env)
        limit = threading.Timer(50, app.kill)
        limit.start()
        for line in app.stdout:
            line = line.strip()
            if line == "PROBE":
                lines.append(f"PROCESSES {sees(app.pid, secret)}")
            lines.append(line)
        limit.cancel()
        errors = app.stderr.read().strip().splitlines()[-4:]
        app.wait()
    results[mode] = (hits, lines, errors)


results = {}
threads = [threading.Thread(target=run, args=(mode, results)) for mode in sys.argv[1:] or ["open", "frame", "view", "norules"]]
for thread in threads:
    thread.start()
for thread in threads:
    thread.join()
for mode, (hits, lines, errors) in results.items():
    print(f"\n=== {mode}\nREACHED THE NETWORK {len(hits)}: {', '.join(sorted(hits)) or 'nothing'}")
    print("\n".join(lines))
    if errors:
        print("stderr:", *errors, sep="\n  ")
