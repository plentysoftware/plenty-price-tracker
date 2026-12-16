"""Goes through a thing's page, adding one and (on the normal phone) real shops' pages. Pictures, and what each screen says, go to out/shots.

    seed_walk.py <package>         the walk
    seed_walk.py <package> clean   only clears the screen for a picture (the notification shade, a "Pixel Launcher
                                   isn't responding" from the emulator), for screens_seed.sh's first-open picture"""
import os, re, subprocess, sys, time, xml.etree.ElementTree as ET
pkg = sys.argv[1]
out = os.path.join("out", "shots")
os.makedirs(out, exist_ok=True)
stamp = str(int(time.time()))[-5:]
n = [0]
def adb(*a, timeout=60): return subprocess.run(["adb", *a], capture_output=True, text=True, timeout=timeout).stdout
def dump():
    adb("shell", "uiautomator", "dump", "/sdcard/ui.xml")
    x = adb("shell", "cat", "/sdcard/ui.xml")
    try: return ET.fromstring(x[x.index("<?xml"):] if "<?xml" in x else x)
    except Exception: return None
def clean():
    """The screen as the app draws it: the notification shade closed, and the emulator's own "… isn't responding"
    (Pixel Launcher's, on a slow first start) waited out with its Wait button."""
    for _ in range(3):
        adb("shell", "cmd", "statusbar", "collapse")
        root = dump()
        if root is None:
            return
        words = [(e.get("text") or "") for e in root.iter("node")]
        if not any("isn't responding" in t or "isn\u2019t responding" in t or "is not responding" in t for t in words):
            return
        for e in root.iter("node"):
            if (e.get("text") or "") in ("Wait", "WAIT") or (e.get("resource-id") or "").endswith("aerr_wait"):
                b = re.findall(r"\d+", e.get("bounds") or "")
                if len(b) == 4:
                    adb("shell", "input", "tap", str((int(b[0]) + int(b[2])) // 2), str((int(b[1]) + int(b[3])) // 2))
                break
        else:
            adb("shell", "input", "keyevent", "4")
        time.sleep(3)
def shot(name):
    clean()
    n[0] += 1
    base = os.path.join(out, f"9{stamp}-{n[0]:02d}-{name}")
    with open(base + ".png", "wb") as f:
        f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60).stdout)
    # what each box says, so the result can be read as words
    root = dump()
    if root is not None:
        lines = []
        for e in root.iter("node"):
            t, d, c = e.get("text") or "", e.get("content-desc") or "", e.get("class") or ""
            if t or (d and "EditText" in c):
                lines.append(f"{c.split('.')[-1]}: {t or d}")
        open(base + ".txt", "w").write("\n".join(lines))
def find(text):
    root = dump()
    if root is None: return None
    for e in root.iter("node"):
        if text in ((e.get("content-desc") or ""), (e.get("text") or "")) or (e.get("content-desc") or "").startswith(text + ". "):
            b = re.findall(r"\d+", e.get("bounds") or "")
            if len(b) == 4: return ((int(b[0]) + int(b[2])) // 2, (int(b[1]) + int(b[3])) // 2)
    return None
def tap(text):
    p = find(text)
    if p: adb("shell", "input", "tap", str(p[0]), str(p[1])); time.sleep(1.5)
    return p is not None
def size():
    """The screen in pixels (CI's emulator is far smaller than the Pixel's 1080 by 2424)."""
    m = re.search(r"(\d+)x(\d+)", adb("shell", "wm", "size").split("Override size:")[-1])
    return (int(m.group(1)), int(m.group(2))) if m else (1080, 2400)
def scroll():
    w, h = size()
    adb("shell", "input", "swipe", str(w // 2), str(h * 3 // 4), str(w // 2), str(h // 4), "400"); time.sleep(1)
def start():
    adb("shell", "am", "force-stop", pkg)
    adb("shell", "monkey", "-p", pkg, "-c", "android.intent.category.LAUNCHER", "1"); time.sleep(4)
    clean()


if len(sys.argv) > 2 and sys.argv[2] == "clean":
    clean()
    sys.exit(0)


# 1. a thing's page, all the way down
start()
if tap("Laptop"):
    shot("thing-top")
    for i in range(3):
        scroll(); shot(f"thing-scroll-{i + 1}")
# 1b. Archive with Bought, then Stopped, picked (the Screens check doesn't reach them from Settings)
start()
if tap("Archive"):
    for chip in ("Bought", "Stopped"):
        if tap(chip):
            shot(f"archive-{chip.lower()}")
    # a thing with only one price: its dot and words in place of a chart
    if tap("Vacuum"):
        shot("one-price")
# 2. adding one
start()
if tap("Add something to watch"):
    adb("shell", "input", "keyevent", "111"); time.sleep(1)
    shot("add-top"); scroll(); shot("add-scroll")
# 3. links shared from the browser, the way Chrome shares a page (real shops' pages: on the normal phone only)
links = [] if os.environ.get("PLENTY_SCREEN_VARIANT", "normal") != "normal" else [
    ("jbhifi", "https://www.jbhifi.com.au/products/samsung-s800d-s-series-ultra-slim-soundbar-black-2024"),
    ("goodguys", "https://www.thegoodguys.com.au/apple-airpods-pro-3-mfhp4xa"),
    ("harveynorman", "https://www.harveynorman.com.au/apple-airpods-pro-3.html"),
]
for name, url in links:
    adb("shell", "am", "force-stop", pkg)
    adb("shell", f"am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT 'Look at this {url}' -n {pkg}/org.plentysoftware.pricetracker.MainActivity")
    time.sleep(5)
    clean()
    tap("Something new")
    tap("Use")
    time.sleep(35)
    shot(f"shared-{name}")
adb("shell", "am", "force-stop", pkg)
