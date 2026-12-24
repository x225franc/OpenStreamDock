#!/usr/bin/env python3
"""Import Mirabox Stream Dock profiles (read-only) into OpenStreamDock for a Mirabox N3E.

Usage: python import_streamdock.py [--serial <device serial>] [--dry-run] [--clean] [--only "<profile name>"]

Without --serial, the device is detected from %APPDATA%/opendeck/profiles/mb-<serial> (start OpenStreamDock once with the device plugged in).

Source: %APPDATA%/HotSpot/StreamDock/profiles (never modified).
Target: %APPDATA%/opendeck/profiles/mb-<serial>/ (existing files with the same name are overwritten).
"""
import argparse, base64, collections, hashlib, io, json, os, re, sys
from PIL import Image

SRC = os.path.expandvars(r"%APPDATA%\HotSpot\StreamDock\profiles")
DST_ROOT = os.path.expandvars(r"%APPDATA%\opendeck\profiles")
PLUGIN = "com.amansprojects.starterpack.sdPlugin"
PLUGIN_MANIFEST = os.path.join(os.path.expandvars(r"%APPDATA%\opendeck\plugins"), PLUGIN, "manifest.json")

# N3E layout, verified against the Stream Dock UI on the "Basic" profile:
#   "col,row" with col 0..2 / row 0..1 -> LCD keys (index row*3+col)
#   "5,0..2" -> bottom round buttons (keys 6..8)
#   "3,0" big knob, "3,1" small left knob, "4,1" small right knob
def map_position(pos):
    try:
        a, b = (int(x) for x in pos.split(","))
    except ValueError:
        return None
    if 0 <= a <= 2 and 0 <= b <= 1: return ("Keypad", b * 3 + a)
    if a == 5 and 0 <= b <= 2: return ("Keypad", 6 + b)
    if (a, b) == (3, 0): return ("Encoder", 0)
    if (a, b) == (3, 1): return ("Encoder", 1)
    if (a, b) == (4, 1): return ("Encoder", 2)
    return None

def sanitize(name):
    name = re.sub(r"[^a-zA-Z0-9_ ]+", " ", name or "Profile")
    return re.sub(r"\s+", " ", name).strip() or "Profile"

def vk_to_enigo(vk):
    if 65 <= vk <= 90: return f"Unicode('{chr(vk).lower()}')"
    if 48 <= vk <= 57: return f"Unicode('{chr(vk)}')"
    if 112 <= vk <= 135: return f"F{vk - 111}"
    named = {8: "Backspace", 9: "Tab", 13: "Return", 27: "Escape", 32: "Space", 33: "PageUp", 34: "PageDown", 35: "End", 36: "Home",
             37: "LeftArrow", 38: "UpArrow", 39: "RightArrow", 40: "DownArrow", 45: "Insert", 46: "Delete", 44: "PrintScr"}
    return named.get(vk, f"Other({vk})")

def hotkey_to_ron(hotkeys):
    for h in hotkeys or []:
        vk = h.get("VKeyCode", -1)
        mods = [n for flag, n in (("KeyCtrl", "Control"), ("KeyShift", "Shift"), ("KeyOption", "Alt"), ("KeyCmd", "Meta")) if h.get(flag)]
        if vk == -1 and not mods: continue
        toks = [f"Key({m}, Press)" for m in mods]
        if vk != -1: toks.append(f"Key({vk_to_enigo(vk)}, Click)")
        toks += [f"Key({m}, Release)" for m in reversed(mods)]
        return "[" + ", ".join(toks) + "]"
    return None


from PIL import ImageDraw, ImageFont

def _url(im):
    buf = io.BytesIO(); im.save(buf, "PNG"); return "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode()

