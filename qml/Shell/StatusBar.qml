import QtQuick
import M3
import "Cutouts.js" as Cutouts
Item {
    id: root
    property date now
    property var notes: []           // glyph names of waiting notifications
    property color ink: Theme.text
    Behavior on ink { ColorAnimation { duration: Theme.fast } }
    readonly property var cfg: Theme.cfg
    property var cut: cfg            // wider than the camera while the island is out
    readonly property var zone: Cutouts.layout(width, cut, cfg.statusPad)
    readonly property bool airplane: Backend.toggles.airplane.on
    readonly property bool centred: cfg.clockPos === "center" && !zone.below && cut.cutout === "none" || cfg.clockPos === "center" && zone.below
    height: Cutouts.layout(width, cfg, cfg.statusPad).height
    readonly property bool fits: right.width <= zone.right.w + 0.5 && leftClock.width <= zone.left.w + 0.5

    component Clock: Label { text: Theme.time(root.now, root.cfg.clockSeconds && !root.zone.compact); strong: true; color: root.ink; anchors.verticalCenter: parent ? parent.verticalCenter : undefined }
    component Glyph: MIcon { size: 15; color: root.ink; anchors.verticalCenter: parent ? parent.verticalCenter : undefined }
    component Bars: Row {
        property int level
        spacing: 1.5
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        Repeater {
            model: 4
            Rectangle {
                required property int index
                width: 3; height: 4 + index * 2.7; radius: 1; y: 12.1 - height
                color: root.ink; opacity: index < parent.level ? 1 : 0.3
            }
        }
    }

    Row {
        id: left
        x: root.zone.left.x; y: root.zone.y - height / 2
        width: root.zone.left.w; height: 20; spacing: 7; clip: true
        Clock { id: leftClock; visible: root.cfg.clockPos === "left" || root.cfg.clockPos === "center" && !root.centred }
        Repeater {
            model: !root.cfg.showNotifIcons ? [] : root.notes.slice(0, Math.max(0, Math.min(4, Math.floor((left.width - leftClock.width - 8) / 22))))
            Glyph { required property string modelData; name: modelData }
        }
    }
    Clock { visible: root.centred; anchors.verticalCenter: undefined; x: (root.width - width) / 2; y: root.zone.y - height / 2 }
    Row {
        id: right
        x: root.zone.right.x + root.zone.right.w - width; y: root.zone.y - height / 2
        height: 20; spacing: room < 80 ? 4 : 6
        // Least important first out when the cutout leaves little room.
        readonly property real room: root.zone.right.w
        Label { visible: root.cfg.showSpeed && right.room > 150; text: Backend.speed; size: 11; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
        Glyph { visible: root.cfg.dnd && right.room > 90; name: "do_not_disturb_on" }
        Glyph { visible: Backend.toggles.bluetooth.on && right.room > 120; name: "bluetooth" }
        Glyph { visible: root.airplane && right.room > 60; name: "flight" }
        Row {
            visible: root.cfg.showMobile && Backend.mobile.present && !root.airplane
            height: parent.height; spacing: 3
            Label { visible: text !== "" && right.room > 110 && !(Backend.toggles.wifi.on && Backend.wifi.ssid !== "" && right.room < 140); text: Backend.mobile.tech; size: 11; strong: true; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
            Bars { level: Backend.mobile.bars; visible: Backend.mobile.note === "" }
            Glyph { visible: Backend.mobile.note !== ""; name: "signal_off" }
        }
        Glyph { visible: Backend.toggles.wifi.on && (right.room >= 67 || !Backend.mobile.present); name: "wifi"; size: 16; opacity: Backend.wifi.ssid === "" ? 0.4 : 1 }
        Battery { anchors.verticalCenter: parent.verticalCenter; visible: Backend.battery >= 0 && root.cfg.batteryStyle !== "percent"; level: Math.max(0, Backend.battery); charging: Backend.charging; number: root.cfg.batteryStyle === "pill"; ink: root.ink; small: right.room < 80 }
        Glyph { visible: Backend.charging && root.cfg.batteryStyle === "percent" && right.room > 80; name: "bolt"; size: 13 }
        Label { visible: Backend.battery >= 0 && root.cfg.batteryStyle === "percent"; text: Backend.battery + "%"; size: 12; strong: true; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
        Clock { visible: root.cfg.clockPos === "right" }
    }
}
