"""Qt outputs: qt5ct/qt6ct palette and QSS, KDE colours, Qt Quick Controls config."""
from . import hct

# QPalette role order used by qt5ct / qt6ct (Qt 6.6+ adds Accent at the end).
_ROLES = ["onSurface", "secondaryContainer", "surfaceContainerHighest", "surfaceContainerHigh",
          "outlineVariant", "outline", "onSurface", "onPrimary", "onSecondaryContainer", "surface", "surface",
          "shadow", "primary", "onPrimary", "primary", "tertiary", "surfaceContainerLow", "shadow",
          "inverseSurface", "inverseOnSurface", "outline", "primary"]


def ct_colors(s, qt6=True):
    s = dict(s, shadow="#000000")
    roles = _ROLES if qt6 else _ROLES[:-1]
    active = [s[r] for r in roles]
    disabled = list(active)
    for i in (0, 6, 8, 13):      # WindowText, Text, ButtonText, HighlightedText
        disabled[i] = s["outline"]
    disabled[12] = s["surfaceContainerHighest"]

    def line(cols):
        return ", ".join("#ff" + c[1:] for c in cols)
    return (f"[ColorScheme]\nactive_colors={line(active)}\n"
            f"disabled_colors={line(disabled)}\ninactive_colors={line(active)}\n")


def check_svg(s):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="{s["onPrimary"]}" '
            'd="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/></svg>')


def qss(s, check):
    """`check` is the path of the check_svg() file."""
    css = """
QPushButton { background: {secondaryContainer}; color: {onSecondaryContainer}; border: none;
  border-radius: 18px; min-height: 36px; padding: 0 20px; }
QPushButton:pressed { border-radius: 10px; background: {surfaceContainerHighest}; }
QPushButton:default, QPushButton:checked { background: {primary}; color: {onPrimary}; }
QPushButton:disabled { background: {surfaceContainerHigh}; color: {outline}; }
QPushButton:flat { background: transparent; color: {primary}; }
QToolButton { background: transparent; color: {onSurfaceVariant}; border: none; border-radius: 12px; padding: 6px; }
QToolButton:hover, QToolButton:checked { background: {secondaryContainer}; color: {onSecondaryContainer}; }
QLineEdit, QSpinBox, QDoubleSpinBox, QComboBox { background: {surfaceContainerHighest}; color: {onSurface};
  border: 2px solid {surfaceContainerHighest}; border-radius: 12px; min-height: 34px; padding: 0 10px;
  selection-background-color: {primary}; selection-color: {onPrimary}; }
QLineEdit:focus, QSpinBox:focus, QDoubleSpinBox:focus, QComboBox:focus { border-color: {primary}; }
QPlainTextEdit, QTextEdit { background: {surfaceContainerLow}; color: {onSurface}; border: none; border-radius: 12px; padding: 6px; }
QComboBox::drop-down { border: none; width: 28px; }
QComboBox QAbstractItemView { background: {surfaceContainer}; color: {onSurface}; border: none;
  selection-background-color: {secondaryContainer}; selection-color: {onSecondaryContainer}; }
QSlider::groove:horizontal { background: {secondaryContainer}; height: 12px; border-radius: 6px; }
QSlider::sub-page:horizontal { background: {primary}; border-radius: 6px; }
QSlider::handle:horizontal { background: {primary}; width: 4px; margin: -10px 0; border-radius: 2px; }
QProgressBar { background: {secondaryContainer}; color: transparent; border: none; border-radius: 3px; max-height: 6px; min-height: 6px; }
QProgressBar::chunk { background: {primary}; border-radius: 3px; }
QCheckBox::indicator, QRadioButton::indicator { width: 16px; height: 16px; border: 2px solid {onSurfaceVariant}; background: transparent; }
QCheckBox::indicator { border-radius: 4px; }
QRadioButton::indicator { border-radius: 10px; }
QCheckBox::indicator:checked { background: {primary}; border-color: {primary}; image: url("{check}"); }
QRadioButton::indicator:checked { border-color: {primary}; background: qradialgradient(cx:0.5, cy:0.5, radius:0.5,
  fx:0.5, fy:0.5, stop:0 {primary}, stop:0.55 {primary}, stop:0.65 transparent); }
QTabWidget::pane { border: none; border-top: 1px solid {outlineVariant}; }
QTabBar::tab { background: transparent; color: {onSurfaceVariant}; padding: 10px 16px; border: none; border-bottom: 3px solid transparent; }
QTabBar::tab:selected { color: {primary}; border-bottom-color: {primary}; }
QListView, QTreeView, QTableView { background: {surface}; border: none; }
QListView::item, QTreeView::item { min-height: 36px; border-radius: 10px; padding: 0 6px; }
QListView::item:selected, QTreeView::item:selected { background: {secondaryContainer}; color: {onSecondaryContainer}; }
QHeaderView::section { background: {surface}; color: {onSurfaceVariant}; border: none; padding: 8px; }
QGroupBox { background: {surfaceContainerLow}; border: none; border-radius: 16px; margin-top: 22px; padding: 12px; }
QGroupBox::title { subcontrol-origin: margin; left: 12px; color: {primary}; }
QMenuBar, QToolBar, QStatusBar { background: {surface}; border: none; }
QMenu { background: {surfaceContainer}; color: {onSurface}; border: none; padding: 6px; }
QMenu::item { padding: 8px 16px; border-radius: 10px; }
QMenu::item:selected { background: {secondaryContainer}; color: {onSecondaryContainer}; }
QToolTip { background: {inverseSurface}; color: {inverseOnSurface}; border: none; padding: 6px; }
QScrollBar:vertical { background: transparent; width: 8px; }
QScrollBar:horizontal { background: transparent; height: 8px; }
QScrollBar::handle { background: {outline}; border-radius: 4px; min-height: 32px; min-width: 32px; }
QScrollBar::add-line, QScrollBar::sub-line { width: 0; height: 0; }
QScrollBar::add-page, QScrollBar::sub-page { background: transparent; }
"""
    for role, value in s.items():
        css = css.replace("{%s}" % role, value)
    return css.replace("{check}", str(check))


