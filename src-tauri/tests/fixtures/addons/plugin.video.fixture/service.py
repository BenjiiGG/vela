import os

import xbmc
import xbmcaddon
import xbmcvfs

folder = xbmcvfs.translatePath(xbmcaddon.Addon().getAddonInfo("profile"))
os.makedirs(folder, exist_ok=True)
monitor = xbmc.Monitor()
with open(os.path.join(folder, "service.txt"), "a") as file:
    file.write("start\n")
monitor.waitForAbort()
with open(os.path.join(folder, "service.txt"), "a") as file:
    file.write("stop\n")