def make_icon(kind):
    """Simple built-in icons (original artwork) for actions that have no image of their own."""
    S = 144; im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    if kind == "volume":
        d.ellipse((2, 2, S - 3, S - 3), fill=(20, 20, 20, 255), outline=(60, 60, 60, 255), width=4)
        d.polygon([(34, 58), (54, 58), (80, 36), (80, 108), (54, 86), (34, 86)], fill="white")
        for r in (22, 34): d.arc((80 - r, 72 - r, 80 + r, 72 + r), -50, 50, fill="white", width=6)
    elif kind == "brightness":
        d.ellipse((2, 2, S - 3, S - 3), fill=(10, 10, 14, 255), outline=(60, 60, 60, 255), width=4)
        d.ellipse((52, 40, 92, 80), outline=(80, 230, 230, 255), width=6)
        import math
        for a in range(0, 360, 45):
            x, y = 72 + 34 * math.cos(math.radians(a)), 60 + 34 * math.sin(math.radians(a))
            d.line((x, y, 72 + 44 * math.cos(math.radians(a)), 60 + 44 * math.sin(math.radians(a))), fill=(80, 230, 230, 255), width=5)
        d.line((50, 104, 94, 104), fill=(80, 230, 230, 255), width=6)
    elif kind == "multimedia":
        d.ellipse((2, 2, S - 3, S - 3), fill=(255, 152, 0, 255), outline=(60, 60, 60, 255), width=4)
        d.polygon([(50, 44), (50, 100), (88, 72)], fill=(30, 20, 10, 255)); d.rectangle((94, 44, 102, 100), fill=(30, 20, 10, 255))
    elif kind == "super":
        d.rounded_rectangle((4, 4, S - 5, S - 5), 28, fill=(255, 152, 0, 255))
        try: f = ImageFont.truetype("arialbd.ttf", 34)
        except Exception: f = ImageFont.load_default()
        d.text((S / 2, S / 2), "super", font=f, fill="white", anchor="mm")
    return _url(im)

def convert_icon(path):
    """Same resolution order as OpenDeck's convert_icon."""
    for ext in (".svg", "@2x.png", ".png"):
        if os.path.exists(path + ext): return path + ext
    return path

def abs_in(plugdir, pdir, rel):
    return os.path.normpath(os.path.join(plugdir, pdir, rel)) if rel else ""

def load_json(path):
    with open(os.path.join(path, "manifest.json"), encoding="utf8") as f:
        return json.load(f)

def image_data_url(path):
    try:
        im = Image.open(path)
        im.seek(0)
        im = im.convert("RGBA").resize((144, 144), Image.LANCZOS)
        buf = io.BytesIO(); im.save(buf, "PNG")
        return "data:image/png;base64," + base64.b64encode(buf.getvalue()).decode()
    except Exception:
        return None

def state_of(sd_action, images_dir, default_image):  # default_image may be a data URL
    st = (sd_action.get("States") or [{}])[0]
    state = {"image": default_image, "image_override": None, "image_scale": 100, "background_colour": "#000000", "name": "",
             "text": st.get("Title", "") or "", "text_override": None, "show": bool(st.get("ShowTitle", True)),
             "colour": st.get("TitleColor", "#FFFFFF") or "#FFFFFF", "stroke_colour": "#000000", "alignment": "middle",
             "family": "Liberation Sans", "style": "Regular", "size": 16, "stroke_size": 3, "underline": False}
    img = st.get("Image") or ""
    if img and not img.startswith(("resources/", "Images/", "static/")):
        url = image_data_url(os.path.join(images_dir, img))
        if url: state["image"] = url
    return state

# Actions implemented inside OpenStreamDock itself (plugin "opendeck"), keyed by their original Stream Dock UUID.
BUILTIN = {
    "com.hotspot.streamdock.page.previous": ("Previous Page", "previousPage", ["Keypad"]),
    "com.hotspot.streamdock.page.next": ("Next Page", "nextPage", ["Keypad"]),
    "com.hotspot.streamdock.page.change": ("Change Page", "changePage", ["Encoder"]),
    "com.hotspot.streamdock.profile.rotate": ("Scene Shift", "switchProfile", ["Keypad", "Encoder"]),
    # Operation Flow: routine runs every child; "Action Toggle" runs the next child per press (OpenDeck's toggle action); LunBo
    # ("Carousel process") turns through its children by itself; "Random Play" runs one at random.
    "com.hotspot.streamdock.multiactions.routine": ("Multi Action", "multi-action", ["Keypad"], "opendeck.multiaction"),
    "com.hotspot.streamdock.multiactions.toggle": ("Action Toggle", "toggle-action", ["Keypad"], "opendeck.toggleaction"),
    "com.hotspot.streamdock.multiactions.LunBo": ("Carousel process", "toggle-action", ["Keypad"], "com.hotspot.streamdock.multiactions.LunBo"),
    "com.hotspot.streamdock.multiactions.random": ("Random Play", "toggle-action", ["Keypad"], "com.hotspot.streamdock.multiactions.random"),
}

