import QtQuick
import QtQuick.Effects
import QtQuick.VirtualKeyboard
import QtQuick.VirtualKeyboard.Settings
import M3
import "Shell"
// The on-screen keyboard and what is behind it: plain, frosted glass or a picture.
// It sits above the navigation pill, which stays visible.
Item {
    id: root
    property var shell
    property real navHeight: 24
    readonly property var cfg: Theme.cfg
    readonly property bool up: panel.active && Power.screenOn && !(cfg.kbdAuto && Backend.hardKeyboard)
    readonly property string back: cfg.kbdBack === "picture" && !cfg.kbdPicture ? "glass" : cfg.kbdBack
    visible: height > 0

    // Glass shows the app itself: it keeps its full size behind the keys. When that
    // would hide the text cursor, the app shrinks above the keyboard instead, and the
    // glass keeps the last picture of what was there.
    property bool push: false
    readonly property bool mayCover: back === "glass" && cfg.kbdOver && shell.keyboardMayCover
    function judge() {
        if (!up || push || settle.running) return
        const r = Qt.inputMethod.cursorRectangle
        push = !mayCover || r.height <= 0 || r.y + r.height > shell.height - height - 8
    }
    onUpChanged: { push = false; if (!up) settle.stop(); else if (mayCover) settle.restart(); else push = true }
    Timer { id: settle; interval: 120; onTriggered: root.judge() }       // the app says where its cursor is just after asking for a keyboard
    Connections { target: Qt.inputMethod; function onCursorRectangleChanged() { root.judge() } }
    onMayCoverChanged: judge()
    height: up ? panel.height + navHeight + 4 : 0
    Component.onCompleted: VirtualKeyboardSettings.styleName = "pshellmaterial"

    Rectangle {
        id: base
        anchors { fill: parent; topMargin: 0 }
        color: Theme.dark ? Theme.surfaceDim : Theme.containerHigh
        MouseArea { anchors.fill: parent }          // gaps between keys are still keyboard
    }
    Loader {
        anchors.fill: parent
        active: root.up && root.back !== "solid"
        sourceComponent: Item {
            clip: true
            ShaderEffectSource {
                id: shot
                anchors.fill: parent
                live: root.back === "glass" && (!root.push || !!root.shell.activeFrame && root.shell.activeFrame.openness < 1)
                sourceItem: root.back === "picture" ? picture : root.shell.keyboardGlass || wall
                sourceRect: root.back === "picture" ? Qt.rect(0, 0, 0, 0) : Qt.rect(0, root.shell.height - root.height, root.width, root.height)
                textureSize: root.back === "picture" ? Qt.size(0, 0) : Qt.size(root.width / 3, root.height / 3)
                visible: root.back === "picture"
            }
            Wallpaper { id: wall; width: root.shell.width; height: root.shell.height; visible: false; layer.enabled: false }
            Image { id: picture; width: root.width; height: root.height; visible: false; source: root.back === "picture" ? root.cfg.kbdPicture : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: root.width * Screen.devicePixelRatio; onStatusChanged: shot.scheduleUpdate() }
            MultiEffect { anchors.fill: parent; visible: root.back === "glass"; source: shot; blurEnabled: Theme.fx; blur: 1; blurMax: 48; saturation: 0.35; autoPaddingEnabled: false }
            Rectangle { anchors.fill: parent; color: base.color; opacity: root.back === "glass" && !Theme.fx ? Math.max(0.88, root.cfg.kbdOpacity) : root.cfg.kbdOpacity }      // without blur, text behind would be hard to look past
            Connections { target: Backend; enabled: root.back === "picture"; function onChanged() { Qt.callLater(shot.scheduleUpdate) } }
        }
    }
    Connections {
        target: InputContext.inputEngine
        enabled: root.cfg.kbdHaptics
        function onVirtualKeyClicked(key, text, modifiers, repeat) { if (!repeat) Power.feedback("button-pressed") }
    }
    // Wide screens get wider keys, not taller ones: the keyboard stays within two fifths of the height.
    Binding { target: Theme; property: "keyStretch"; value: root.shell ? Math.max(1, panel.width / 412 * 226 * root.cfg.kbdHeight / (root.shell.height * 0.4)) : 1 }
    InputPanel { id: panel; visible: root.up; y: 4; width: Math.min(parent.width, 960); anchors.horizontalCenter: parent.horizontalCenter }
}
