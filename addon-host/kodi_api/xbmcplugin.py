"""Módulo `xbmcplugin` de Kodi: lo que el addon lista o resuelve llega a VELA."""
import tweaks
import vela

_NAMES = (
    "NONE LABEL LABEL_IGNORE_THE DATE SIZE FILE DRIVE_TYPE TRACKNUM DURATION TITLE TITLE_IGNORE_THE "
    "ARTIST ARTIST_IGNORE_THE ALBUM ALBUM_IGNORE_THE GENRE COUNTRY YEAR VIDEO_RATING VIDEO_USER_RATING "
    "DATEADDED PROGRAM_COUNT PLAYLIST_ORDER EPISODE VIDEO_TITLE VIDEO_SORT_TITLE "
    "VIDEO_SORT_TITLE_IGNORE_THE PRODUCTIONCODE SONG_RATING SONG_USER_RATING MPAA_RATING VIDEO_RUNTIME "
    "STUDIO STUDIO_IGNORE_THE FULLPATH LABEL_IGNORE_FOLDERS LASTPLAYED PLAYCOUNT LISTENERS UNSORTED "
    "CHANNEL CHANNEL_NUMBER BITRATE DATE_TAKEN VIDEO_YEAR VIDEO_ORIGINAL_TITLE"
)
for _index, _name in enumerate(_NAMES.split()):
    globals()["SORT_METHOD_" + _name] = _index

_items = []


def addDirectoryItem(handle, url, listitem, isFolder=False, totalItems=0):
    entry = listitem._dump()
    entry["title"] = tweaks.written(entry["label"], entry.get("title", ""))
    entry["file"] = url
    entry["filetype"] = "directory" if isFolder else "file"
    _items.append(entry)
    return True


def addDirectoryItems(handle, items, totalItems=0):
    for item in items:
        addDirectoryItem(handle, *item)
    return True


def endOfDirectory(handle, succeeded=True, updateListing=False, cacheToDisc=True):
    vela.send("items", ok=bool(succeeded), items=list(_items))
    del _items[:]


def setResolvedUrl(handle, succeeded, listitem):
    vela.send("resolved", ok=bool(succeeded), url=listitem.getPath(), item=listitem._dump())


def _ignore(*args, **kwargs):
    # Orden, categoría o fondo: la presentación la decide VELA.
    pass


addSortMethod = setContent = setPluginCategory = setPluginFanart = setProperty = _ignore


def getSetting(handle, id):
    import xbmcaddon

    return xbmcaddon.Addon().getSetting(id)


def setSetting(handle, id, value):
    import xbmcaddon

    xbmcaddon.Addon().setSetting(id, value)
