"""Módulo `xbmc` de Kodi, servido por VELA."""
import json
import re
import time

import vela
from vela import PLAYER

LOGDEBUG, LOGINFO, LOGWARNING, LOGERROR, LOGFATAL, LOGNONE = range(6)
LOGNOTICE, LOGSEVERE = LOGINFO, LOGFATAL
PLAYLIST_MUSIC, PLAYLIST_VIDEO = 0, 1
ISO_639_1, ISO_639_2, ENGLISH_NAME = 0, 1, 2
SERVER_WEBSERVER, SERVER_AIRPLAYSERVER, SERVER_UPNPSERVER, SERVER_UPNPRENDERER = range(4)
SERVER_EVENTSERVER, SERVER_JSONRPCSERVER, SERVER_ZEROCONF = 4, 5, 6
DRIVE_NOT_READY = 1
TRAY_CLOSED_MEDIA_PRESENT = 96
VERSION = "21.3"

_LABELS = {
    "system.buildversion": "21.3 (21.3.0) Git:20251031-vela",
    "system.buildversionshort": "21.3",
    "system.builddate": "2025-10-31",
    "system.osversioninfo": "Windows 11",
    "system.language": "Spanish",
    "system.friendlyname": "VELA",
    "system.profilename": "Master user",
    "system.screenresolution": "1920x1080 - Full Screen",
    "system.screenwidth": "1920",
    "system.screenheight": "1080",
    "system.cpuusage": "5%",
    "system.memory(total)": "8192 MB",
    "system.memory(free)": "4096 MB",
}


def log(msg, level=LOGDEBUG):
    # Los registros de los addons suelen llevar direcciones y cuentas.
    pass


def sleep(timemillis):
    vela.ABORT.wait(max(0, timemillis) / 1000.0)


def translatePath(path):
    return vela.translate(path)


validatePath = makeLegalFilename = translatePath


def executebuiltin(function, wait=False):
    match = re.match(r"\s*(?:XBMC\.)?([\w.]+)\s*(?:\((.*)\))?\s*$", function, re.S | re.I)
    if match is None:
        return
    name, inside = match.group(1).lower(), match.group(2) or ""
    if name == "notification":
        parts = [part.strip() for part in inside.split(",")]
        vela.send("toast", title=parts[0], text=parts[1] if len(parts) > 1 else "", tone="info")
    elif name == "addon.opensettings":
        import xbmcaddon

        xbmcaddon.Addon(inside.strip("\"' ")).openSettings()
    else:
        vela.send("builtin", name=name, args=_arguments(inside))


def _arguments(inside):
    """Separa por comas respetando paréntesis y comillas, como hace Kodi."""
    parts, depth, quoted, current = [], 0, False, ""
    for char in inside:
        if char == '"':
            quoted = not quoted
            continue
        if not quoted:
            depth += (char == "(") - (char == ")")
            if char == "," and depth <= 0:
                parts.append(current.strip())
                current = ""
                continue
        current += char
    parts.append(current.strip())
    return [part for part in parts if part]


def getInfoLabel(cLine):
    key = cLine.lower()
    if key in _LABELS:
        return _LABELS[key]
    match = re.match(r"window\((\w+)\)\.property\((.+)\)$", cLine, re.I)
    if match:
        window = 10000 if match.group(1).lower() == "home" else match.group(1)
        return vela.PROPERTIES.get(int(window) if str(window).isdigit() else 0, {}).get(match.group(2).lower(), "")
    match = re.match(r"system\.addontitle\((.+)\)$", cLine, re.I)
    if match:
        import xbmcaddon

        try:
            return xbmcaddon.Addon(match.group(1)).getAddonInfo("name")
        except RuntimeError:
            return ""
    return ""


getInfoImage = getInfoLabel


