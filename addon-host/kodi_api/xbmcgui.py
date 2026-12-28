"""Módulo `xbmcgui` de Kodi: los diálogos se dibujan en VELA."""
import re
import threading
import zlib

import vela

__version__ = "3.0.1"

NOTIFICATION_INFO, NOTIFICATION_WARNING, NOTIFICATION_ERROR = "info", "warning", "error"
INPUT_ALPHANUM, INPUT_NUMERIC, INPUT_DATE, INPUT_TIME, INPUT_IPADDRESS, INPUT_PASSWORD = range(6)
INPUT_TYPE_TEXT, INPUT_TYPE_NUMBER, INPUT_TYPE_DATE, INPUT_TYPE_TIME = 0, 1, 2, 3
INPUT_TYPE_IPADDRESS, INPUT_TYPE_PASSWORD = 4, 5
PASSWORD_VERIFY, ALPHANUM_HIDE_INPUT = 1, 2
DLG_YESNO_NO_BTN, DLG_YESNO_YES_BTN, DLG_YESNO_CUSTOM_BTN = 10, 11, 12
ICON_OVERLAY_NONE, ICON_OVERLAY_RAR, ICON_OVERLAY_ZIP, ICON_OVERLAY_LOCKED = 0, 1, 2, 3
ICON_OVERLAY_UNWATCHED, ICON_OVERLAY_WATCHED, ICON_OVERLAY_HD = 6, 7, 8
ICON_TYPE_NONE, ICON_TYPE_VIDEOS = 101, 103
HORIZONTAL, VERTICAL = 0, 1
CONTROL_TEXT_OFFSET_X, CONTROL_TEXT_OFFSET_Y = 10, 2

ACTION_NONE, ACTION_MOVE_LEFT, ACTION_MOVE_RIGHT, ACTION_MOVE_UP, ACTION_MOVE_DOWN = range(5)
ACTION_PAGE_UP, ACTION_PAGE_DOWN, ACTION_SELECT_ITEM, ACTION_HIGHLIGHT_ITEM = 5, 6, 7, 8
ACTION_PARENT_DIR, ACTION_PREVIOUS_MENU, ACTION_SHOW_INFO, ACTION_PAUSE, ACTION_STOP = 9, 10, 11, 12, 13
ACTION_NEXT_ITEM, ACTION_PREV_ITEM = 14, 15
ACTION_PLAYER_PLAY, ACTION_MOUSE_LEFT_CLICK, ACTION_MOUSE_RIGHT_CLICK = 79, 100, 101
ACTION_MOUSE_MOVE, ACTION_BACKSPACE, ACTION_NAV_BACK, ACTION_CONTEXT_MENU = 107, 110, 92, 117


def __getattr__(name):
    if name.startswith(("ACTION_", "REMOTE_", "KEY_")):
        return 100000 + zlib.crc32(name.encode("ascii")) % 100000
    raise AttributeError(name)


def _texts(value):
    if value is None:
        return []
    # Hay addons que envían la lista entera como un solo texto.
    parts = [value] if isinstance(value, str) else [str(item) for item in value if item]
    return [name for part in parts for name in re.split(r"\s*[/,|]\s*", part) if name]


def _number(value, kind=int):
    try:
        return kind(float(value))
    except (TypeError, ValueError):
        return None


def _seconds(value):
    if isinstance(value, str) and ":" in value:
        total = 0
        for part in value.split(":"):
            total = total * 60 + (_number(part) or 0)
        return total
    return _number(value) or 0


def _cast(people):
    result = []
    for person in people or []:
        if isinstance(person, dict):
            name, role, thumbnail = person.get("name"), person.get("role"), person.get("thumbnail")
        elif hasattr(person, "getName"):
            name, role, thumbnail = person.getName(), person.getRole(), person.getThumbnail()
        elif isinstance(person, (tuple, list)):
            name, role, thumbnail = (list(person) + ["", ""])[:2] + [""]
        else:
            name, role, thumbnail = person, "", ""
        if name:
            result.append({"name": str(name), "role": str(role or ""), "thumbnail": str(thumbnail or "")})
    return result


