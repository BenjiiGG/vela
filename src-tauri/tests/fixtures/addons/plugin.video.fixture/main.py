"""Addon de mentira que hace, una a una, las cosas que hacen los de verdad."""
import os
import sys
import threading
import time

import xbmc
import xbmcaddon
import xbmcgui
import xbmcplugin
import xbmcvfs

BASE, HANDLE, ACTION = sys.argv[0], int(sys.argv[1]), sys.argv[2][1:]
FOLDER = xbmcvfs.translatePath(xbmcaddon.Addon().getAddonInfo("profile"))
os.makedirs(FOLDER, exist_ok=True)


def note(name, text=""):
    with open(os.path.join(FOLDER, name + ".txt"), "a", encoding="utf-8") as file:
        file.write(text + "\n")


def add(label, action, folder=True, playable=False, **info):
    item = xbmcgui.ListItem(label)
    if info:
        item.setInfo("video", info)
    if playable:
        item.setProperty("IsPlayable", "true")
    xbmcplugin.addDirectoryItem(HANDLE, BASE + "?" + action, item, folder)


def resolve(url):
    xbmcplugin.setResolvedUrl(HANDLE, True, xbmcgui.ListItem(path=url))


note("runs", ACTION)
if ACTION == "":
    add("[COLOR red]Lenta[/COLOR]", "slow")
    add("Sintel", "play", folder=False, playable=True, title="Sintel", year=2010, mediatype="movie")
    xbmcplugin.endOfDirectory(HANDLE)
elif ACTION == "slow":
    if xbmc.Monitor().waitForAbort(1.5):
        note("aborted")
        sys.exit()
    add("Fin", "")
    xbmcplugin.endOfDirectory(HANDLE)
elif ACTION == "forever":
    xbmc.Monitor().waitForAbort()
    note("aborted")
elif ACTION == "ask":
    text = xbmcgui.Dialog().input("[B]Buscar[/B]")
    if text:
        add("Resultado de " + text, "")
    xbmcplugin.endOfDirectory(HANDLE, bool(text))
elif ACTION == "crash":
    raise ValueError("https://secreto.example/?token=1")
elif ACTION == "play":
    resolve("https://video.example/sintel.mp4|User-Agent=Prueba")
elif ACTION == "chain":
    xbmcplugin.setResolvedUrl(HANDLE, False, xbmcgui.ListItem())
    xbmc.executebuiltin("PlayMedia(%s?play)" % BASE)
elif ACTION == "late":
    def order():
        xbmc.sleep(400)
        xbmc.executebuiltin("PlayMedia(%s?play)" % BASE)

    threading.Thread(target=order).start()
elif ACTION == "nothing":
    xbmcplugin.setResolvedUrl(HANDLE, False, xbmcgui.ListItem())
elif ACTION == "done":
    xbmcgui.Dialog().notification("Hecho", "Añadido")
elif ACTION == "watch":
    url = "https://video.example/torrent.mkv"
    resolve(url)
    player, end = xbmc.Player(), time.time() + 20
    while not (player.isPlaying() and player.getPlayingFile() == url) and time.time() < end:
        xbmc.sleep(20)
    note("watch", "playing")
    while player.isPlaying() and time.time() < end:
        xbmc.sleep(20)
    note("watch", "delete" if xbmcgui.Dialog().yesno("Fin", "¿Borrar?") else "keep")
elif ACTION == "progress":
    dialog = xbmcgui.DialogProgress()
    dialog.create("Buscando", "Uno")
    while not dialog.iscanceled():
        xbmc.sleep(20)
    dialog.close()
    add("Cancelado", "")
    xbmcplugin.endOfDirectory(HANDLE)
