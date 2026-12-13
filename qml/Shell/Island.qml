import QtQuick
import M3
// Grows out of the camera cutout to show a call, a timer, music or charging.
Item {
    id: root
    required property var shell
    readonly property var cfg: Theme.cfg
    property bool open: false
    property bool flash: false             // a short look at something new
    property bool plugged: Backend.charging
    readonly property var timer: Backend.activities.timer || null
    readonly property int secondsLeft: timer ? Math.max(0, Math.ceil((timer.end - shell.now.getTime()) / 1000)) : 0
    readonly property string kind: !cfg.island || shell.barHidden ? "" : Tel.call.state && Tel.call.state !== "ended" && shell.callMinimised ? "call"
                                 : charge.running ? "charge" : timer && secondsLeft > 0 ? "timer" : Media.now.title ? "media" : ""
    onKindChanged: if (!kind) open = false
    onPluggedChanged: if (plugged) charge.restart()
    Timer { id: charge; interval: 3500 }
    Timer { running: root.open; interval: 6000; onTriggered: root.open = false }

    // A wide notch has no room beside it, so there it only comes out when opened.
    readonly property bool wide: cfg.cutout !== "none" && cfg.cutW > 140
    readonly property real camX: cfg.cutout === "none" ? width / 2 : width * cfg.cutX
    readonly property real camW: cfg.cutout === "none" ? 0 : cfg.cutW
    readonly property real camY: cfg.cutout === "none" || cfg.cutout !== "hole" ? 0 : Math.max(2, cfg.cutY - 3)
    readonly property real camH: cfg.cutout === "none" ? 30 : cfg.cutout === "hole" ? cfg.cutH + 6 : cfg.cutY + cfg.cutH
    readonly property real sideL: kind === "call" ? 36 : 34
    readonly property real sideR: kind === "timer" || kind === "call" ? 50 : kind === "charge" ? 46 : cornerL || cornerR ? 28 : 34
    readonly property bool compact: kind !== "" && !open && !wide
    // Beside a camera in the corner the pill can only grow inwards.
    readonly property bool cornerR: camX + camW / 2 + 60 > width
    readonly property bool cornerL: camX - camW / 2 - 60 < 0
    // Opened, everything sits beside the camera. Only cutouts that leave no room push it below.
    readonly property bool beside: cornerL || cornerR || (width - 24 - camW) / 2 >= 160
    readonly property real camFrom: camX - camW / 2 - 12       // the camera's edges inside the opened pill
    readonly property real camTo: camX + camW / 2 - 12
    readonly property real textFrom: !beside ? 18 : cornerL ? camTo + 10 : 12
    readonly property real textTo: beside && !cornerL ? camFrom - 8 : 9999
    readonly property real endAt: beside && cornerR ? camFrom - 4 : width - 24 - 10
    readonly property real restW: camW + sideL + sideR
    readonly property real restX: cornerR ? Math.min(width - 6, camX + camW / 2 + 4) - restW - 4 : cornerL ? Math.max(6, camX - camW / 2 - 4) : camX - camW / 2 - sideL
    // For the status bar: keep icons clear of the whole pill, not only the camera.
    readonly property var cut: compact ? Object.assign({}, cfg, { cutout: cfg.cutout === "none" ? "hole" : cfg.cutout, cutX: (restX + (restW + (cornerR ? 4 : 0)) / 2) / width,
                                                                  cutW: restW, cutY: cfg.cutout === "none" ? 3 : cfg.cutY, cutH: cfg.cutout === "none" ? 27 : cfg.cutH }) : cfg

    component Spring: Behavior {
        enabled: root.kind !== ""
        NumberAnimation { duration: Theme.fx ? Theme.slow : Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy }
    }
    MouseArea { anchors.fill: parent; enabled: root.open; onClicked: root.open = false }
    MouseArea { visible: root.wide && root.kind !== ""; x: root.camX - width / 2; width: root.camW; height: root.camY + root.camH + 8; onClicked: root.kind === "call" ? root.shell.showCall() : root.open = true }
    Rectangle {
        id: pill
        visible: root.kind !== "" && (root.compact || root.open) || width > root.camW + 2 && shrink.running
        color: "black"
        x: root.open ? 12 : root.compact ? root.restX : root.camX - root.camW / 2
        y: root.camY === 0 && root.cfg.cutout === "none" ? 3 : root.camY
        width: root.open ? root.width - 24 : root.compact ? root.restW + (root.cornerR ? 4 : 0) : root.camW
        height: root.open ? root.beside ? Math.max(64, root.camH) : root.camH + body.height + 14 : root.camH
        radius: root.open ? 32 : height / 2
        topLeftRadius: root.cfg.cutout === "notch" || root.cfg.cutout === "drop" ? 0 : radius
        topRightRadius: topLeftRadius
        Spring on x {}
        Spring on width {}
        Spring on height {}
        Behavior on radius { NumberAnimation { duration: Theme.medium } }
        clip: true
        Timer { id: shrink; interval: Theme.slow }
        onVisibleChanged: if (!visible) shrink.stop()
        Connections { target: root; function onKindChanged() { if (!root.kind) shrink.restart() } }
        MouseArea { anchors.fill: parent; onClicked: root.kind === "call" ? root.shell.showCall() : root.kind === "charge" ? 0 : root.open = !root.open }

        // --- compact, one thing each side of the camera
        Item {
            id: small
            width: root.restW; height: root.camH
            opacity: root.compact ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Theme.fast } }
            readonly property real lx: root.cornerR ? 10 : root.cornerL ? root.camX + root.camW / 2 - root.restX + 8 : 9
            readonly property real rx: root.cornerR ? root.sideL + root.sideR - 8 - (root.kind === "media" ? 18 : value.width) : root.cornerL ? lx + 26 : root.sideL + root.camW + 4
            Item {
                x: small.lx; width: 18; height: 18; anchors.verticalCenter: parent.verticalCenter
                MIcon { anchors.centerIn: parent; size: 17; color: root.kind === "call" || root.kind === "charge" ? "#7ddc8a" : "#ffb77c"; visible: !art.visible; name: ({ call: "call", charge: "bolt", timer: "timer", media: "music_note" })[root.kind] || "" }
                Rectangle { id: art; anchors.fill: parent; radius: 5; visible: root.kind === "media" && !!Media.now.art; color: "#333"; clip: true; Image { anchors.fill: parent; source: root.kind === "media" ? Media.now.art || "" : ""; sourceSize: Qt.size(64, 64); fillMode: Image.PreserveAspectCrop } }
            }
            Label { id: value; x: small.rx; anchors.verticalCenter: parent.verticalCenter; visible: root.kind !== "media"; size: 12; strong: true; color: "white"
                    text: root.kind === "timer" ? root.clock(root.secondsLeft) : root.kind === "charge" ? Backend.battery + "%" : root.kind === "call" ? root.shell.callLength : "" }
            Bars { x: small.rx; anchors.verticalCenter: parent.verticalCenter; visible: root.kind === "media" }
        }
        // --- opened
        Item {
            id: body
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: root.beside ? (pill.height - height) / 2 : 12 }
            height: 48
            opacity: root.open ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Theme.medium } }
            Rectangle { id: cover; x: root.textFrom; width: 44; height: 44; radius: 14; anchors.verticalCenter: parent.verticalCenter; color: "#2b2b2b"; clip: true
                MIcon { anchors.centerIn: parent; color: "white"; name: root.kind === "timer" ? "timer" : "music_note" }
                Image { anchors.fill: parent; source: root.kind === "media" ? Media.now.art || "" : ""; sourceSize: Qt.size(160, 160); fillMode: Image.PreserveAspectCrop } }
            Column {
                x: cover.x + cover.width + 10; width: Math.max(0, Math.min(root.textTo, controls.x - 4) - x)
                anchors.verticalCenter: parent.verticalCenter
                Label { width: parent.width; strong: true; color: "white"; size: root.kind === "timer" ? 26 : 15; text: root.kind === "timer" ? root.clock(root.secondsLeft) : Media.now.title || "" }
                Label { width: parent.width; visible: text !== ""; color: "#bdbdbd"; size: 13; text: root.kind === "media" ? Media.now.artist || "" : "" }
            }
            Row {
                id: controls
                x: root.endAt - width; anchors.verticalCenter: parent.verticalCenter
                IconButton { visible: root.kind === "media"; icon: "skip_previous"; ink: "white"; onClicked: Media.act("Previous") }
                IconButton { visible: root.kind === "media"; icon: Media.now.playing ? "pause" : "play_arrow"; iconSize: 30; ink: "white"; onClicked: Media.act("PlayPause") }
                IconButton { visible: root.kind === "media"; icon: "skip_next"; ink: "white"; onClicked: Media.act("Next") }
                MButton { visible: root.kind === "timer"; text: "Open"; onClicked: { root.open = false; root.shell.openById("clock") } }
            }
        }
    }
    function clock(s) { return (s >= 3600 ? Math.floor(s / 3600) + ":" + String(Math.floor(s / 60) % 60).padStart(2, "0") : Math.floor(s / 60)) + ":" + String(s % 60).padStart(2, "0") }
    component Bars: Row {
        spacing: 2; height: 14
        Repeater {
            model: 4
            Rectangle {
                required property int index
                width: 3; radius: 1.5; color: "#ffb77c"
                anchors.verticalCenter: parent.verticalCenter
                height: 5
                SequentialAnimation on height {
                    running: root.compact && root.kind === "media" && !!Media.now.playing && Theme.fx && Power.screenOn
                    loops: Animation.Infinite
                    NumberAnimation { to: 13 - index % 2 * 3; duration: 320 + index * 70; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 4; duration: 300 + index * 60; easing.type: Easing.InOutSine }
                }
            }
        }
    }
}
