"""Arreglos para addons concretos. No cambian sus archivos ni lo que hacen."""
import importlib
import unicodedata

#: Título sin tildes ni signos → título bien escrito.
NAMES = {}

#: Valores por defecto distintos de los que trae el addon.
DEFAULTS = {
    # Se ocupa de instalar `inputstream.adaptive` y Widevine. Aquí no hacen
    # falta: mpv lee HLS y DASH, y del vídeo protegido ya avisa VELA.
    "script.module.inputstreamhelper": {"disabled": "true"},
}


def _folded(text):
    letters = unicodedata.normalize("NFD", str(text)).lower()
    return "".join(letter for letter in letters if letter.isalnum())


def written(label, title):
    """El título bien escrito de un elemento, si se sabe."""
    return NAMES.get(_folded(label)) or title


def _alfa():
    _alfa_titles()
    _alfa_torrent_client()


def _alfa_torrent_client():
    # «Abrir torrent con...» sobra cuando solo hay un addon con el que abrirlo.
    config = importlib.import_module("platformcode.config")
    platformtools = importlib.import_module("platformcode.platformtools")
    original = platformtools.dialog_select

    def dialog_select(heading, _list, *args, **kwargs):
        if len(_list) == 1 and heading == config.get_localized_string(70193):
            return 0
        return original(heading, _list, *args, **kwargs)

    platformtools.dialog_select = dialog_select


def _alfa_titles():
    # Sus listas de películas quitan tildes y mayúsculas a los títulos: les
    # sirven así para buscar en los canales. Aquí se apunta el original.
    tmdb = importlib.import_module("core.tmdb")
    original = tmdb.Tmdb.get_infoLabels

    def get_infoLabels(self, *args, **kwargs):
        labels = original(self, *args, **kwargs)
        name = labels.get("title") or labels.get("name")
        if name:
            NAMES[_folded(name)] = name
        return labels

    tmdb.Tmdb.get_infoLabels = get_infoLabels


_ADDONS = {"plugin.video.alfa": _alfa}


def apply(addon):
    try:
        _ADDONS.get(addon, lambda: None)()
    except Exception:
        # Es una mejora: sin ella, el addon funciona igual.
        import vela

        vela.report_exception("tweaks")
