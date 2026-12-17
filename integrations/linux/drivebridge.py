import os

from gi.repository import Gio, GLib, GObject

if GLib.get_prgname() == "nemo":
    from gi.repository import Nemo as FileManager
else:
    from gi.repository import Nautilus as FileManager

STATUS_FILE = os.path.join(GLib.get_user_runtime_dir(), "drivebridge.status")
REMEMBERED_FILES = 4000


def inside(path, parent):
    return path == parent or path.startswith(parent.rstrip(os.sep) + os.sep)


def parents(path):
    while True:
        yield path
        above = os.path.dirname(path)
        if above == path:
            return
        path = above


def parse(text):
    folders = []
    for line in text.splitlines():
        fields = line.split("\t")
        if fields[0] == "F" and len(fields) == 4:
            folders.append({"root": fields[1], "synced": fields[2] == "1", "syncing": fields[3] == "1", "S": set(), "P": [], "E": []})
        elif folders and len(fields) == 2 and fields[0] in ("S", "P", "E"):
            entries = folders[-1][fields[0]]
            (entries.add if fields[0] == "S" else entries.append)(fields[1])
    return folders


def status_of(folders, path):
    for folder in folders:
        if not inside(path, folder["root"]):
            continue
        if any(parent in folder["S"] for parent in parents(path)):
            return None
        if any(inside(path, failed) or inside(failed, path) for failed in folder["E"]):
            return "error"
        if any(inside(path, pending) or inside(pending, path) for pending in folder["P"]):
            return "syncing"
        if folder["synced"]:
            return "synced"
        return "syncing" if folder["syncing"] else None
    return None


def read_status():
    try:
        with open(STATUS_FILE, encoding="utf-8", errors="surrogateescape") as file:
            return parse(file.read())
    except OSError:
        return []


class DriveBridgeBadges(GObject.GObject, FileManager.InfoProvider):
    def __init__(self):
        super().__init__()
        self.folders = read_status()
        self.files = {}
        self.monitor = Gio.File.new_for_path(STATUS_FILE).monitor_file(Gio.FileMonitorFlags.WATCH_MOVES, None)
        self.monitor.connect("changed", self.refresh)

    def refresh(self, *_):
        previous, self.folders = self.folders, read_status()
        for path, file in list(self.files.items()):
            if status_of(previous, path) != status_of(self.folders, path):
                file.invalidate_extension_info()

    def update_file_info(self, file):
        if file.get_uri_scheme() == "file":
            path = file.get_location().get_path()
            self.files.pop(path, None)
            self.files[path] = file
            if len(self.files) > REMEMBERED_FILES:
                del self.files[next(iter(self.files))]
            status = status_of(self.folders, path)
            if status:
                file.add_emblem("drivebridge-" + status)
        return FileManager.OperationResult.COMPLETE
