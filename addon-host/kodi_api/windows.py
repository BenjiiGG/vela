"""Ventanas propias de los addons.

En Kodi un addon puede dibujar cualquier ventana con su propio XML. VELA no
interpreta esos diseños: traduce a sus propios diálogos las que se usan para
algo y avisa de las demás.
"""
import vela

#: Decorativas o de bienvenida: no aportan nada en VELA y se cierran sin más.
IGNORED = {"notify.xml", "side_menu.xml", "configurator.xml", "NextDialog.xml", "NextDialogCompact.xml"}


def show(window):
    adapter = ADAPTERS.get(type(window).__name__)
    if adapter is not None:
        adapter(window)
        return
    args = window._arguments[0]
    design = args[0] if args and isinstance(args[0], str) else type(window).__name__
    if design not in IGNORED:
        vela.send("unsupported", window=design)


def _text(window):
    options = window._arguments[1]
    title = options.get("title") or options.get("heading") or ""
    text = options.get("text") or options.get("message") or ""
    vela.ask("text", title=str(title), text=str(text))


def _localize(text):
    from platformcode import config

    if isinstance(text, str) and text.startswith("@") and text[1:].isdigit():
        return config.get_localized_string(int(text[1:]))
    return text


def _alfa_settings(window):
    """Ajustes de los canales de Alfa (`xbmc_config_menu.SettingsWindow`)."""
    import xbmcgui
    from platformcode import config

    defaults = {"bool": False, "list": 0, "text": "", "label": ""}
    controls = []
    for control in window.list_controls:
        kind = control.get("type")
        if kind not in defaults or "label" not in control or (kind != "label" and "id" not in control):
            continue
        if kind == "list":
            if not isinstance(control.get("lvalues"), list) or not control["lvalues"]:
                continue
            control["lvalues"] = [_localize(value) for value in control["lvalues"]]
        control["default"] = control.get("default", defaults[kind])
        key = control.get("id")
        if kind != "label" and key not in window.values:
            stored = None if window.callback else config.get_setting(key, **window.kwargs)
            window.values[key] = control["default"] if stored is None else stored
        control["control"] = xbmcgui.Control()
        control["text"] = str(_localize(control["label"]))
        controls.append(control)
    window.list_controls = controls
    window.evaluate_conditions = lambda *args: None
    window.dispose_controls = lambda *args, **kwargs: None
    button = window.custom_button if window.custom_button and window.custom_button["visible"] else None

    while True:
        fields = []
        for control in controls:
            value = window.values.get(control.get("id"))
            if control["type"] == "list":
                try:
                    value = max(0, min(int(value), len(control["lvalues"]) - 1))
                except (TypeError, ValueError):
                    value = 0
            fields.append({
                "id": control.get("id"),
                "type": "password" if control.get("hidden") is True else control["type"],
                "label": control["text"],
                "section": "",
                "value": value,
                "options": control.get("lvalues"),
                "visible": control.get("visible", True),
                "enabled": control.get("enabled", True),
            })
        extra = button["label"] if button else "Valores por defecto"
        answer = vela.ask("form", title=str(window.caption), fields=fields, extra=str(_localize(extra)))
        action = answer.get("action") if isinstance(answer, dict) else "cancel"
        if action == "cancel":
            window.onClick(10003)
            return
        window.values.update(answer.get("values") or {})
        if action != "extra":
            window.onClick(10004)
            return
        if button is None:
            for control in controls:
                if control["type"] != "label":
                    window.values[control["id"]] = control["default"]
            continue
        # La función del canal espera encontrar un control en `label`.
        for control in controls:
            if control["type"] == "list":
                control["label"] = xbmcgui.Control()
        window.onClick(10006)
        if button["close"]:
            return


def _torrest_insert(window):
    import xbmcgui

    choice = xbmcgui.Dialog().select("Añadir torrent", ["Enlace o magnet", "Archivo .torrent"])
    if choice < 0:
        window._cancelled()
        return
    window._type = window.TYPE_URL if choice == 0 else window.TYPE_PATH
    window._set_url() if choice == 0 else window._set_path()
    if not window.ret_val:
        window._cancelled()


ADAPTERS = {
    "HelpWindow": _text,
    "TextBox": _text,
    "QRDialog": _text,
    "SettingsWindow": _alfa_settings,
    "DialogInsert": _torrest_insert,
}
