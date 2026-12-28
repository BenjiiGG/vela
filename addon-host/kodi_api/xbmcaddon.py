"""Módulo `xbmcaddon` de Kodi: datos, textos y ajustes de cada addon."""
import msvcrt
import os
import re
import threading
import time
import xml.etree.ElementTree as ET

import tweaks
import vela

_LANGUAGES = ("resource.language.en_gb", "English", "resource.language.es_es", "Spanish")
_PO_ENTRY = re.compile(
    r'msgctxt "#(\d+)"\s*msgid ((?:"(?:[^"\\]|\\.)*"\s*)+)msgstr ((?:"(?:[^"\\]|\\.)*"\s*)+)'
)
_QUOTED = re.compile(r'"((?:[^"\\]|\\.)*)"')
_ESCAPES = {"n": "\n", "t": "\t", '"': '"', "\\": "\\"}
_NEUTRAL = {
    "bool": "false", "number": "0", "enum": "0", "slider": "0", "boolean": "false", "integer": "0",
}
# Piezas del propio Kodi que algunos addons consultan. VELA hace su trabajo.
_BUILT_IN = ("xbmc.", "kodi.", "inputstream.")
_stores = {}
_lock = threading.RLock()


def _unquote(text):
    joined = "".join(_QUOTED.findall(text))
    return re.sub(r"\\(.)", lambda match: _ESCAPES.get(match.group(1), match.group(1)), joined)


def _load_strings(folder):
    strings = {}
    for language in _LANGUAGES:
        path = os.path.join(folder, "resources", "language", language, "strings.po")
        try:
            with open(path, encoding="utf-8", errors="replace") as file:
                content = file.read()
        except OSError:
            continue
        for number, original, translated in _PO_ENTRY.findall(content):
            text = _unquote(translated) or _unquote(original)
            if text:
                strings[int(number)] = text
    return strings


class _Lock(object):
    """Varios procesos pueden guardar ajustes del mismo addon a la vez."""

    def __init__(self, path):
        self._path = path

    def __enter__(self):
        _lock.acquire()
        os.makedirs(os.path.dirname(self._path), exist_ok=True)
        self._file = open(self._path + ".lock", "a+b")
        for _ in range(100):
            try:
                self._file.seek(0)
                msvcrt.locking(self._file.fileno(), msvcrt.LK_NBLCK, 1)
                return self
            except OSError:
                time.sleep(0.02)
        return self

    def __exit__(self, *_):
        try:
            self._file.seek(0)
            msvcrt.locking(self._file.fileno(), msvcrt.LK_UNLCK, 1)
        except OSError:
            pass
        self._file.close()
        _lock.release()


class _Store(object):
    """Lo que comparten todas las instancias de `Addon` del mismo addon."""

    def __init__(self, name):
        self.name = name
        self.folder = os.path.join(vela.HOME, "addons", name)
        manifest = os.path.join(self.folder, "addon.xml")
        if os.path.isfile(manifest):
            self.manifest = ET.parse(manifest).getroot()
        elif name.startswith(_BUILT_IN):
            import xbmc

            self.manifest = ET.Element("addon", id=name, name="Kodi", version=xbmc.VERSION)
        else:
            raise RuntimeError("Unknown addon id '%s'." % name)
        self.file = os.path.join(vela.HOME, "userdata", "addon_data", name, "settings.xml")
        self.defaults = {}
        self._neutral = {}
        self._strings = None
        self._values = {}
        self._stamp = None
        definition = os.path.join(self.folder, "resources", "settings.xml")
        self.definition = None
        if os.path.isfile(definition):
            try:
                self.definition = ET.parse(definition).getroot()
            except ET.ParseError:
                vela.report_exception("settings")
        if self.definition is not None:
            for entry in self.definition.iter("setting"):
                if entry.get("id"):
                    default = entry.get("default") or entry.findtext("default") or ""
                    options = (entry.get("values") or "").split("|")
                    if entry.get("type") == "enum" and default in options:
                        # Se guarda la posición, aunque algunos escriban el texto.
                        default = str(options.index(default))
                    # Sin valor por defecto, Kodi da el neutro de cada tipo.
                    neutral = _NEUTRAL.get(entry.get("type"))
                    if neutral is not None:
                        self._neutral[entry.get("id")] = default or neutral
                    self.defaults[entry.get("id")] = default or neutral or ""
        self.defaults.update(tweaks.DEFAULTS.get(name, {}))

    @property
    def strings(self):
        if self._strings is None:
            self._strings = _load_strings(self.folder)
        return self._strings

    def _read(self):
        try:
            root = ET.parse(self.file).getroot()
        except (OSError, ET.ParseError):
            root = ET.Element("settings", version="2")
        return root

    def values(self):
        try:
            stat = os.stat(self.file)
            stamp = (stat.st_mtime_ns, stat.st_size)
        except OSError:
            stamp = None
        with _lock:
            if stamp != self._stamp or stamp is None:
                values = dict(self.defaults)
                for entry in self._read().iter("setting"):
                    key = entry.get("id")
                    values[key] = entry.text or entry.get("value") or self._neutral.get(key, "")
                self._values, self._stamp = values, stamp
            return self._values

    def save(self, changes):
        current = self.values()
        changes = {key: value for key, value in changes.items() if current.get(key) != value}
        # Hay addons que piden los ajustes hasta que existe el archivo.
        if not changes and os.path.isfile(self.file):
            return
        with _Lock(self.file):
            root = self._read()
            known = {entry.get("id"): entry for entry in root.iter("setting")}
            for key, value in changes.items():
                entry = known.get(key)
                if entry is None:
                    entry = ET.SubElement(root, "setting", id=key)
                entry.attrib.pop("default", None)
                entry.attrib.pop("value", None)
                entry.text = value
            temporary = "%s.%d.tmp" % (self.file, os.getpid())
            ET.ElementTree(root).write(temporary, encoding="utf-8")
            for attempt in range(50):
                try:
                    os.replace(temporary, self.file)
                    break
                except PermissionError:
                    # Otro proceso lo está leyendo en este instante.
                    time.sleep(0.02)
            self._stamp = None
        vela.send("settings", addon=self.name)


