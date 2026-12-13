"""A dark Wayland app for tests/session.py: full screen on F11, quits on close."""
import sys

from PySide6.QtCore import Qt
from PySide6.QtWidgets import QApplication, QLabel

app = QApplication(sys.argv)
app.setDesktopFileName("testclient")


class Window(QLabel):
    def mousePressEvent(self, e):
        self.setWindowState(self.windowState() ^ Qt.WindowState.WindowFullScreen)


w = Window("Dark app")
w.setStyleSheet("background:#3b0a0a;color:white;font-size:30px")
w.setAlignment(Qt.AlignmentFlag.AlignCenter)
w.showMaximized()
sys.exit(app.exec())
