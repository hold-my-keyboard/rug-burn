#!/usr/bin/env python3
"""tools/game online FOLDER: a server and two real games on invisible desktops, both driven by bots. (By hand:
online_look.py GAME GAME_SERVER FOLDER.)

Ann comes over UDP and starts the match, Bob comes over WebTransport into the running one. Every few seconds both screens
are taken at the same moment and put side by side, and the numbers of both connections are written down. Then the server
stands still for 12 seconds: both have to find their way back. In the end it closes, and both should say so.

Nothing leaves this computer, nothing is heard, no window appears. GAME_GPU names the graphics card, else the games take
the strongest one. Needs KWin (KDE), dbus-run-session and ImageMagick."""
import json, os, re, shutil, signal, subprocess, sys, tempfile, time, urllib.request

if len(sys.argv) != 4:
    sys.exit(__doc__)
game, server_program, folder = (os.path.abspath(p) for p in sys.argv[1:])
missing = [tool for tool in ("dbus-run-session", "kwin_wayland", "magick") if not shutil.which(tool)]
if missing:
    sys.exit(f"online_look.py needs {', '.join(missing)}")
os.makedirs(folder, exist_ok=True)
card = os.environ.get("GAME_GPU", "")
# The first start of a game makes its textures, which takes minutes.
LOADING = 900
os.environ.setdefault("BEVY_ASSET_ROOT", os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
INFO = "net_sync::session::NetInfo"
started, faults = time.time(), []
report = open(f"{folder}/online.txt", "w")


def say(text):
    line = f"{time.time() - started:6.1f} s  {text}"
    print(line, flush=True)
    print(line, file=report, flush=True)


def fault(text):
    faults.append(text)
    say(f"FAULT: {text}")


def wait_for(what, seconds, check):
    """Waits until `check` returns something, and returns that."""
    end = time.time() + seconds
    while time.time() < end:
        found = check()
        if found:
            return found
        time.sleep(0.25)
    fault(f"{what} did not happen within {seconds} s")


class Player:
    """The real windowed game on a desktop of its own that nobody sees."""

    def __init__(self, name, port, address):
        self.name, self.port = name, port
        self.home = tempfile.mkdtemp(prefix=f"game-online-{name.lower()}-")
        self.log = f"{folder}/{name.lower()}.txt"
        script = f"{self.home}/run.sh"
        with open(script, "w") as f:
            gpu = f'--gpu "{card}" ' if card else ""
            f.write(f'#!/bin/bash\nexec "{game}" --mute --size 1920x1080 {gpu}--autoplay '
                    f'--name "{name}" --join "{address}" > "{self.log}" 2>&1\n')
        os.chmod(script, 0o755)
        env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
        # Settings and saved cars of whoever uses this computer stay out of it.
        env.update(XDG_CONFIG_HOME=self.home, XDG_STATE_HOME=f"{self.home}/state", XDG_DATA_HOME=f"{self.home}/data",
                   BRP_EXTRAS_PORT=str(port), QT_LOGGING_RULES="*=false")
        self.desk = subprocess.Popen(
            ["dbus-run-session", "--", "kwin_wayland", "--virtual", "--no-lockscreen", "--no-global-shortcuts",
             "--width", "1920", "--height", "1080", "--socket", f"wayland-rr-{name.lower()}-{os.getpid()}",
             "--exit-with-session", script],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def call(self, method, params=None, wait=5.0):
        body = {"jsonrpc": "2.0", "id": 1, "method": method}
        if params is not None:
            body["params"] = params
        request = urllib.request.Request(f"http://localhost:{self.port}", json.dumps(body).encode(),
                                         {"content-type": "application/json"})
        answer = json.load(urllib.request.urlopen(request, timeout=wait))
        if "error" in answer:
            raise RuntimeError(f"{method}: {answer['error'].get('message')}")
        return answer.get("result")

    def info(self):
        """The numbers of the connection, or nothing while the game does not answer."""
        try:
            return self.call("world.get_resources", {"resource": INFO})["value"]
        except Exception:
            return None

    def is_in(self):
        info = self.info()
        return info if info and info["mode"] == "Client" and info["players"] > 0 else None

    def shot(self, path):
        try:
            self.call("brp_extras/screenshot", {"path": path}, 10)
        except Exception as problem:
            fault(f"picture of {self.name}: {problem}")

    def quit(self):
        try:
            self.call("brp_extras/shutdown")
        except Exception:
            pass
        try:
            self.desk.wait(8)
        except subprocess.TimeoutExpired:
            self.desk.terminate()
        shutil.rmtree(self.home, ignore_errors=True)


def look(name, players):
    """Both screens at the same moment, and what the games say about their connections."""
    halves = [f"{folder}/{name}-{p.name.lower()}.png" for p in players]
    for player, path in zip(players, halves):
        player.shot(path)
    end = time.time() + 6
    while time.time() < end and not all(os.path.exists(p) and os.path.getsize(p) > 0 for p in halves):
        time.sleep(0.1)
    time.sleep(0.3)
    there = [p for p in halves if os.path.exists(p)]
    if there:
        subprocess.run(["magick", "montage", *there, "-tile", "2x", "-geometry", "1280x720+4+4", "-background", "#222",
                        "-quality", "90", f"{folder}/{name}.jpg"])
    if len(there) < len(halves):
        fault(f"{name}: {len(there)} of {len(halves)} pictures")
    for path in there:
        os.remove(path)
    for player in players:
        info = player.info()
        if info is None:
            fault(f"{name}: {player.name} does not answer")
            continue
        say(f"{name}: {player.name} {info['mode']}, {info['players']} people, ping {info['ping_ms']:.0f} ms, "
            f"others {info['view_delay_ms']:.0f} ms ago, {info['rollbacks_per_second']:.0f} corrections/s, largest "
            f"{info['correction']:.2f}, {info['received_kbit']:.0f} kbit/s in, {info['sent_kbit']:.0f} out")


log = f"{folder}/server.txt"
with open(log, "w") as out:
    server = subprocess.Popen(
        [server_program, "--bind", "127.0.0.1", "--port", "0", "--webtransport-port", "0", "--autostart", "1",
         "--combatants", "12", "--minutes", "2", "--score", "0", "--results", "10", "--report", "5"],
        stdout=out, stderr=subprocess.STDOUT)


def in_log(pattern):
    text = re.sub(r"\x1b\[[0-9;]*m", "", open(log, errors="replace").read())
    return re.search(pattern, text)


players = []
try:
    door = wait_for("an open door", 60, lambda: in_log(r"listening on (127\.0\.0\.1:\d+)"))
    web = in_log(r"wt://HOST:(\d+#[0-9a-fA-F]+)")
    if door:
        ann = Player("Ann", 15961, door[1])
        players.append(ann)
        if wait_for("Ann in the lobby or match", LOADING, ann.is_in):
            say("Ann is in")
        wait_for("a running match", 60, lambda: in_log(r"Live \d+ s"))
        bob = Player("Bob", 15962, f"wt://127.0.0.1:{web[1]}" if web else door[1])
        players.append(bob)
        if wait_for("Bob in the match", 120, bob.is_in):
            say("Bob is in, " + ("over WebTransport" if web else "over UDP"))
        time.sleep(4)
        for number in range(1, 7):
            look(f"match-{number}", players)
            time.sleep(3)
        say("the server stands still")
        server.send_signal(signal.SIGSTOP)
        time.sleep(12)
        look("silence", players)
        server.send_signal(signal.SIGCONT)
        say("the server goes on")
        for player in players:
            if wait_for(f"the way back of {player.name}", 40, player.is_in):
                say(f"{player.name} is in")
        time.sleep(4)
        look("back", players)
        if wait_for("the end of the match", 180, lambda: in_log(r"Over \d+ s")):
            time.sleep(4)
            look("results", players)
            time.sleep(12)
            look("lobby-again", players)
        server.send_signal(signal.SIGINT)
        time.sleep(3)
        look("server-closed", players)
finally:
    if server.poll() is None:
        server.send_signal(signal.SIGCONT)
        server.terminate()
        try:
            server.wait(5)
        except subprocess.TimeoutExpired:
            server.kill()
    say(f"the server ended with {server.returncode}")
    for player in players:
        player.quit()
    for path in [log, *(p.log for p in players)]:
        if os.path.exists(path):
            text = re.sub(r"\x1b\[[0-9;]*m", "", open(path, errors="replace").read())
            for line in sorted(set(re.findall(r".*(?:panicked|ERROR).*", text)))[:10]:
                fault(f"{os.path.basename(path)}: {line.strip()[:300]}")
say(f"{len(faults)} faults; look at {folder}/*.jpg")
sys.exit(1 if faults else 0)
