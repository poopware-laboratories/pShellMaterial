"""A GTK 4 text field for tests/session.py. Writes what is typed to the file in argv[1]."""
import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk


def start(app):
    entry = Gtk.Entry(hexpand=True)
    entry.connect("changed", lambda e: open(sys.argv[1], "w").write(e.get_text()))
    win = Gtk.ApplicationWindow(application=app, title="GTK 4 entry", child=entry)
    win.present()


app = Gtk.Application(application_id="testgtk4")
app.connect("activate", start)
app.run()
