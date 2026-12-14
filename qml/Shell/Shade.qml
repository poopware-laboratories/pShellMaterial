import QtQuick
import M3
import "Tiles.js" as Tiles
Item {
    id: root
    required property var shell
    property real progress: 0
    visible: progress > 0
    onVisibleChanged: if (visible) shell.hideHeadsUp()
    Rectangle { anchors.fill: parent; visible: !Theme.lite; color: "black"; opacity: (Theme.fx ? 0.15 : 0.45) * root.progress }
    MouseArea { anchors.fill: parent; onClicked: root.shell.settleShade(false) }

    Rectangle {
        id: panel
        // On wide screens a card in the corner, else a sheet from the top.
        readonly property bool card: root.shell.wide
        readonly property real inset: card ? 4 : root.shell.barHeight + 12
        width: card ? 400 : parent.width
        x: card ? parent.width - width - 10 : 0
        height: Math.min(parent.height - (card ? root.shell.barHeight + root.shell.navHeight + 20 : 60), content.height + inset + 28)
        y: card ? root.shell.barHeight + 6 - (1 - root.progress) * (height + root.shell.barHeight + 6) : (root.progress - 1) * height
        radius: card ? 32 : 0
        bottomLeftRadius: 32; bottomRightRadius: 32
        color: Theme.glass(Theme.containerLow, Theme.dark ? 0.55 : 0.6)
        clip: true
        MouseArea { anchors.fill: parent }
        component CloseDrag: DragHandler {
            target: null
            xAxis.enabled: false
            grabPermissions: PointerHandler.CanTakeOverFromAnything
            onActiveTranslationChanged: if (active) root.shell.dragShade(1 + Math.min(0, activeTranslation.y) / panel.height)
            onActiveChanged: if (!active) root.shell.settleShade(root.progress > 0.8)
        }
        CloseDrag { enabled: !list.interactive }
        Flickable {
            id: list
            anchors { fill: parent; topMargin: panel.inset; bottomMargin: 28 }
            contentHeight: content.height
            interactive: contentHeight > height + 1
            clip: true
            onDraggingChanged: if (!dragging && contentY > contentHeight - height + 50) root.shell.settleShade(false)
            Column {
                id: content
                x: 16; width: parent.width - 32
                spacing: 12
                Item {
                    width: parent.width; height: 60
                    Label { x: 8; text: Theme.time(root.shell.now); size: 40 }
                    Column {
                        anchors { right: parent.right; rightMargin: 56; verticalCenter: parent.verticalCenter }
                        Label { anchors.right: parent.right; text: root.shell.now.toLocaleDateString(Qt.locale(), "ddd, d MMM"); color: Theme.textDim }
                        Label { anchors.right: parent.right; visible: Backend.mobile.present; text: Backend.mobile.note || [Backend.mobile.operator, Backend.mobile.tech].filter(x => x).join(" · "); size: 12; color: Theme.textDim }
                    }
                    IconButton { anchors { right: parent.right; verticalCenter: parent.verticalCenter } icon: "settings"; onClicked: root.shell.openById("settings") }
                }
                Grid {
                    columns: 2; spacing: 8
                    width: parent.width
                    Repeater {
                        model: Tiles.all.filter(t => Theme.cfg.tiles.includes(t.key) && (!t.needs || Backend[t.needs]))
                        Pressable {
                            id: tile
                            required property var modelData
                            readonly property var st: modelData.setting ? { available: true, on: Theme.cfg[modelData.setting] } : Backend.toggles[modelData.key]
                            readonly property string detail: modelData.key === "wifi" ? Backend.wifi.ssid : modelData.key === "mobile" ? Backend.mobile.note || Backend.mobile.tech : ""
                            width: (content.width - 8) / 2; height: 68
                            corner: st.on ? 22 : 34
                            pressedCorner: 14
                            available: st.available
                            color: st.on ? Theme.primary : Theme.glass(Theme.dark ? Theme.containerHighest : Theme.surfaceBright, Theme.dark ? 0.65 : 0.6)
                            ink: st.on ? Theme.primaryInk : Theme.text
                            Behavior on color { ColorAnimation { duration: Theme.fast } }
                            Accessible.name: modelData.name
                            onClicked: modelData.setting ? Backend.set(modelData.setting, !st.on) : Backend.setToggle(modelData.key, !st.on)
                            MIcon { x: 18; anchors.verticalCenter: parent.verticalCenter; name: tile.modelData.icon; color: tile.ink }
                            Column {
                                anchors { left: parent.left; leftMargin: 54; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                                Label { width: parent.width; text: tile.modelData.name; strong: true; color: tile.ink }
                                Label { width: parent.width; text: !tile.st.available ? "Unavailable" : !tile.st.on ? "Off" : tile.detail || "On"; size: 12; color: tile.ink; opacity: 0.8 }
                            }
                        }
                    }
                }
                MSlider { width: parent.width; height: 52; icon: "light_mode"; available: Backend.brightness >= 0; value: Math.max(0, Backend.brightness); onMoved: v => Backend.setBrightness(v) }
                Item {
                    width: parent.width; height: 32
                    Label { x: 8; anchors.verticalCenter: parent.verticalCenter; text: root.shell.notifications.count ? "Notifications" : "No notifications"; strong: true; color: Theme.textDim }
                    MButton { anchors.right: parent.right; visible: root.shell.notifications.count > 0; height: 32; filled: false; text: "Clear all"; onClicked: root.shell.clearNotes() }
                }
                Column {
                    width: parent.width; spacing: 2
                    // The others close the gap when one is swiped away or a new one comes in.
                    move: Transition { NumberAnimation { property: "y"; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized } }
                    Repeater {
                        model: root.shell.notifications
                        NoteCard {
                            id: card
                            required property int index
                            required property var model
                            readonly property bool last: index === root.shell.notifications.count - 1
                            note: model
                            width: parent.width
                            topLeftRadius: index === 0 ? 24 : 6; topRightRadius: topLeftRadius
                            bottomLeftRadius: last ? 24 : 6; bottomRightRadius: bottomLeftRadius
                            opacity: 1 - Math.min(1, Math.abs(x) / width)
                            onOpened: root.shell.openNote({ nid: model.nid, appId: model.appId, openable: model.openable })
                            onActionTaken: key => root.shell.noteAction({ nid: model.nid }, key)
                            DragHandler {
                                yAxis.enabled: false
                                onActiveChanged: if (!active) { if (Math.abs(card.x) > card.width / 3) root.shell.dismissNote(card.model.nid); else back.start() }
                                readonly property NumberAnimation settle: NumberAnimation { id: back; target: card; property: "x"; to: 0; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy }
                            }
                        }
                    }
                }
            }
        }
        Item {
            anchors { bottom: parent.bottom; left: parent.left; right: parent.right }
            height: 28
            CloseDrag { enabled: list.interactive }
            Rectangle { anchors.centerIn: parent; width: 36; height: 4; radius: 2; color: Theme.outline }
        }
    }
}