def is_installed(name):
    folder = os.path.join(vela.HOME, "addons", name)
    return name.startswith(_BUILT_IN) or os.path.isfile(os.path.join(folder, "addon.xml"))


def _store(name):
    with _lock:
        if name not in _stores:
            _stores[name] = _Store(name)
        return _stores[name]


class Addon(object):
    def __init__(self, id=None):
        self._store = _store(id or vela.ADDON)

    def getAddonInfo(self, id):
        key, manifest, folder = id.lower(), self._store.manifest, self._store.folder
        if key == "path":
            return folder + os.sep
        if key == "profile":
            return "special://profile/addon_data/%s/" % self._store.name
        if key == "author":
            return manifest.get("provider-name") or ""
        if key in ("id", "name", "version"):
            return manifest.get(key) or ""
        if key in ("icon", "fanart"):
            relative = manifest.findtext(".//assets/" + key)
            if not relative:
                relative = "icon.png" if key == "icon" else "fanart.jpg"
            path = os.path.join(folder, os.path.normpath(relative.strip()))
            return path if os.path.isfile(path) else ""
        if key == "type":
            return "xbmc.python.pluginsource"
        texts = {entry.get("lang", "en")[:2]: entry.text or "" for entry in manifest.iter(key)}
        return texts.get("es") or texts.get("en") or next(iter(texts.values()), "")

    def getLocalizedString(self, id):
        return self._store.strings.get(int(id), "")

    def getSetting(self, id):
        return self._store.values().get(id, "")

    getSettingString = getSetting

    def getSettingBool(self, id):
        return self.getSetting(id).lower() == "true"

    def getSettingInt(self, id):
        return int(float(self.getSetting(id) or 0))

    def getSettingNumber(self, id):
        return float(self.getSetting(id) or 0)

    def setSetting(self, id, value):
        self._store.save({id: _text(value)})
        return True

    setSettingBool = setSettingInt = setSettingNumber = setSettingString = setSetting

    def getSettings(self):
        return Settings(self)

    def openSettings(self):
        _show_settings(self)


class Settings(object):
    """API nueva de ajustes, con listas."""

    def __init__(self, addon):
        self._addon = addon

    def getBool(self, id):
        return self._addon.getSettingBool(id)

    def getInt(self, id):
        return self._addon.getSettingInt(id)

    def getNumber(self, id):
        return self._addon.getSettingNumber(id)

    def getString(self, id):
        return self._addon.getSetting(id)

    def setBool(self, id, value):
        self._addon.setSetting(id, value)

    setInt = setNumber = setString = setBool

    def getStringList(self, id):
        value = self._addon.getSetting(id)
        return value.split("|") if value else []

    def getBoolList(self, id):
        return [item == "true" for item in self.getStringList(id)]

    def getIntList(self, id):
        return [int(item) for item in self.getStringList(id)]

    def getNumberList(self, id):
        return [float(item) for item in self.getStringList(id)]

    def setStringList(self, id, values):
        self._addon.setSetting(id, "|".join(_text(value) for value in values))

    setBoolList = setIntList = setNumberList = setStringList


def _text(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value)


# --- Pantalla de ajustes ---


