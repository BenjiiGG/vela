"""Ejecuta un addon de Kodi dentro de VELA.

    python host.py <carpeta con `addons` y `userdata`>

Cada proceso atiende una sola petición, como hace Kodi. Para que abrir una
carpeta sea inmediato, VELA lo arranca antes de necesitarlo y le dice qué addon
va a ser (`warm`): el proceso carga por adelantado los módulos que ese addon
suele usar y espera la petición (`run`).
"""
import json
import os
import sys
import threading
import time
import types
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
# El código compilado va con los datos: ni la instalación ni los addons cambian.
sys.pycache_prefix = os.path.join(os.path.abspath(sys.argv[1]), "temp", "pycache")
sys.dont_write_bytecode = False
sys.path.insert(0, os.path.join(HERE, "kodi_api"))

import tweaks  # noqa: E402
import vela  # noqa: E402

#: Se precarga lo que aparece en al menos la mitad de las peticiones.
COMMON = 0.5
#: Tras acabar, cuánto se espera a los hilos que el addon deje en marcha.
LINGER = 300


class Host(object):
    def __init__(self, home):
        self.home = home
        self.addon = None
        self.folder = None
        self.base_modules = set()

    def prepare(self, addon):
        """Deja listo el entorno del addon. Es seguro repetirlo."""
        if self.addon == addon:
            return
        self.addon = vela.ADDON = addon
        self.folder = os.path.join(self.home, "addons", addon)
        self.manifest = ET.parse(os.path.join(self.folder, "addon.xml")).getroot()
        sys.path[1:1] = [self.folder]
        sys.path.extend(self._dependencies(self.manifest))
        sys.argv = ["plugin://%s/" % addon, "1", "", "resume:false"]
        os.chdir(self.folder)

    def _dependencies(self, manifest):
        """Carpetas de los `script.module.*` que pide, y de los que piden ellos."""
        found, pending, seen = [], [manifest], set()
        while pending:
            for entry in pending.pop().iter("import"):
                name = entry.get("addon") or ""
                path = os.path.join(self.home, "addons", name, "addon.xml")
                if name in seen or not os.path.isfile(path):
                    continue
                seen.add(name)
                dependency = ET.parse(path).getroot()
                pending.append(dependency)
                for extension in dependency.iter("extension"):
                    if extension.get("point") == "xbmc.python.module":
                        library = extension.get("library") or "lib"
                        # `futures` sustituye a un módulo que Python 3 ya trae.
                        if name != "script.module.futures":
                            found.append(os.path.join(os.path.dirname(path), library))
        return found

    # --- Precarga ---

    def _memory(self):
        return os.path.join(self.home, "temp", "precarga", self.addon + ".json")

    def _remembered(self):
        try:
            with open(self._memory(), encoding="utf-8") as file:
                return json.load(file)
        except (OSError, ValueError):
            return {"runs": 0, "modules": {}}

    def preload(self):
        memory = self._remembered()
        enough = memory["runs"] * COMMON
        for name, times in memory["modules"].items():
            if times >= enough:
                try:
                    __import__(name)
                except BaseException:
                    # Si falla aquí, fallará también al usarlo, y ahí se verá.
                    continue

    def remember(self):
        memory = self._remembered()
        if memory["runs"] >= 40:
            # Que pese más lo reciente.
            memory["runs"] //= 2
            memory["modules"] = {name: times / 2 for name, times in memory["modules"].items() if times > 1}
        memory["runs"] += 1
        for name, module in list(sys.modules.items()):
            if name in self.base_modules or name.startswith("__") or not getattr(module, "__file__", None):
                continue
            memory["modules"][name] = memory["modules"].get(name, 0) + 1
        path = self._memory()
        os.makedirs(os.path.dirname(path), exist_ok=True)
        temporary = "%s.%d" % (path, os.getpid())
        try:
            with open(temporary, "w", encoding="utf-8") as file:
                json.dump(memory, file)
            os.replace(temporary, path)
        except OSError:
            pass

    # --- Ejecución ---

    def _script(self, point):
        for extension in self.manifest.iter("extension"):
            if extension.get("point") == point:
                return extension.get("library")
        raise RuntimeError("El addon no tiene %s" % point)

    def run(self, message):
        self.prepare(message["addon"])
        vela.STARTED.set()
        action = message.get("action", "plugin")
        if action == "settings":
            import xbmcaddon

            xbmcaddon.Addon().openSettings()
            return
        script = self._script("xbmc.service" if action == "service" else "xbmc.python.pluginsource")
        base, _, query = message.get("url", "").partition("?")
        if base:
            # En el sitio: hay módulos precargados que ya tienen esta lista.
            sys.argv[:] = [base, "1", "?" + query if query else "", "resume:false"]
        if action == "plugin":
            tweaks.apply(self.addon)
        path = os.path.join(self.folder, script)
        with open(path, "rb") as file:
            code = compile(file.read(), path, "exec")
        # Módulo aparte: el addon no debe pisar los nombres de este archivo.
        main = sys.modules["__main__"] = types.ModuleType("__main__")
        main.__file__ = path
        exec(code, main.__dict__)


def _wait_for_threads():
    end = time.time() + LINGER
    current = threading.current_thread()
    for thread in threading.enumerate():
        while thread is not current and not thread.daemon and thread.is_alive():
            if vela.ABORT.is_set() or time.time() > end:
                return
            thread.join(0.2)


def main():
    home = os.path.abspath(sys.argv[1])
    vela.connect(home)
    host = Host(home)
    host.base_modules = set(sys.modules)
    vela.send("hello", python=sys.version.split()[0])
    while True:
        message = vela.next_message()
        if message is None:
            os._exit(0)
        if message["t"] == "warm":
            try:
                host.prepare(message["addon"])
                host.preload()
            except BaseException:
                vela.report_exception("warm")
            vela.send("ready")
            continue
        break
    problem = None
    try:
        host.run(message)
    except SystemExit:
        pass
    except BaseException:
        problem = vela.describe_exception()
    if problem is None and message.get("action", "plugin") == "plugin":
        host.remember()
    vela.send("done", problem=problem)
    _wait_for_threads()
    vela.send("bye")
    os._exit(0)


if __name__ == "__main__":
    main()
