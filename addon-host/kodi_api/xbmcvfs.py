"""Módulo `xbmcvfs` de Kodi sobre el disco local."""
import os
import shutil

from vela import translate as translatePath

validatePath = translatePath


def makeLegalFilename(filename):
    folder, name = os.path.split(translatePath(filename))
    return os.path.join(folder, "".join(c for c in name if c not in '<>:"|?*').rstrip(". "))


def _try(action, *args):
    try:
        action(*args)
        return True
    except OSError:
        return False


def exists(path):
    return os.path.exists(translatePath(path))


def mkdir(path):
    return exists(path) or _try(os.mkdir, translatePath(path))


def mkdirs(path):
    return exists(path) or _try(os.makedirs, translatePath(path))


def delete(file):
    return _try(os.remove, translatePath(file))


def rmdir(path, force=False):
    return _try(shutil.rmtree if force else os.rmdir, translatePath(path))


def rename(file, newFile):
    return _try(shutil.move, translatePath(file), translatePath(newFile))


def copy(source, destination):
    return _try(shutil.copyfile, translatePath(source), translatePath(destination))


def listdir(path):
    folders, files = [], []
    try:
        with os.scandir(translatePath(path)) as entries:
            for entry in entries:
                (folders if entry.is_dir() else files).append(entry.name)
    except OSError:
        pass
    return folders, files


class File(object):
    def __init__(self, filepath, mode="r"):
        mode = {"r": "rb", "w": "wb", "a": "ab"}.get(mode.replace("b", ""), "rb")
        try:
            self._file = open(translatePath(filepath), mode)
        except OSError:
            # Kodi no lanza una excepción: lee vacío y escribe devolviendo False.
            self._file = None

    def readBytes(self, numBytes=0):
        if self._file is None:
            return bytearray()
        return bytearray(self._file.read(numBytes) if numBytes > 0 else self._file.read())

    def read(self, numBytes=0):
        return self.readBytes(numBytes).decode("utf-8", "surrogateescape")

    def write(self, buffer):
        if self._file is None:
            return False
        if isinstance(buffer, str):
            buffer = buffer.encode("utf-8", "surrogateescape")
        self._file.write(buffer)
        return True

    def size(self):
        return os.fstat(self._file.fileno()).st_size if self._file else 0

    def seek(self, seekBytes, iWhence=0):
        return self._file.seek(seekBytes, iWhence) if self._file else -1

    def tell(self):
        return self._file.tell() if self._file else -1

    def close(self):
        if self._file is not None:
            self._file.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


class Stat(object):
    def __init__(self, path):
        try:
            self._stat = os.stat(translatePath(path))
        except OSError:
            self._stat = None

    def __getattr__(self, name):
        if not name.startswith("st_"):
            raise AttributeError(name)
        return lambda: getattr(self._stat, name, 0) if self._stat else 0