def _condition(text):
    text = text.strip()
    if text.startswith("!"):
        return not _condition(text[1:])
    key = text.lower()
    match = re.match(r"system\.(?:hasaddon|addonisenabled)\(\"?([\w.\-]+)\"?\)$", key)
    if match:
        import xbmcaddon

        return xbmcaddon.is_installed(match.group(1))
    playing = PLAYER["active"]
    return {
        "true": True,
        "system.platform.windows": True,
        "system.internetstate": True,
        "player.hasmedia": playing,
        "player.hasvideo": playing,
        "player.playing": playing and not PLAYER["paused"],
        "player.paused": playing and PLAYER["paused"],
        "videoplayer.isfullscreen": playing,
        "window.isvisible(fullscreenvideo)": playing,
        "window.isvisible(12005)": playing,
        "window.isactive(fullscreenvideo)": playing,
        "window.ismedia": not playing,
    }.get(key, False)


def getCondVisibility(condition):
    condition = condition.replace("[", "").replace("]", "")
    return any(
        all(_condition(part) for part in option.split("+")) for option in condition.split("|")
    )


def executeJSONRPC(jsonrpccommand):
    try:
        request = json.loads(jsonrpccommand)
    except ValueError:
        return json.dumps(
            {"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "Parse error."}}
        )
    if isinstance(request, list):
        return json.dumps([_rpc(item) for item in request])
    return json.dumps(_rpc(request))


def _rpc(request):
    method, params = request.get("method", ""), request.get("params") or {}
    answer = {"jsonrpc": "2.0", "id": request.get("id", 1)}
    if not isinstance(params, dict):
        params = {}
    limits = {"start": 0, "end": 0, "total": 0}
    simple = {
        "jsonrpc.ping": "pong",
        "jsonrpc.version": {"version": {"major": 13, "minor": 5, "patch": 0}},
        "application.getproperties": {
            "version": {"major": 21, "minor": 3, "revision": "vela", "tag": "stable"},
            "volume": 100,
            "muted": False,
            "name": "Kodi",
        },
        "profiles.getcurrentprofile": {"label": "Master user", "thumbnail": "", "lockmode": 0},
        "favourites.getfavourites": {"favourites": None, "limits": limits},
        "player.getactiveplayers": [{"playerid": 1, "playertype": "internal", "type": "video"}]
        if PLAYER["active"]
        else [],
        "videolibrary.getmovies": {"limits": limits, "movies": []},
        "videolibrary.gettvshows": {"limits": limits, "tvshows": []},
        "videolibrary.getepisodes": {"limits": limits, "episodes": []},
    }
    key = method.lower()
    if key in simple:
        answer["result"] = simple[key]
    elif key == "settings.getsettingvalue":
        answer["result"] = {"value": _SETTINGS.get(params.get("setting"))}
    elif key == "addons.getaddondetails":
        answer.update(_addon_details(params.get("addonid", "")))
    elif key == "xbmc.getinfolabels":
        answer["result"] = {label: getInfoLabel(label) for label in params.get("labels", [])}
    else:
        answer["result"] = "OK"
    return answer


_SETTINGS = {
    "locale.language": "resource.language.es_es",
    "network.usehttpproxy": False,
    "network.curlclienttimeout": 30,
    "services.webserver": False,
    "services.webserverport": 8080,
    "subtitles.languages": ["Spanish"],
    "locale.audiolanguage": "Spanish",
    "locale.subtitlelanguage": "Spanish",
    "debug.showloginfo": False,
    "lookandfeel.skin": "skin.estuary",
}


def _addon_details(name):
    import xbmcaddon

    try:
        addon = xbmcaddon.Addon(name)
    except RuntimeError:
        return {"error": {"code": -32602, "message": "Invalid params."}}
    return {
        "result": {
            "addon": {
                "addonid": name,
                "name": addon.getAddonInfo("name"),
                "version": addon.getAddonInfo("version"),
                "enabled": True,
                "installed": True,
                "type": "xbmc.python.pluginsource",
            }
        }
    }


def getSkinDir():
    return "skin.estuary"


def getLanguage(format=ENGLISH_NAME, region=False):
    return {ISO_639_1: "es-es" if region else "es", ISO_639_2: "spa"}.get(format, "Spanish")


def convertLanguage(language, format):
    known = [("es", "spa", "Spanish"), ("en", "eng", "English"), ("ca", "cat", "Catalan"),
             ("fr", "fre", "French"), ("it", "ita", "Italian"), ("pt", "por", "Portuguese"),
             ("de", "ger", "German"), ("ja", "jpn", "Japanese"), ("la", "lat", "Latin")]
    for names in known:
        if language.lower() in [name.lower() for name in names]:
            return names[format]
    return ""


def getLocalizedString(id):
    return {222: "Cancelar", 186: "Aceptar", 106: "No", 107: "Sí", 1223: "Desactivado"}.get(id, "")


def getSupportedMedia(mediaType):
    return ".mkv|.mp4|.m4v|.avi|.mov|.webm|.ts|.m2ts|.mpg|.mpeg|.wmv|.flv|.m3u8|.mpd"


def getIPAddress():
    return "127.0.0.1"


def getUserAgent():
    return "Kodi/21.3 (Windows NT 10.0.22631; Win64; x64) App_Bitness/64 Version/21.3"


def getRegion(id):
    return {"dateshort": "%d/%m/%Y", "datelong": "%d de %B de %Y", "time": "%H:%M:%S",
            "meridiem": "", "tempunit": "°C", "speedunit": "km/h"}.get(id, "")


def getGlobalIdleTime():
    return 0


def getCacheThumbName(path):
    import zlib

    return "%08x.tbn" % (zlib.crc32(path.lower().encode("utf-8")) & 0xFFFFFFFF)


def getFreeMem():
    return 4096


def startServer(typ, bStart, bWait=False):
    return False


def playSFX(filename, useCached=True):
    pass


def stopSFX():
    pass


def enableNavSounds(yesNo):
    pass


def shutdown():
    pass


restart = shutdown


class Monitor(object):
    def __new__(cls, *args, **kwargs):
        # Muchas subclases no llaman a `super().__init__()`.
        self = object.__new__(cls)
        vela.watch_settings(self)
        return self

    def __init__(self, *args, **kwargs):
        pass

    def abortRequested(self):
        return vela.ABORT.is_set()

    def waitForAbort(self, timeout=0):
        return vela.ABORT.wait(timeout if timeout and timeout > 0 else None)

    def onSettingsChanged(self):
        pass


def __getattr__(name):
    # `xbmc.abortRequested`, de las versiones antiguas.
    if name == "abortRequested":
        return vela.ABORT.is_set()
    if name == "InfoTagVideo":
        import xbmcgui

        return xbmcgui.InfoTagVideo
    raise AttributeError(name)


class PlayList(object):
    _lists = {}

    def __new__(cls, playList=PLAYLIST_VIDEO):
        # Hay una única lista de cada tipo.
        if playList not in cls._lists:
            self = object.__new__(cls)
            self._items = []
            cls._lists[playList] = self
        return cls._lists[playList]

    def add(self, url, listitem=None, index=-1):
        entry = (url, listitem)
        self._items.append(entry) if index < 0 else self._items.insert(index, entry)

    def clear(self):
        del self._items[:]

    def remove(self, filename):
        self._items[:] = [item for item in self._items if item[0] != filename]

    def size(self):
        return len(self._items)

    __len__ = size

    def __getitem__(self, index):
        return self._items[index][1]

    def getPlayListId(self):
        return PLAYLIST_VIDEO

    def getposition(self):
        return 0 if self._items else -1

    def shuffle(self):
        pass

    unshuffle = shuffle

    def load(self, filename):
        return False


class Player(object):
    def __new__(cls, *args, **kwargs):
        self = object.__new__(cls)
        vela.watch_player(self)
        return self

    def __init__(self, *args, **kwargs):
        pass

    def play(self, item="", listitem=None, windowed=False, startpos=-1):
        entries = [(item, listitem)] if isinstance(item, str) and item else None
        if entries is None:
            playlist = item if isinstance(item, PlayList) else PlayList(PLAYLIST_VIDEO)
            entries = [(url, li or listitem) for url, li in playlist._items]
            entries = entries[max(0, startpos):]
        if entries:
            url, li = entries[0]
            vela.send("play", url=url, item=li._dump() if li is not None else None)

    def playnext(self):
        pass

    playprevious = playselected = playnext

    def stop(self):
        vela.send("player", command="stop")

    def pause(self):
        vela.send("player", command="pause")

    def seekTime(self, seekTime):
        vela.send("player", command="seek", value=float(seekTime))

    def isPlaying(self):
        return PLAYER["active"]

    isPlayingVideo = isPlaying

    def isPlayingAudio(self):
        return False

    isPlayingRDS = isPlayingGame = isExternalPlayer = isPlayingAudio

    def _require(self):
        if not PLAYER["active"]:
            raise RuntimeError("Kodi is not playing any media file")

    def getPlayingFile(self):
        self._require()
        return PLAYER["url"]

    def getTime(self):
        self._require()
        return PLAYER["time"]

    def getTotalTime(self):
        self._require()
        return PLAYER["total"]

    def getVideoInfoTag(self):
        import xbmcgui

        return xbmcgui.ListItem().getVideoInfoTag()

    def getPlayingItem(self):
        import xbmcgui

        return xbmcgui.ListItem(path=PLAYER["url"])

    def setSubtitles(self, subtitleFile):
        vela.send("player", command="subtitles", value=translatePath(subtitleFile))

    def getAvailableAudioStreams(self):
        return []

    getAvailableSubtitleStreams = getAvailableVideoStreams = getAvailableAudioStreams

    def getSubtitles(self):
        return ""

    def showSubtitles(self, bVisible):
        pass

    setAudioStream = setSubtitleStream = setVideoStream = updateInfoTag = showSubtitles

    def onPlayBackStarted(self):
        pass

    onAVStarted = onAVChange = onPlayBackEnded = onPlayBackStopped = onPlayBackError = onPlayBackStarted
    onPlayBackPaused = onPlayBackResumed = onQueueNextItem = onPlayBackStarted

    def onPlayBackSeek(self, time, seekOffset):
        pass

    def onPlayBackSeekChapter(self, chapter):
        pass

    onPlayBackSpeedChanged = onPlayBackSeekChapter


class Keyboard(object):
    def __init__(self, line="", heading="", hidden=False):
        self._text, self._heading, self._hidden, self._done = line, heading, hidden, False

    def doModal(self, autoclose=0):
        answer = vela.ask(
            "input", title=self._heading, value=self._text, mode="password" if self._hidden else "text"
        )
        self._done = answer is not None
        if self._done:
            self._text = answer

    def isConfirmed(self):
        return self._done

    def getText(self):
        return self._text

    def setHeading(self, heading):
        self._heading = heading

    def setDefault(self, line=""):
        self._text = line

    def setHiddenInput(self, hidden=False):
        self._hidden = hidden


class Actor(object):
    def __init__(self, name="", role="", order=-1, thumbnail=""):
        self._name, self._role, self._order, self._thumbnail = name, role, order, thumbnail

    def getName(self):
        return self._name

    def getRole(self):
        return self._role

    def getOrder(self):
        return self._order

    def getThumbnail(self):
        return self._thumbnail

    def setName(self, name):
        self._name = name

    def setRole(self, role):
        self._role = role

    def setOrder(self, order):
        self._order = order

    def setThumbnail(self, thumbnail):
        self._thumbnail = thumbnail


class _StreamDetail(object):
    """VELA lee los datos reales del vídeo, así que lo que anuncie el addon no se usa."""

    def __init__(self, *args, **kwargs):
        pass

    def __getattr__(self, name):
        if name.startswith(("get", "set")):
            return lambda *args: None
        raise AttributeError(name)


class VideoStreamDetail(_StreamDetail):
    pass


class AudioStreamDetail(_StreamDetail):
    pass


class SubtitleStreamDetail(_StreamDetail):
    pass


class RenderCapture(object):
    def capture(self, width, height):
        pass

    def getImage(self, msecs=0):
        return bytearray()

    def getWidth(self):
        return 0

    getHeight = getWidth