def convert_action(a, controller, pm_actions):
    """Return (starterpack action name, settings) or None when there is no equivalent yet."""
    u, s = a.get("UUID", ""), a.get("Settings", {}) or {}
    # Hotkey, Hotkey Switch, Text, Website and Open exist natively (same ids and settings as Stream Dock): they fall through to
    # the "installed plugin action" case below (Super Hotkeys too).
    if u == "com.hotspot.streamdock.system.volume": return ("com.amansprojects.starterpack.systemvolume", {"actionIdx": int(s.get("actionIdx", 0) or 0)})
    if u == "com.hotspot.streamdock.system.multimedia": return ("com.amansprojects.starterpack.multimedia", {"actionIdx": int(s.get("actionIdx", 0) or 0)})
    if u == "com.hotspot.streamdock.device.brightness": return ("com.amansprojects.starterpack.devicebrightness", {})
    if u in BUILTIN: return (u, {})
    if u in pm_actions: return (u, s)  # action of another installed plugin (e.g. Krabs clock, CPU/GPU temperature)
    return None

def stream_dock_order(serial):
    """Profile folders in Stream Dock's sidebar order for the N3E (DataCache.db), or [] when unknown."""
    import sqlite3
    path = os.path.expandvars(r"%APPDATA%\HotSpot\StreamDock\config\DataCache.db")
    if not os.path.isfile(path): return []
    try:
        con = sqlite3.connect("file:" + path.replace("\\", "/") + "?mode=ro", uri=True)
        tables = [t for (t,) in con.execute("select name from sqlite_master where type='table' and name like 'MBox-N3E%'")]
        out = []
        for t in tables:
            out += [r for (r,) in con.execute(f'select Profile from "{t}"')]
        return out
    except Exception:
        return []

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--serial", default=None); ap.add_argument("--dry-run", action="store_true"); ap.add_argument("--only", default=None, help="import just this Stream Dock profile (the first one with that name), next to what already exists"); ap.add_argument("--clean", action="store_true", help="remove previously imported profiles first (keeps Default)")
    args = ap.parse_args()
    if not args.serial:
        found = sorted(d[3:] for d in os.listdir(DST_ROOT) if d.startswith("mb-") and os.path.isdir(os.path.join(DST_ROOT, d))) if os.path.isdir(DST_ROOT) else []
        if len(found) != 1:
            sys.exit(f"Pass --serial: found {len(found)} Mirabox device(s) in {DST_ROOT}.")
        args.serial = found[0]
    device = f"mb-{args.serial}"
    pm_actions, plugin_of = {}, {}
    plugdir = os.path.dirname(os.path.dirname(PLUGIN_MANIFEST))
    for pdir in sorted(os.listdir(plugdir)):
        mf = os.path.join(plugdir, pdir, "manifest.json")
        if not os.path.isfile(mf): continue
        try: pmj = json.load(open(mf, encoding="utf8"))
        except Exception: continue
        for x in pmj.get("Actions", []):
            x = dict(x); x.setdefault("PropertyInspectorPath", pmj.get("PropertyInspectorPath", ""))
            pm_actions[x["UUID"]] = x; plugin_of[x["UUID"]] = pdir

    # 1. Collect the profiles Stream Dock lists for this device, in the order of its sidebar (DataCache.db keeps that order).
    order = stream_dock_order(args.serial)
    roots, uuid_to_h = [], {}
    for d in sorted(os.listdir(SRC)):
        p = os.path.join(SRC, d)
        if not os.path.isfile(os.path.join(p, "manifest.json")): continue
        j = load_json(p)
        if j.get("DeviceSerialNumber") != args.serial: continue
        if order and d not in order: continue
        page_ids = j.get("Pages", {}).get("Pages") or [d]
        pages = []
        for pid in page_ids:
            pp = p if pid == d else os.path.join(p, "profiles", pid)
            try: pages.append((pp, load_json(pp)))
            except Exception: pass
        sig = json.dumps([{k: {x: y for x, y in v.items() if x != "ActionID"} for k, v in sorted(pg.get("Actions", {}).items())} for _, pg in pages], sort_keys=True)
        h = d  # every profile Stream Dock lists is kept, even when two have the same content
        uuid_to_h[d[:-10] if d.endswith(".sdProfile") else d] = h
        roots.append((j.get("Name", "Profile"), pages, os.path.getmtime(os.path.join(p, "manifest.json")), h))
    print(f"{len(roots)} profiles for serial {args.serial}")
    out_dir0 = os.path.join(DST_ROOT, device)
    if args.clean and not args.dry_run and os.path.isdir(out_dir0):
        import shutil
        for e in os.listdir(out_dir0):
            if e == "Default.json": continue
            fp = os.path.join(out_dir0, e)
            shutil.rmtree(fp) if os.path.isdir(fp) else os.remove(fp)

    def plugin_instance(a, uuid, settings, ctx, pp):
            act = dict(pm_actions[uuid]); plug = plugin_of[uuid]
            icon_kind = {"systemvolume": "volume", "devicebrightness": "brightness", "multimedia": "multimedia", "inputsimulation": "super" if "super" in a.get("UUID", "") else None}.get(uuid.split(".")[-1])
            st = state_of(a, os.path.join(pp, "Images"), make_icon(icon_kind) if icon_kind else "actionDefaultImage")
            pi = abs_in(plugdir, plug, act.get("PropertyInspectorPath", ""))
            act_states = [{**state_of({}, "", "actionDefaultImage"), "image": convert_icon(os.path.join(plugdir, plug, x.get("Image", "")))} if x.get("Image") else state_of({}, "", "actionDefaultImage")
                          for x in act.get("States", [])] or [state_of({}, "", "actionDefaultImage")]
            inst = {"action": {"name": act["Name"], "uuid": act["UUID"], "plugin": plug, "tooltip": act.get("Tooltip", ""),
                               "icon": convert_icon(abs_in(plugdir, plug, act.get("Icon", ""))),
                               "disable_automatic_states": False, "visible_in_action_list": True, "supported_in_multi_actions": True,
                               "property_inspector": pi, "controllers": act.get("Controllers", ["Keypad"]), "encoder": None,
                               "states": act_states},
                    "context": ctx, "states": [st], "current_state": 0, "settings": settings, "children": None}
            return inst

    stats = collections.Counter(); skipped = collections.Counter(); used_names = collections.Counter()
    # Final profile id of every imported profile, so Scene Shift can point at it.
    scene_of, names_seen = {}, collections.Counter()
    for name, pages, _, h in sorted(roots, key=lambda r: order.index(r[3]) if r[3] in order else len(order)):
        b = sanitize(name); names_seen[b] += 1
        if names_seen[b] > 1: b = f"{b} {names_seen[b]}"
        scene_of[h] = (b, len(pages))
    out_dir = os.path.join(DST_ROOT, device)
    all_sorted = sorted(roots, key=lambda r: order.index(r[3]) if r[3] in order else len(order))
    todo = all_sorted
    if args.only:
        todo = [next((r for r in all_sorted if r[0] == args.only), None)]
        if todo[0] is None: sys.exit(f'No Stream Dock profile named "{args.only}".')
        if os.path.exists(os.path.join(out_dir, sanitize(args.only))) or os.path.exists(os.path.join(out_dir, sanitize(args.only) + ".json")):
            sys.exit(f'"{sanitize(args.only)}" already exists in OpenStreamDock: nothing imported.')
    for name, pages, _, _h in todo:
        base = scene_of[_h][0]
        for idx, (pp, pj) in enumerate(pages, 1):
            pid = base if len(pages) == 1 else f"{base}/Page {idx}"
            keys, sliders = [None] * 9, [None] * 3
            for pos, a in pj.get("Actions", {}).items():
                m = map_position(pos)
                if not m: skipped[f"position {pos}"] += 1; continue
                conv = convert_action(a, m[0], pm_actions)
                if not conv: skipped[a.get("UUID", "?").replace("com.hotspot.streamdock.", "")] += 1; continue
                uuid, settings = conv
                if uuid in BUILTIN:
                    bname, bicon, bctrl, *target = BUILTIN[uuid]
                    ctx = f"{device}.{pid}.{m[0]}.{m[1]}.0"
                    path_icon = f"opendeck/{bicon}.png" if bicon in ("multi-action", "toggle-action") else f"opendeck/streamdock/{bicon}.png"
                    st = state_of(a, os.path.join(pp, "Images"), path_icon)
                    bstate = {**state_of({}, "", path_icon), "image": path_icon}
                    inst = {"action": {"name": bname, "uuid": target[0] if target else uuid, "plugin": "opendeck", "tooltip": "", "icon": path_icon,
                                       "disable_automatic_states": False, "visible_in_action_list": True, "supported_in_multi_actions": False,
                                       "property_inspector": "", "controllers": bctrl, "encoder": None, "states": [bstate]},
                            "context": ctx, "states": [st], "current_state": 0, "settings": {}, "children": None}
                    if target:  # Operation Flow parent: import the child actions
                        kids = []
                        for idx, ch in enumerate(a.get("Actions") or [], 1):
                            cconv = convert_action(ch, "Keypad", pm_actions)
                            if not cconv or cconv[0] in BUILTIN or cconv[0] not in pm_actions:
                                skipped["multi action child: " + ch.get("UUID", "?").replace("com.hotspot.streamdock.", "")] += 1; continue
                            kids.append(plugin_instance(ch, cconv[0], cconv[1], f"{device}.{pid}.{m[0]}.{m[1]}.{idx}", pp))
                        inst["children"] = kids
                        if target[0] in ("opendeck.toggleaction", "com.hotspot.streamdock.multiactions.LunBo", "com.hotspot.streamdock.multiactions.random"): inst["states"] = [dict(st) for _ in range(max(1, len(kids)))]
                        stats["children"] += len(kids)
                    if uuid.endswith("profile.rotate"):
                        sid = str(a.get("Settings", {}).get("ProfileUUID", "") or "").replace(".sdProfile", "")
                        if sid in ("", "NextScene", "PreviousScene"):
                            inst["settings"] = {"profile": sid or "NextScene"}
                        elif sid in uuid_to_h and uuid_to_h[sid] in scene_of:
                            tb, tn = scene_of[uuid_to_h[sid]]
                            page = max(1, int(a.get("Settings", {}).get("PageIndex", 1) or 1))
                            inst["settings"] = {"profile": tb if tn == 1 else f"{tb}/Page {min(page, tn)}"}
                        else:
                            skipped["scene shift (target no longer exists)"] += 1; continue
                    (keys if m[0] == "Keypad" else sliders)[m[1]] = inst; stats[uuid.split(".")[-1]] += 1
                    continue
                kind, position = m
                ctx = f"{device}.{pid}.{kind}.{position}.0"
                inst = plugin_instance(a, uuid, settings, ctx, pp)
                (keys if kind == "Keypad" else sliders)[position] = inst; stats[uuid.split(".")[-1]] += 1
            path = os.path.join(out_dir, *pid.split("/")) + ".json"
            if not args.dry_run:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                json.dump({"id": pid, "keys": keys, "sliders": sliders, "infobars": []}, open(path, "w", encoding="utf8"), ensure_ascii=False, indent=1)
    if not args.dry_run and args.only:
        order_path = os.path.join(DST_ROOT, f"{device}.order.json")
        current = json.load(open(order_path, encoding="utf8")) if os.path.isfile(order_path) else []
        label = scene_of[todo[0][3]][0]
        if label not in current: current.insert(0, label)
        with open(order_path, "w", encoding="utf8") as f: json.dump(current, f, ensure_ascii=False)
    elif not args.dry_run:
        final, counts = [], collections.Counter()
        for name, _pages, _, _h in sorted(roots, key=lambda r: order.index(r[3]) if r[3] in order else len(order)):
            b = sanitize(name); counts[b] += 1
            final.append(b if counts[b] == 1 else f"{b} {counts[b]}")
        with open(os.path.join(DST_ROOT, f"{device}.order.json"), "w", encoding="utf8") as f: json.dump(final, f, ensure_ascii=False)
    print("imported actions:", dict(stats)); print("skipped (no equivalent yet):", dict(skipped.most_common(15)))

if __name__ == "__main__":
    main()

