"""Puente entre un addon y VELA.

VELA y este proceso se hablan con una línea de JSON por mensaje: VELA escribe en
la entrada estándar y lee de la salida. Los módulos `xbmc*` se apoyan en este.
"""
import itertools
import json
import os
import queue
import sys
import threading
import time
import weakref

HOME = ""
ADDON = ""
STARTED = threading.Event()
ABORT = threading.Event()

#: Propiedades de ventana. Kodi las comparte entre todos los addons; VELA las
#: reparte entre los procesos.
PROPERTIES = {}
#: Último estado del reproductor que ha contado VELA.
PLAYER = {"active": False, "paused": False, "url": "", "time": 0.0, "total": 0.0}

_out = None
_out_lock = threading.Lock()
_ids = itertools.count(1)
_answers = {}
_cancelled = set()
_runs = queue.Queue()
_callbacks = queue.Queue()
_players = weakref.WeakSet()
_monitors = weakref.WeakSet()


def send(message, /, **data):
    data["t"] = message
    line = json.dumps(data, ensure_ascii=False, default=str) + "\n"
    with _out_lock:
        _out.write(line.encode("utf-8", "replace"))
        _out.flush()


def ask(kind, **data):
    """Pregunta algo al usuario y espera. `None` si cancela o se aborta."""
    number = next(_ids)
    box = queue.Queue(1)
    _answers[number] = box
    send("ask", id=number, kind=kind, **data)
    try:
        while not ABORT.is_set():
            try:
                return box.get(timeout=0.2)
            except queue.Empty:
                continue
        return None
    finally:
        _answers.pop(number, None)


def next_id():
    return next(_ids)


def is_cancelled(number):
    return ABORT.is_set() or number in _cancelled


def watch_player(player):
    _players.add(player)


def watch_settings(monitor):
    _monitors.add(monitor)


def set_property(window, key, value):
    PROPERTIES.setdefault(window, {})[key] = value
    send("prop", window=window, key=key, value=value)


def _notify(targets, name, *args):
    for target in list(targets):
        method = getattr(target, name, None)
        if method is not None:
            _callbacks.put((method, args))


def _run_callbacks():
    # Kodi llama a los addons desde un único hilo; aquí igual.
    while True:
        method, args = _callbacks.get()
        try:
            method(*args)
        except Exception:
            report_exception("callback")


def _on_player(message):
    event = message.get("event")
    PLAYER.update(message.get("state") or {})
    if event == "started":
        _notify(_players, "onPlayBackStarted")
        _notify(_players, "onAVStarted")
    elif event in ("stopped", "ended", "paused", "resumed", "error"):
        _notify(_players, "onPlayBack" + event.capitalize())
    elif event == "seek":
        _notify(_players, "onPlayBackSeek", int(PLAYER["time"] * 1000), 0)


def _read(stream):
    for raw in iter(stream.readline, b""):
        try:
            message = json.loads(raw.decode("utf-8"))
        except ValueError:
            continue
        kind = message.get("t")
        if kind == "answer":
            box = _answers.get(message.get("id"))
            if box is not None and box.empty():
                box.put(message.get("value"))
        elif kind == "cancel":
            _cancelled.add(message.get("id"))
        elif kind == "prop":
            PROPERTIES.setdefault(message["window"], {})[message["key"]] = message["value"]
        elif kind == "player":
            _on_player(message)
        elif kind == "settings":
            if message.get("addon") == ADDON:
                _notify(_monitors, "onSettingsChanged")
        elif kind == "abort":
            ABORT.set()
        elif kind in ("run", "warm"):
            _runs.put(message)
    # VELA ha cerrado la tubería: ya no queda nadie a quien servir.
    ABORT.set()
    _runs.put(None)
    if not STARTED.is_set():
        os._exit(0)


def connect(home):
    """Reserva la salida estándar para los mensajes y empieza a escuchar."""
    global _out, HOME
    HOME = home
    _out = os.fdopen(os.dup(1), "wb", buffering=0)
    # Lo que impriman los addons o sus programas no debe mezclarse.
    null = os.open(os.devnull, os.O_WRONLY)
    os.dup2(null, 1)
    os.dup2(null, 2)
    sys.stdout = sys.stderr = open(os.devnull, "w", encoding="utf-8")
    source = os.fdopen(os.dup(0), "rb")
    os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
    threading.Thread(target=_read, args=(source,), daemon=True).start()
    threading.Thread(target=_run_callbacks, daemon=True).start()


def next_message():
    return _runs.get()


def describe_exception():
    """Tipo de error y dónde ha ocurrido. Sin el texto del mensaje, que puede
    llevar direcciones con claves."""
    kind, _, trace = sys.exc_info()
    places = []
    while trace is not None:
        code = trace.tb_frame.f_code
        places.append(
            "%s:%d %s" % (os.path.basename(code.co_filename), trace.tb_lineno, code.co_name)
        )
        trace = trace.tb_next
    return {"kind": getattr(kind, "__name__", "Error"), "trace": places[-6:]}


def report_exception(where):
    send("problem", where=where, **describe_exception())


def _write_certificates(path):
    """El `cacert.pem` que trae Kodi, con las autoridades en las que confía Windows."""
    if not path.startswith(os.path.join(HOME, "system")):
        return
    try:
        if time.time() - os.path.getmtime(path) < 86400:
            return
    except OSError:
        pass
    import ssl

    server = ssl.Purpose.SERVER_AUTH.oid
    trusted = [
        ssl.DER_cert_to_PEM_cert(content)
        for store in ("ROOT", "CA")
        for content, encoding, use in ssl.enum_certificates(store)
        if encoding == "x509_asn" and (use is True or server in use)
    ]
    os.makedirs(os.path.dirname(path), exist_ok=True)
    temporary = "%s.%d.tmp" % (path, os.getpid())
    with open(temporary, "w", encoding="ascii") as file:
        file.write("".join(trusted))
    try:
        os.replace(temporary, path)
    except PermissionError:
        # Otro proceso lo está leyendo; ese ya es reciente.
        os.remove(temporary)


def translate(path):
    """`special://...` a una ruta de este equipo."""
    if isinstance(path, bytes):
        path = path.decode("utf-8")
    if not path.startswith("special://"):
        return path
    root, _, rest = path[len("special://"):].partition("/")
    folders = {
        "home": "",
        "profile": "userdata",
        "masterprofile": "userdata",
        "userdata": "userdata",
        "database": "userdata/Database",
        "thumbnails": "userdata/Thumbnails",
        "temp": "temp",
        "logpath": "temp",
        "xbmc": "system",
        "xbmcbin": "system",
        "skin": "skin",
        "subtitles": "temp",
    }
    result = os.path.normpath(os.path.join(HOME, folders.get(root.lower(), root), rest))
    if os.path.basename(result) == "cacert.pem":
        _write_certificates(result)
    return result + os.sep if path.endswith(("/", "\\")) else result
