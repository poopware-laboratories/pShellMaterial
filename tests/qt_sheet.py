"""Render Qt Widgets and Qt Quick Controls with the generated theme.  qt_sheet.py CONFIG_DIR OUT_PREFIX

Reads the files the way qt6ct does, since qt6ct itself only exists on Linux."""
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from pshellmaterial import brand

cfg, out = Path(sys.argv[1]), sys.argv[2]
os.environ["QT_QUICK_CONTROLS_CONF"] = str(cfg / brand.ID / "qtquickcontrols2.conf")
from PySide6.QtCore import Qt, QUrl
from PySide6.QtGui import QColor, QPalette
from PySide6.QtQuick import QQuickView
from PySide6.QtTest import QTest
from PySide6.QtWidgets import *

app = QApplication([])
app.setStyle("Fusion")
lines = dict(x.split("=", 1) for x in (cfg / f"qt6ct/colors/{brand.ID}.conf").read_text().splitlines() if "=" in x)
pal = QPalette()
for group, key in ((QPalette.Active, "active_colors"), (QPalette.Inactive, "inactive_colors"), (QPalette.Disabled, "disabled_colors")):
    cols = [c.strip() for c in lines[key].split(",")]
    assert len(cols) == 22, len(cols)
    for i, c in enumerate(cols):
        pal.setColor(group, QPalette.ColorRole(i), QColor(c))
app.setPalette(pal)
app.setStyleSheet((cfg / f"qt6ct/qss/{brand.ID}.qss").read_text())

w = QWidget(); w.setFixedWidth(412); v = QVBoxLayout(w); v.setContentsMargins(18, 18, 18, 18); v.setSpacing(14)
row = QHBoxLayout()
for t, d, e in (("Default", True, True), ("Normal", False, True), ("Disabled", False, False)):
    b = QPushButton(t); b.setDefault(d); b.setEnabled(e); row.addWidget(b)
v.addLayout(row)
v.addWidget(QLineEdit("Line edit")); c = QComboBox(); c.addItems(["Combo box"]); v.addWidget(c)
row = QHBoxLayout(); k = QCheckBox("Check"); k.setChecked(True); row.addWidget(k); r = QRadioButton("Radio"); r.setChecked(True); row.addWidget(r); row.addWidget(QCheckBox("Off")); v.addLayout(row)
s = QSlider(Qt.Horizontal); s.setValue(60); s.setMinimumHeight(36); v.addWidget(s)
p = QProgressBar(); p.setValue(40); v.addWidget(p)
l = QListWidget(); l.addItems(["First row", "Selected row", "Third row"]); l.setCurrentRow(1); l.setFixedHeight(120); v.addWidget(l)
t = QTabWidget(); t.addTab(QLabel("Page content"), "First"); t.addTab(QLabel(""), "Second"); v.addWidget(t)
w.show(); QTest.qWait(300); w.grab().save(out + "-widgets.png")

qml = Path(out + ".qml")
qml.write_text('''import QtQuick; import QtQuick.Controls; import QtQuick.Layouts
Page { width: 412; height: 420
 header: ToolBar { Label { text: "Qt Quick app"; font.pixelSize: 20; anchors.centerIn: parent } }
 ColumnLayout { anchors { fill: parent; margins: 18 }
  RowLayout { Button { text: "Normal" } Button { text: "Highlighted"; highlighted: true } }
  TextField { text: "Text field"; Layout.fillWidth: true }
  RowLayout { Switch { checked: true } CheckBox { checked: true; text: "Check" } RadioButton { checked: true; text: "Radio" } }
  Slider { value: 0.6; Layout.fillWidth: true } ProgressBar { value: 0.4; Layout.fillWidth: true } } }''')
q = QQuickView(QUrl.fromLocalFile(str(qml))); q.show(); QTest.qWait(700); q.grabWindow().save(out + "-quick.png")