def _show_settings(addon):
    store = addon._store
    if store.definition is None:
        vela.send("toast", title=addon.getAddonInfo("name"), text="Este addon no tiene ajustes.", tone="info")
        return
    reader = _read_modern if store.definition.get("version") else _read_classic
    fields, actions = reader(addon, store.definition)
    answer = vela.ask("form", title=addon.getAddonInfo("name"), fields=fields)
    if not isinstance(answer, dict) or answer.get("action") == "cancel":
        return
    known = {field["id"]: field for field in fields if field.get("id")}
    changes = {}
    for key, value in (answer.get("values") or {}).items():
        field = known.get(key)
        if field is None:
            continue
        # Los formularios trabajan con la posición; aquí se guarda lo que espera el addon.
        if field["type"] == "list" and field.get("stored"):
            position = int(value)
            if not 0 <= position < len(field["stored"]):
                continue
            value = field["stored"][position]
        changes[key] = _text(value)
    store.save(changes)
    action = actions.get(answer.get("action"))
    if action:
        import xbmc

        action = action.replace("$ID", store.name).replace("$CWD", store.folder)
        xbmc.executebuiltin(action)


def _translate(addon, text):
    text = (text or "").strip()
    return addon.getLocalizedString(text) if text.isdigit() else text


def _choice(field, value, stored, labels):
    field.update(type="list", options=labels, stored=stored)
    field["value"] = stored.index(value) if value in stored else 0


def _read_classic(addon, root):
    fields, actions = [], {}
    values = addon._store.values()
    # Los más antiguos ponen los ajustes sueltos, sin categorías.
    for category in root.findall("category") or [root]:
        section = _translate(addon, category.get("label"))
        if section.startswith("$INFO"):
            section = "General"
        for entry in category.iter("setting"):
            kind, key = entry.get("type") or "text", entry.get("id")
            field = {
                "id": key,
                "type": "label",
                "label": _translate(addon, entry.get("label")),
                "section": section,
                "visible": entry.get("visible") or "true",
                "enabled": entry.get("enable") or entry.get("enabled") or "true",
            }
            # Todas cuentan: las condiciones se refieren a otras por su distancia.
            fields.append(field)
            value = values.get(key, "")
            options = entry.get("lvalues") or entry.get("values") or ""
            labels = [_translate(addon, option) for option in options.split("|")] if options else []
            if kind in ("lsep", "sep") or not key:
                field["type"] = "separator"
            elif kind == "bool":
                field.update(type="bool", value=value.lower() == "true")
            elif kind == "enum" and labels:
                _choice(field, value, [str(index) for index in range(len(labels))], labels)
            elif kind in ("labelenum", "select") and labels:
                stored = (entry.get("values") or "").split("|") if entry.get("values") else labels
                raw = options.split("|")
                # Kodi guarda el número del texto cuando viene de `lvalues`.
                _choice(field, value, stored if value in stored or value not in raw else raw, labels)
            elif kind == "action":
                field["type"] = "action"
                actions[key] = entry.get("action") or ""
            elif kind in ("number", "slider"):
                field.update(type="number", value=value)
                limits = [part for part in (entry.get("range") or "").split(",") if part]
                if limits:
                    field.update(min=float(limits[0]), max=float(limits[-1]))
            elif kind in ("folder", "file", "text", "ipaddress", "date", "time", "labelenum", "enum", "select"):
                hidden = "hidden" in (entry.get("option") or "")
                field.update(type="password" if hidden else "text", value=value)
    return fields, actions


def _read_modern(addon, root):
    fields, actions = [], {}
    values = addon._store.values()
    for category in root.iter("category"):
        section = _translate(addon, category.get("label"))
        for group in category.iter("group"):
            if group.get("label"):
                fields.append({"type": "separator", "id": None, "section": section,
                               "label": _translate(addon, group.get("label")),
                               "visible": "true", "enabled": "true"})
            for entry in group.iter("setting"):
                key, kind = entry.get("id"), entry.get("type") or "string"
                control = entry.find("control")
                control = control if control is not None else ET.Element("control")
                value = values.get(key, "")
                field = {
                    "id": key,
                    "type": "text",
                    "label": _translate(addon, entry.get("label")),
                    "section": section,
                    "value": value,
                    "visible": (entry.findtext("visible") or "true").strip(),
                    "enabled": (entry.findtext("enable") or "true").strip(),
                }
                fields.append(field)
                options = entry.findall("./constraints/options/option")
                if kind == "boolean":
                    field.update(type="bool", value=value.lower() == "true")
                elif options:
                    _choice(field, value, [(option.text or "").strip() for option in options],
                            [_translate(addon, option.get("label")) for option in options])
                elif kind == "action":
                    field["type"] = "action"
                    actions[key] = entry.findtext("data") or ""
                elif kind in ("integer", "number"):
                    field["type"] = "number"
                    low, high = entry.findtext("./constraints/minimum"), entry.findtext("./constraints/maximum")
                    if low and high:
                        field.update(min=float(low), max=float(high))
                elif control.findtext("hidden") == "true":
                    field["type"] = "password"
    return fields, actions