# Nombre del dato para el addon -> (nombre para VELA, conversión).
_INFO = {
    "title": ("title", str),
    "plot": ("plot", str),
    "plotoutline": ("outline", str),
    "originaltitle": ("originaltitle", str),
    "tvshowtitle": ("showtitle", str),
    "trailer": ("trailer", str),
    "premiered": ("premiered", str),
    "aired": ("premiered", str),
    "firstaired": ("premiered", str),
    "date": ("date", str),
    "mediatype": ("type", str),
    "year": ("year", _number),
    "season": ("season", _number),
    "episode": ("episode", _number),
    "playcount": ("playcount", _number),
    "rating": ("rating", lambda value: _number(value, float)),
    "duration": ("runtime", _seconds),
    "genre": ("genre", _texts),
    "genres": ("genre", _texts),
    "director": ("director", _texts),
    "directors": ("director", _texts),
    "cast": ("cast", _cast),
    "castandrole": ("cast", _cast),
}


class InfoTagVideo(object):
    def __init__(self, offscreen=False, info=None):
        self._info = info if info is not None else {}

    def _set(self, name, value):
        known = _INFO.get(name.lower())
        if known and value not in (None, ""):
            converted = known[1](value)
            if converted is not None:
                self._info[known[0]] = converted

    def setRating(self, rating, votes=0, type="", isdefault=False):
        self._set("rating", rating)

    def setRatings(self, ratings, defaultrating=""):
        if ratings:
            value = ratings.get(defaultrating) or next(iter(ratings.values()))
            self._set("rating", value[0] if isinstance(value, (tuple, list)) else value)

    def setResumePoint(self, time, totaltime=0):
        self._info["resume"] = {"position": float(time), "total": float(totaltime)}

    def getResumeTime(self):
        return self._info.get("resume", {}).get("position", 0.0)

    def getResumeTimeTotal(self):
        return self._info.get("resume", {}).get("total", 0.0)

    def getDuration(self):
        return self._info.get("runtime", 0)

    def __getattr__(self, name):
        # El resto de `setX`/`getX` siguen todos el mismo patrón.
        if name.startswith("set"):
            return lambda *args, **kwargs: self._set(name[3:], args[0]) if args else None
        if name.startswith("get"):
            known = _INFO.get(name[3:].lower())
            numeric = known and known[1] in (_number, _seconds)
            value = self._info.get(known[0], 0 if numeric else "") if known else ""
            return lambda *args: ", ".join(value) if known and known[1] is _texts and value else value
        if name.startswith("add"):
            return lambda *args, **kwargs: None
        raise AttributeError(name)