def kdeglobals(s, name):
    """Sections to merge into kdeglobals."""
    def rgb(role):
        h = s[role]
        return ",".join(str(int(h[i:i + 2], 16)) for i in (1, 3, 5))

    def group(bg, alt, fg):
        return {"BackgroundNormal": rgb(bg), "BackgroundAlternate": rgb(alt), "ForegroundNormal": rgb(fg),
                "ForegroundInactive": rgb("onSurfaceVariant"), "ForegroundActive": rgb("primary"),
                "ForegroundLink": rgb("primary"), "ForegroundVisited": rgb("tertiary"),
                "ForegroundNegative": rgb("error"), "ForegroundNeutral": rgb("tertiary"),
                "ForegroundPositive": rgb("primary"), "DecorationFocus": rgb("primary"),
                "DecorationHover": rgb("primary")}
    sel = group("primary", "primaryContainer", "onPrimary")
    sel.update(ForegroundInactive=rgb("onPrimary"), ForegroundActive=rgb("onPrimary"), ForegroundLink=rgb("onPrimary"))
    return {
        "Colors:Window": group("surface", "surfaceContainer", "onSurface"),
        "Colors:View": group("surface", "surfaceContainerLow", "onSurface"),
        "Colors:Button": group("secondaryContainer", "surfaceContainerHigh", "onSecondaryContainer"),
        "Colors:Header": group("surface", "surfaceContainer", "onSurface"),
        "Colors:Tooltip": group("inverseSurface", "inverseSurface", "inverseOnSurface"),
        "Colors:Complementary": group("surfaceContainer", "surfaceContainerHigh", "onSurface"),
        "Colors:Selection": sel,
        "General": {"ColorScheme": name, "AccentColor": rgb("primary")},
    }


def quickcontrols_conf(s, dark):
    accent = s["primary"]
    if dark:      # this style always puts white text on the accent, so keep it mid-tone
        hue, chroma, _ = hct.from_hex(accent)
        accent = hct.to_hex(hue, max(chroma, 36), 50)
    return ("[Controls]\nStyle=Material\n\n[Material]\n"
            f"Theme={'Dark' if dark else 'Light'}\nVariant=Normal\nAccent={accent}\n"
            f"Primary={s['surfaceContainer']}\nForeground={s['onSurface']}\nBackground={s['surface']}\n")
