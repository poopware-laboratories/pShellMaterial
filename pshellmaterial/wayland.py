"""Two gaps in Qt's Wayland compositor that keep apps from being typed in.

`Keyboards` is for apps that open more than one wl_keyboard. Qt's compositor sends key
events to one wl_keyboard per app. Firefox has two, its own and GTK's, and Qt picks the one
Firefox does not type with. While keys or focus change, this listens to what Qt sends and
passes it on to the app's other keyboards.

`prime_text_input` is for the first app that wants the on-screen keyboard. Qt makes its
text input object when an app first asks for one, but only windows made after that use it,
so the first app would never get the keyboard. This asks first.
"""
import ctypes as C
import os
import socket
import struct
import sys
import threading

from PySide6.QtCore import QEvent, QObject, QTimer

EVENT, CONTINUE = 1, 1                      # WL_PROTOCOL_LOGGER_EVENT, WL_ITERATOR_CONTINUE
FORWARD = (1, 2, 3, 4)                      # wl_keyboard: enter, leave, key, modifiers


class _Message(C.Structure):                # struct wl_protocol_logger_message
    _fields_ = [("resource", C.c_void_p), ("opcode", C.c_int), ("message", C.c_void_p),
                ("count", C.c_int), ("arguments", C.c_void_p)]


_Logger = C.CFUNCTYPE(None, C.c_void_p, C.c_int, C.POINTER(_Message))
_Iterator = C.CFUNCTYPE(C.c_int, C.c_void_p, C.c_void_p)


class Keyboards(QObject):
    def __init__(self, compositor, window, parent):
        super().__init__(parent)
        import shiboken6
        self.wl = wl = C.CDLL("libwayland-server.so.0")
        wl.wl_resource_get_class.restype = C.c_char_p
        wl.wl_resource_get_client.restype = wl.wl_display_add_protocol_logger.restype = C.c_void_p
        for name, args in (("wl_resource_get_class", [C.c_void_p]), ("wl_resource_get_client", [C.c_void_p]),
                           ("wl_protocol_logger_destroy", [C.c_void_p]),
                           ("wl_client_for_each_resource", [C.c_void_p, _Iterator, C.c_void_p]),
                           ("wl_resource_post_event_array", [C.c_void_p, C.c_uint32, C.c_void_p]),
                           ("wl_display_add_protocol_logger", [C.c_void_p, _Logger, C.c_void_p])):
            getattr(wl, name).argtypes = args
        display = C.CDLL("libQt6WaylandCompositor.so.6")["_ZNK18QWaylandCompositor7displayEv"]
        display.argtypes, display.restype = [C.c_void_p], C.c_void_p
        self.display = display(shiboken6.getCppPointer(compositor)[0])
        self.logger, self.busy, self.callback = None, False, _Logger(self._sent)
        self.off = QTimer(self, singleShot=True, interval=0)
        self.off.timeout.connect(self._stop)
        # The render thread sends messages too while a frame is handed over, and this thread waits for it
        # meanwhile. Python in the middle of that can deadlock, so never listen then.
        window.afterAnimating.connect(self._stop)
        window.installEventFilter(self)

    def listen(self):
        """Until control is back in the event loop, or a frame is drawn. Listening all the time would cost Python time on every frame."""
        if self.display and not self.logger:
            self.logger = self.wl.wl_display_add_protocol_logger(self.display, self.callback, None)
        self.off.start()

    def _stop(self):
        if self.logger:
            self.wl.wl_protocol_logger_destroy(self.logger)
            self.logger = None

    def eventFilter(self, _obj, e):
        # A press can move the focus to another window.
        if e.type() in (QEvent.Type.KeyPress, QEvent.Type.KeyRelease, QEvent.Type.MouseButtonPress, QEvent.Type.TouchBegin):
            self.listen()
        return False

    def _sent(self, _data, kind, message):
        m, wl = message.contents, self.wl
        if self.busy or kind != EVENT or m.opcode not in FORWARD or wl.wl_resource_get_class(m.resource) != b"wl_keyboard":
            return
        others = []

        def each(resource, _):
            if resource != m.resource and wl.wl_resource_get_class(resource) == b"wl_keyboard":
                others.append(resource)
            return CONTINUE
        wl.wl_client_for_each_resource(wl.wl_resource_get_client(m.resource), _Iterator(each), None)
        self.busy = True
        for resource in others:
            wl.wl_resource_post_event_array(resource, m.opcode, m.arguments)
        self.busy = False


def prime_text_input(name):
    """Be the first client to ask for text input, then leave."""
    def words(*values):
        return struct.pack(f"={len(values)}I", *values)

    def request(target, opcode, body=b""):
        return words(target, (8 + len(body)) << 16 | opcode) + body

    def run():
        display, registry, seat = 1, 2, 4
        managers = ("zwp_text_input_manager_v3", "zwp_text_input_manager_v2")
        try:
            with socket.socket(socket.AF_UNIX) as s:
                s.settimeout(10)
                s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], name))
                files = s.makefile("rb")

                def events_until_done(callback):
                    while True:
                        target, size = struct.unpack("=2I", files.read(8))
                        body = files.read((size >> 16) - 8)
                        if target == callback:
                            return
                        if target == registry and size & 0xffff == 0:          # global: name, interface, version
                            number, length = struct.unpack_from("=2I", body)
                            found[body[8:8 + length - 1].decode()] = number

                def bind(interface, new):
                    text = interface.encode() + b"\0"
                    return request(registry, 0, words(found[interface], len(text)) + text.ljust((len(text) + 3) // 4 * 4, b"\0") + words(1, new))
                found = {}
                s.sendall(request(display, 1, words(registry)) + request(display, 0, words(3)))
                events_until_done(3)
                out, new = bind("wl_seat", seat), seat + 1
                for manager in managers:
                    if manager in found:
                        out += bind(manager, new) + request(new, 1, words(new + 1, seat))          # get_text_input
                        new += 2
                s.sendall(out + request(display, 0, words(new)))
                events_until_done(new)
        except (OSError, KeyError, struct.error) as e:
            print(f"Warning: the first app may not get the on-screen keyboard: {e!r}", file=sys.stderr)
    threading.Thread(target=run, daemon=True).start()