class ListItem(object):
    _KEPT = ("isplayable", "startoffset", "startpercent", "resumetime", "totaltime")

    def __init__(self, label="", label2="", iconImage="", thumbnailImage="", path="", offscreen=False):
        self._label, self._label2, self._path = label or "", label2 or "", path or ""
        self._art, self._info, self._properties = {}, {}, {}
        self._subtitles, self._mime, self._selected, self._folder = [], "", False, False
        if iconImage:
            self._art["icon"] = iconImage
        if thumbnailImage:
            self._art["thumb"] = thumbnailImage

    def getLabel(self):
        return self._label

    def setLabel(self, label):
        self._label = label or ""

    def getLabel2(self):
        return self._label2

    def setLabel2(self, label):
        self._label2 = label or ""

    def getPath(self):
        return self._path

    def setPath(self, path):
        self._path = path or ""

    def setArt(self, dictionary):
        self._art.update({key: value for key, value in dictionary.items() if value})

    def getArt(self, key):
        return self._art.get(key, "")

    def setIconImage(self, icon):
        self.setArt({"icon": icon})

    def setThumbnailImage(self, thumb):
        self.setArt({"thumb": thumb})

    def setInfo(self, type="video", infoLabels=None):
        tag = self.getVideoInfoTag()
        for key, value in (infoLabels or {}).items():
            tag._set(key, value)

    def getVideoInfoTag(self):
        return InfoTagVideo(info=self._info)

    getMusicInfoTag = getPictureInfoTag = getGameInfoTag = getVideoInfoTag

    def setProperty(self, key, value):
        self._properties[key.lower()] = str(value)

    def setProperties(self, dictionary):
        for key, value in dictionary.items():
            self.setProperty(key, value)

    def getProperty(self, key):
        return self._properties.get(key.lower(), "")

    def select(self, selected):
        self._selected = selected

    def isSelected(self):
        return self._selected

    def setIsFolder(self, isFolder):
        self._folder = isFolder

    def isFolder(self):
        return self._folder

    def setMimeType(self, mimetype):
        self._mime = mimetype or ""

    def setSubtitles(self, subtitleFiles):
        self._subtitles = [vela.translate(path) for path in subtitleFiles or [] if path]

    def setRating(self, type, rating, votes=0, defaultt=False):
        self.getVideoInfoTag()._set("rating", rating)

    def setCast(self, actors):
        self._info["cast"] = _cast(actors)

    def getUniqueID(self, key):
        return ""

    def getRating(self, key):
        return self._info.get("rating", 0.0)

    def getVotes(self, key):
        return 0

    def _ignore(self, *args, **kwargs):
        pass

    addContextMenuItems = setContentLookup = setUniqueIDs = addStreamInfo = _ignore
    addAvailableArtwork = setAvailableFanart = setDateTime = _ignore

    def _dump(self):
        properties = {
            key: value
            for key, value in self._properties.items()
            if key in self._KEPT or key.startswith("inputstream")
        }
        return dict(
            self._info,
            label=self._label,
            label2=self._label2,
            art={key: vela.translate(str(value)) for key, value in self._art.items()},
            customproperties=properties,
            subtitles=self._subtitles,
            mimetype=self._mime,
        )


def _option(option):
    if isinstance(option, ListItem):
        image = option.getArt("thumb") or option.getArt("icon") or option.getArt("poster")
        return {"label": option.getLabel(), "detail": option.getLabel2(), "image": vela.translate(image)}
    return {"label": str(option), "detail": "", "image": ""}


def _join(*lines):
    return "\n".join(str(line) for line in lines if isinstance(line, str) and line.strip())


class Dialog(object):
    def ok(self, heading, message, line2="", line3=""):
        vela.ask("ok", title=str(heading), text=_join(message, line2, line3))
        return True

    def textviewer(self, heading, text, usemono=False):
        vela.ask("text", title=str(heading), text=str(text))

    def yesno(self, heading, message, line2="", line3="", nolabel="", yeslabel="", autoclose=0, defaultbutton=0):
        answer = vela.ask(
            "confirm", title=str(heading), text=_join(message, line2, line3), no=nolabel or "",
            yes=yeslabel or "", custom="", autoclose=autoclose or 0,
        )
        return answer == 1

    def yesnocustom(self, heading, message, customlabel, nolabel="", yeslabel="", autoclose=0, defaultbutton=0):
        answer = vela.ask(
            "confirm", title=str(heading), text=str(message), no=nolabel or "", yes=yeslabel or "",
            custom=customlabel, autoclose=autoclose or 0,
        )
        return -1 if answer is None else answer

    def select(self, heading, list, autoclose=0, preselect=-1, useDetails=False):
        answer = vela.ask(
            "select", title=str(heading), options=[_option(option) for option in list],
            selected=[preselect] if preselect is not None and preselect >= 0 else [],
            autoclose=autoclose or 0,
        )
        return -1 if answer is None else int(answer)

    def contextmenu(self, list):
        return self.select("", list)

    def multiselect(self, heading, options, autoclose=0, preselect=None, useDetails=False):
        return vela.ask(
            "multiselect", title=str(heading), options=[_option(option) for option in options],
            selected=preselect or [], autoclose=autoclose or 0,
        )

    def input(self, heading, defaultt="", type=INPUT_ALPHANUM, option=0, autoclose=0):
        modes = {INPUT_NUMERIC: "number", INPUT_PASSWORD: "password"}
        mode = "password" if option == ALPHANUM_HIDE_INPUT else modes.get(type, "text")
        answer = vela.ask("input", title=str(heading), value=str(defaultt), mode=mode)
        return "" if answer is None else answer

    def numeric(self, type, heading, defaultt="", bHiddenInput=False):
        answer = vela.ask(
            "input", title=str(heading), value=str(defaultt), mode="password" if bHiddenInput else "number"
        )
        return defaultt if answer is None else answer

    def browse(self, type, heading, shares="", mask="", useThumbs=False, treatAsFolder=False,
               defaultt="", enableMultiple=False):
        answer = vela.ask(
            "browse", title=str(heading), value=vela.translate(defaultt or ""),
            mode="folder" if type in (0, 3) else "file",
        )
        result = defaultt if answer is None else answer
        return [result] if enableMultiple else result

    browseSingle = browse

    def browseMultiple(self, type, heading, shares="", mask="", useThumbs=False, treatAsFolder=False, defaultt=""):
        return self.browse(type, heading, defaultt=defaultt, enableMultiple=True)

    def notification(self, heading, message, icon="", time=5000, sound=True):
        tone = "error" if icon == NOTIFICATION_ERROR else "info"
        vela.send("toast", title=str(heading), text=str(message), tone=tone)

    def info(self, listitem):
        return False

    def colorpicker(self, heading, selectedcolor="", colorfile="", colorlist=None):
        return selectedcolor


