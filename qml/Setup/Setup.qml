import QtQuick
import QtQuick.Window
import M3
import "../Shell"
// What a person sees the first time: a few steps, each stored as soon as it is chosen.
// Shell.qml loads this while the setting "setupDone" is off, and drops it afterwards.
Rectangle {
    id: root
    property var shell: null
    property string step: "welcome"
    property bool leaving: false
    readonly property bool covering: !leaving
    readonly property var steps: [
        { id: "welcome", page: "Welcome", title: "Welcome", about: "Let's set up your " + ({ phone: "phone", tablet: "tablet", laptop: "laptop" }[Backend.deviceForm] || "computer") + ". It takes about a minute." },
        { id: "wifi", page: "Wifi", icon: "wifi", title: "Connect to Wi-Fi", about: "For apps and updates. You can also do this later." },
        { id: "look", page: "Look", icon: "palette", title: "Make it yours", about: "Apps follow the colours you pick here." },
        { id: "navigation", page: "Navigation", icon: "smartphone", title: "Getting around", about: "How this screen should work." },
        { id: "lock", page: "ScreenLock", icon: "lock", title: "Protect your device", about: "A PIN or password keeps others out when the screen is off." },
        { id: "done", page: "Done", title: "You're all set", about: "A few things worth knowing:" }
    ]
    readonly property var entry: steps.find(s => s.id === step)
    readonly property var head: page.item && page.item.head || entry        // a page may show something else for a moment
    readonly property bool hero: !head.icon
    readonly property var shown: steps.filter(s => has(s.id) || s.id === step)
    function has(id) { return id !== "wifi" || Backend.toggles.wifi.available }
    function move(by) {
        for (let i = steps.indexOf(entry) + by; i >= 0 && i < steps.length; i += by)
            if (has(steps[i].id)) { forward = by > 0; Qt.inputMethod.hide(); step = steps[i].id; return }
    }
    function next() { if (head !== entry) back(); else if (step === "done") leave(); else move(1) }
    function leave() { if (!leaving) { leaving = true; bye.start() } }
    function back() { if (!leaving && !(page.item && page.item.back && page.item.back())) move(-1) }
    property bool forward: true
    onHeadChanged: view.contentY = 0

    // Two columns when the screen is clearly wider than tall; one otherwise.
    readonly property bool split: width >= 720 && width > height * 1.1 && (low || !hero || step !== "welcome")
    readonly property bool low: height < 520
    readonly property real inset: shell ? shell.barHeight : 36
    readonly property real keys: shell ? shell.keyboardHeight : 0
    readonly property real side: width >= 600 ? 40 : 20
    color: Theme.surface
    MouseArea { anchors.fill: parent; hoverEnabled: Backend.hover; onWheel: e => e.accepted = true }

    NumberAnimation { id: bye; target: root; property: "opacity"; to: 0; duration: Theme.medium; onFinished: Backend.set("setupDone", true) }

    component Head: Column {
        id: head
        readonly property bool middle: root.hero && !root.split
        spacing: root.low ? 8 : 14
        Item {
            readonly property real size: !root.hero ? 64 : root.low ? 96 : root.split ? 260 : Math.min(220, root.height * 0.24)
            width: root.hero && !root.split ? parent.width : size; height: size
            visible: !root.low || root.keys === 0
            Cookie { visible: root.hero; width: parent.size * 0.5; height: width; x: (parent.width - parent.size) / 2 + parent.size * 0.62; y: -parent.size * 0.02; lobes: 6; depth: 0.1; color: Theme.tertiaryContainer }
            Cookie { id: badge; anchors.centerIn: parent; width: parent.size * (root.hero ? 0.9 : 1); height: width; lobes: root.hero ? 12 : 9; depth: 0.05; color: Theme.primaryContainer }
            Image { visible: root.hero && root.step === "welcome"; anchors.centerIn: parent; width: badge.width * 0.66; height: width; source: "../logos/" + Backend.deviceForm + ".svg"; sourceSize: Qt.size(400, 400) }
            MIcon { visible: !root.hero || root.step !== "welcome"; anchors.centerIn: parent; name: root.head.icon || "check"; size: root.hero ? badge.width * 0.5 : 32; color: Theme.primaryContainerInk }
        }
        Label { width: parent.width; horizontalAlignment: head.middle ? Text.AlignHCenter : Text.AlignLeft; text: root.head.title; size: root.hero && !root.low ? 40 : 32; wrapMode: Text.Wrap; elide: Text.ElideNone }
        Label { width: parent.width; horizontalAlignment: head.middle ? Text.AlignHCenter : Text.AlignLeft; text: root.head.about; size: 16; color: Theme.textDim; wrapMode: Text.Wrap; elide: Text.ElideNone }
    }

    Loader {
        active: root.split
        x: root.side; width: root.width * 0.38 - root.side
        y: Math.max(root.inset + 8, (view.y + view.height - height) / 2)
        sourceComponent: Head {}
    }
    Flickable {
        id: view
        x: root.split ? root.width * 0.42 : (root.width - width) / 2
        y: root.inset
        width: root.split ? Math.min(640, root.width * 0.58 - root.side) : Math.min(600, root.width - 2 * root.side)
        height: root.height - y - (root.keys > 0 ? root.keys : foot.height)
        contentHeight: list.y + list.height + 24
        clip: true
        Column {
            id: list
            width: parent.width
            y: root.split || root.hero ? Math.max(root.low ? 8 : 24, (view.height - height) / 2) : root.low ? 8 : 24
            spacing: root.hero ? 36 : 24
            Loader { width: parent.width; active: !root.split; visible: active; sourceComponent: Head {} }
            Loader {
                id: page
                width: parent.width
                source: root.entry.page + ".qml"
                onLoaded: { if ("shell" in item) item.shell = Qt.binding(() => root.shell); view.contentY = 0; enter.restart() }
            }
        }
        // Keep the field being typed in, and the buttons below it, above the keyboard.
        function reveal() {
            const f = root.Window.activeFocusItem
            if (root.keys <= 0 || !f || !("cursorPosition" in f)) return
            const y = f.mapToItem(list, 0, 0).y + list.y
            contentY = Math.max(0, Math.min(contentHeight - height, y + f.height + 76 > contentY + height ? y + f.height + 76 - height : Math.min(contentY, y - 48)))
        }
        onHeightChanged: Qt.callLater(reveal)
        onContentHeightChanged: Qt.callLater(reveal)
        Connections { target: root.Window.window; function onActiveFocusItemChanged() { Qt.callLater(view.reveal) } }
    }
    ParallelAnimation {
        id: enter
        NumberAnimation { target: list; property: "opacity"; from: 0; to: 1; duration: Theme.medium }
        NumberAnimation { target: list; property: "x"; from: root.forward ? 48 : -48; to: 0; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized }
    }

    Item {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: root.side; rightMargin: root.side }
        height: root.low ? 64 : 92
        visible: root.keys <= 0
        MButton { visible: root.step !== "welcome" || !root.hero; anchors.verticalCenter: parent.verticalCenter; x: -12; height: 52; filled: false; text: "Back"; onClicked: root.back() }
        Row {
            anchors.centerIn: parent; spacing: 6
            Repeater {
                model: root.shown
                Rectangle {
                    required property var modelData
                    readonly property bool on: modelData.id === root.step
                    width: on ? 24 : 8; height: 8; radius: 4
                    color: on ? Theme.primary : Theme.outlineVariant
                    Behavior on width { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springyFast } }
                }
            }
        }
        MButton {
            // "Skip" until the step has what it asks for; nothing here is ever required.
            readonly property bool skip: !!page.item && page.item.ready === false
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            height: 52; width: Math.max(120, implicitWidth)
            tonal: skip
            text: root.head !== root.entry ? "Done" : root.step === "welcome" ? "Start" : root.step === "done" ? "Finish" : skip ? "Skip" : "Next"
            onClicked: root.next()
        }
    }
}
