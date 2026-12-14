import QtQuick
// A number setting. Shows the value live and saves when released.
Rectangle {
    id: root
    property string key
    property string title
    property real from: 0
    property real to: 1
    property real step: 0.01
    property var format: v => String(Math.round(v))
    property bool live: false
    property real draft: NaN
    readonly property real value: isNaN(draft) ? Theme.cfg[key] : draft
    function commit(v) { Backend.set(key, v) }
    width: parent ? parent.width : 0
    height: 96
    radius: 4
    color: Theme.containerLow
    Label { x: 18; y: 12; text: root.title; size: 16 }
    Label { anchors { right: parent.right; rightMargin: 18 } y: 12; text: root.format(root.value); size: 14; color: Theme.textDim }
    MSlider {
        x: 18; y: 40; width: parent.width - 36; height: 44
        value: (root.value - root.from) / (root.to - root.from)
        onMoved: v => {
            root.draft = Math.max(root.from, Math.min(root.to, Math.round((root.from + v * (root.to - root.from)) / root.step) * root.step))
            if (root.live && !Theme.lite) root.commit(root.draft)
        }
        onReleased: { if (!isNaN(root.draft)) root.commit(root.draft); root.draft = NaN }
    }
}