class DialogProgress(object):
    _background = False

    def __init__(self):
        self._id, self._title = None, ""

    def create(self, heading, message="", line2="", line3=""):
        self._id, self._title = vela.next_id(), str(heading)
        self._percent, self._text = 0, _join(message, line2, line3)
        self._send()

    def _send(self):
        vela.send("progress", id=self._id, title=self._title, text=self._text,
                  percent=self._percent, background=self._background)

    def update(self, percent, message="", line2="", line3=""):
        if self._id is None:
            return
        text = _join(message, line2, line3) or self._text
        percent = max(0, min(100, int(percent or 0)))
        # Hay addons que lo llaman decenas de veces por segundo sin cambios.
        if (percent, text) != (self._percent, self._text):
            self._percent, self._text = percent, text
            self._send()

    def iscanceled(self):
        return self._id is not None and vela.is_cancelled(self._id)

    def close(self):
        if self._id is not None:
            vela.send("progressClose", id=self._id)
            self._id = None


class DialogProgressBG(DialogProgress):
    _background = True

    def update(self, percent=0, heading="", message=""):
        if heading:
            self._title = str(heading)
        DialogProgress.update(self, percent, message)

    def isFinished(self):
        return self._id is None


class DialogBusy(object):
    def create(self):
        pass

    update = close = create

    def iscanceled(self):
        return False


class Action(object):
    def __init__(self, id=0):
        self._id = id

    def getId(self):
        return self._id

    def getButtonCode(self):
        return 0

    def getAmount1(self):
        return 0.0

    getAmount2 = getAmount1

    def __eq__(self, other):
        return self._id == (other._id if isinstance(other, Action) else other)

    def __hash__(self):
        return hash(self._id)


