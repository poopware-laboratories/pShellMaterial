pragma Singleton
import QtQuick

// Text and icon colours end in Ink: QML reserves names like onPrimary for handlers.
QtObject {
    property real keyStretch: 1         // how much wider than on a phone the keyboard's keys are
    readonly property var s: Backend.scheme
    readonly property var cfg: Backend.cfg
    readonly property bool dark: Backend.dark
    readonly property color primary: s.primary
    readonly property color primaryInk: s.onPrimary
    readonly property color primaryContainer: s.primaryContainer
    readonly property color primaryContainerInk: s.onPrimaryContainer
    readonly property color secondaryContainer: s.secondaryContainer
    readonly property color secondaryContainerInk: s.onSecondaryContainer
    readonly property color tertiary: s.tertiary
    readonly property color tertiaryContainer: s.tertiaryContainer
    readonly property color tertiaryContainerInk: s.onTertiaryContainer
    readonly property color error: s.error
    readonly property color errorContainer: s.errorContainer
    readonly property color errorContainerInk: s.onErrorContainer
    readonly property color surface: s.surface
    readonly property color surfaceDim: s.surfaceDim
    readonly property color surfaceBright: s.surfaceBright
    readonly property color containerLow: s.surfaceContainerLow
    readonly property color container: s.surfaceContainer
    readonly property color containerHigh: s.surfaceContainerHigh
    readonly property color containerHighest: s.surfaceContainerHighest
    readonly property color text: s.onSurface
    readonly property color textDim: s.onSurfaceVariant
    // Text straight on the wallpaper. Pictures say which kind reads well on them.
    readonly property bool onPicture: cfg.wallpaperInk !== "" && /^(file|picture):/.test(cfg.wallpaper)
    readonly property color wallInk: !onPicture ? text : cfg.wallpaperInk === "light" ? "#ffffff" : "#1b1b1f"
    readonly property color outline: s.outline
    readonly property color outlineVariant: s.outlineVariant
    readonly property color inverseSurface: s.inverseSurface
    readonly property color inverseOnSurface: s.inverseOnSurface

    readonly property int fast: 150 * cfg.animScale
    readonly property int medium: 300 * cfg.animScale
    readonly property int slow: 450 * cfg.animScale
    readonly property var emphasized: [0.2, 0, 0, 1, 1, 1]
    // Expressive motion overshoots and settles. Plain on weak graphics.
    readonly property bool fx: Backend.fx && cfg.animScale > 0
    // The processor paints every pixel: move as little as possible, and never repaint the whole screen for an animation.
    readonly property bool lite: Backend.software
    readonly property var springy: fx ? [0.38, 1.21, 0.22, 1, 1, 1] : emphasized
    readonly property var springyFast: fx ? [0.42, 1.67, 0.21, 0.9, 1, 1] : emphasized

    readonly property string font: Backend.fontFamily

    function time(d, seconds) { return Qt.formatTime(d, (cfg.clock24 ? "HH:mm" : "h:mm") + (seconds ? ":ss" : "")) }
    // See-through where Shell.qml blurs what is behind; solid on weak graphics.
    function glass(c, a) { return fx ? alpha(c, a) : c }
    function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }
    function mix(a, b, t) {
        return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1)
    }
}
