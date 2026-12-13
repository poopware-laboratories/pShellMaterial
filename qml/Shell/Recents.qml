import QtQuick
import QtQuick.Effects
import M3
// App carousel. Hand-rolled because ListView stops laying out after a card
// takes a drag away from it, leaving a gap where a closed app was.
Item {
    id: root
    required property var shell
    property real progress: 0
    property real startScale: 1
    property real position: 0         // index of the centred card, fractional while dragging
    readonly property int count: shell.windowCount
    readonly property real cardH: height * (shell.wide ? 0.6 : 0.7)
    readonly property real cardW: shell.wide ? cardH * 1.5 : width * 0.7
    readonly property real step: cardW + 14
    visible: progress > 0

    function showWid(wid) { glide.stop(); position = Math.max(0, shell.indexOf(wid)) }
    function settle(to) { glide.stop(); glide.to = Math.max(0, Math.min(count - 1, Math.round(to))); glide.start() }
    onCountChanged: settle(position)
    NumberAnimation { id: glide; target: root; property: "position"; duration: Theme.medium; easing.type: Easing.OutCubic }

    Rectangle { anchors.fill: parent; color: Theme.alpha(Theme.surfaceDim, 0.7); opacity: root.progress }
    TapHandler { onTapped: root.shell.goHome() }
    DragHandler {
        id: pan
        property real from: 0
        target: null
        yAxis.enabled: false
        onActiveChanged: {
            if (active) { glide.stop(); from = root.position }
            else root.settle(root.position - Math.max(-1, Math.min(1, centroid.velocity.x / 1200)))
        }
        onActiveTranslationChanged: if (active) root.position = Math.max(-0.3, Math.min(root.count - 0.7, from - activeTranslation.x / root.step))
    }
    Item {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -24
        width: parent.width; height: root.cardH + 56
        scale: root.startScale + (1 - root.startScale) * root.progress
        Repeater {
            model: root.shell.windows
            Item {
                id: card
                required property int index
                required property int wid
                required property string appId
                required property string title
                readonly property var app: Backend.app(appId)
                property real slot: index
                Behavior on slot { enabled: root.shell.recentsOpen; NumberAnimation { duration: Theme.medium; easing.type: Easing.OutCubic } }
                x: (root.width - width) / 2 + (slot - root.position) * root.step
                width: root.cardW; height: root.cardH + 56
                visible: x < root.width * 1.3 && x > -width - root.width * 0.3
                Item {
                    id: body
                    width: parent.width; height: parent.height
                    opacity: 1 - Math.min(0.8, Math.abs(y) / height)
                    Behavior on y { enabled: !drag.active; NumberAnimation { duration: Theme.medium; easing.type: Easing.OutCubic } }
                    Row {
                        height: 44; spacing: 10; anchors.horizontalCenter: parent.horizontalCenter
                        AppIcon { width: 32; iconSize: 32; showLabel: false; app: card.app || ({ shownGlyph: "apps", name: card.title, shownColor: "#607d8b", image: "", always: false }); enabled: false; anchors.verticalCenter: parent.verticalCenter }
                        Label { text: card.app ? card.app.name : card.title; size: 15; strong: true; anchors.verticalCenter: parent.verticalCenter }
                    }
                    // Keeps the window's own shape.
                    readonly property var frame: { root.count; return root.shell.frame(card.wid) }
                    readonly property real fit: frame && frame.width > 0 ? Math.min(root.cardW / frame.width, root.cardH / frame.height) : 1
                    Item { id: cardMask; y: 56 + (root.cardH - height) / 2; x: (root.cardW - width) / 2; width: body.frame ? body.frame.width * body.fit : root.cardW; height: body.frame ? body.frame.height * body.fit : root.cardH; visible: false; layer.enabled: true; Rectangle { anchors.fill: parent; radius: 28 } }
                    MultiEffect {
                        x: cardMask.x; y: cardMask.y; width: cardMask.width; height: cardMask.height
                        source: body.frame ? body.frame.content : null
                        maskEnabled: true; maskSource: cardMask; maskThresholdMin: 0.5; maskSpreadAtMin: 1
                    }
                    TapHandler { gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: root.shell.leaveRecents(card.wid) }
                    DragHandler {
                        id: drag
                        xAxis.enabled: false
                        yAxis.maximum: 0
                        onActiveChanged: {
                            if (active) return
                            if (body.y < -130) { body.y = -body.height * 1.2; close.start() } else body.y = 0
                        }
                    }
                    // Close once the card has left, then bring it back if the app refused.
                    SequentialAnimation {
                        id: close
                        PauseAnimation { duration: Theme.medium }
                        ScriptAction { script: root.shell.closeWindow(card.wid) }
                        PauseAnimation { duration: 1500 }
                        ScriptAction { script: body.y = 0 }
                    }
                }
            }
        }
    }
    MButton {
        anchors { bottom: parent.bottom; bottomMargin: root.shell.navHeight + 20; horizontalCenter: parent.horizontalCenter }
        opacity: root.progress
        visible: root.count > 0
        tonal: true; text: "Clear all"
        onClicked: root.shell.closeAll()
    }
    Label { anchors.centerIn: parent; visible: root.count === 0; text: "No recent apps"; size: 18; color: Theme.textDim }
}