class Control(object):
    """Control de una ventana propia: recuerda lo que le ponen, no se dibuja."""

    def __init__(self, *args, **kwargs):
        self._state, self._items = {}, []

    def getId(self):
        return self._state.get("Id", 0)

    def getPosition(self):
        return self._state.get("Position", (0, 0))

    def setPosition(self, x, y):
        self._state["Position"] = (x, y)

    def getX(self):
        return self.getPosition()[0]

    def getY(self):
        return self.getPosition()[1]

    def getWidth(self):
        return self._state.get("Width", 400)

    def getHeight(self):
        return self._state.get("Height", 400)

    def isVisible(self):
        return self._state.get("Visible", True)

    def getSelected(self):
        return bool(self._state.get("Selected", False))

    isSelected = getSelected

    def setText(self, text):
        self._state["Text"] = self._state["Label"] = text

    def getText(self):
        return self._state.get("Text", "")

    def getLabel(self):
        return self._state.get("Label", "")

    def setLabel(self, label="", *args, **kwargs):
        self._state["Label"] = label

    def addItem(self, item):
        self._items.append(item if isinstance(item, ListItem) else ListItem(str(item)))

    def addItems(self, items):
        for item in items:
            self.addItem(item)

    def reset(self):
        self._items, self._state = [], {}

    def size(self):
        return len(self._items)

    def getListItem(self, index):
        return self._items[index]

    def getSelectedPosition(self):
        return int(self._state.get("Position_", 0)) if self._items else -1

    def getSelectedItem(self):
        return self._items[self.getSelectedPosition()] if self._items else None

    def selectItem(self, index):
        self._state["Position_"] = index

    def __getattr__(self, name):
        if name.startswith("set"):
            return lambda *args, **kwargs: self._state.__setitem__(name[3:], args[0] if args else None)
        if name.startswith("get"):
            return lambda *args: self._state.get(name[3:], 0)
        if name.startswith(("control", "scroll", "remove")):
            return lambda *args, **kwargs: None
        raise AttributeError(name)


for _name in ("Button CheckMark Edit FadeLabel Group Image Label List Progress RadioButton Slider Spin "
              "TextBox").split():
    globals()["Control" + _name] = type("Control" + _name, (Control,), {})


class Window(object):
    def __new__(cls, *args, **kwargs):
        self = object.__new__(cls)
        existing = args[0] if args and isinstance(args[0], int) else -1
        self._window, self._arguments = existing, (args, kwargs)
        self._own, self._controls, self._closed = {}, {}, threading.Event()
        return self

    def __init__(self, *args, **kwargs):
        pass

    def _properties(self):
        return vela.PROPERTIES.setdefault(self._window, {}) if self._window >= 0 else self._own

    def getProperty(self, key):
        return self._properties().get(key.lower(), "")

    def setProperty(self, key, value):
        key = key.lower()
        if self._window >= 0:
            vela.set_property(self._window, key, str(value))
        else:
            self._own[key] = str(value)

    def clearProperty(self, key):
        self.setProperty(key, "")

    def clearProperties(self):
        for key in list(self._properties()):
            self.clearProperty(key)

    def getWidth(self):
        return 1920

    def getHeight(self):
        return 1080

    def getResolution(self):
        return 0

    def getControl(self, controlId):
        if controlId not in self._controls:
            control = Control()
            control._state["Id"] = controlId
            self._controls[controlId] = control
        return self._controls[controlId]

    def getFocus(self):
        return Control()

    def getFocusId(self):
        return 0

    def show(self):
        pass

    def doModal(self):
        import windows

        windows.show(self)

    def close(self):
        self._closed.set()

    def isActive(self):
        return False

    def _ignore(self, *args, **kwargs):
        pass

    addControl = addControls = removeControl = removeControls = setFocus = setFocusId = _ignore
    setCoordinateResolution = onInit = onAction = onClick = onDoubleClick = onFocus = onControl = _ignore


class WindowDialog(Window):
    pass


class WindowXML(Window):
    _items = None

    def _list(self):
        if self._items is None:
            self._items = Control()
        return self._items

    def addItem(self, item, position=-1):
        self._list().addItem(item)

    def addItems(self, items):
        self._list().addItems(items)

    def clearList(self):
        self._list().reset()

    def getListSize(self):
        return self._list().size()

    def getListItem(self, position):
        return self._list().getListItem(position)

    def getCurrentListPosition(self):
        return self._list().getSelectedPosition()

    def setCurrentListPosition(self, position):
        self._list().selectItem(position)

    def getCurrentContainerId(self):
        return 0

    def setContainerProperty(self, key, value):
        pass

    setContent = setContainerProperty


class WindowXMLDialog(WindowXML):
    pass


def getCurrentWindowId():
    return 12005 if vela.PLAYER["active"] else 10025


def getCurrentWindowDialogId():
    return 9999


def getScreenWidth():
    return 1920


def getScreenHeight():
    return 1080
