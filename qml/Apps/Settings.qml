import QtQuick
import M3
import "../Shell"
Page {
    id: root
    property string page: ""
    readonly property var entry: pages.find(p => p.id === page) || null
    title: entry ? entry.name : "Settings"
    canGoBack: page !== ""
    onBackRequested: page = ""
    readonly property string asked: Theme.cfg.settingsPage
    onAskedChanged: goAsked()
    Component.onCompleted: goAsked()
    function goAsked() {
        if (!asked || (asked !== "Search" && !pages.some(p => p.id === asked))) return
        if (picker.item) picker.item.shown = false
        page = asked === "Search" ? "" : asked
        if (asked === "Search") Qt.callLater(() => { field.forceActiveFocus(); Qt.inputMethod.show() })
        Qt.callLater(() => Backend.set("settingsPage", ""))
    }
    readonly property var pages: [
        { id: "Network", icon: "wifi", name: "Network", about: "Wi-Fi, mobile data, Bluetooth, data usage", words: "cellular sim signal airplane internet lte 5g" },
        { id: "Colour", icon: "palette", name: "Wallpaper and colour", about: "Accent, style, dark theme, other apps", words: "theme gtk qt material accent background picture" },
        { id: "Icons", icon: "star", name: "Icons", about: "Shape, size, packs, custom icons", words: "themed custom pack change glyph image" },
        { id: "Home", icon: "home", name: "Home screen", about: "Grid, dock, labels, search bar", words: "launcher columns rows apps" },
        { id: "StatusBar", icon: "smartphone", name: "Status bar", about: "Camera cutout, clock, battery, signal", words: "notch punch hole s10 iphone island top bar speed cutout" },
        { id: "Notifications", icon: "notifications", name: "Sound and notifications", about: "Volume, pop-ups, do not disturb, muted apps", words: "volume sound dnd alerts heads-up mute" },
        { id: "QuickSettings", icon: "apps", name: "Quick settings", about: "Choose the tiles in the shade", words: "tiles toggles panel" },
        { id: "Display", icon: "light_mode", name: "Display", about: "Brightness, text size, animations", words: "font screen speed motion" },
        { id: "Security", icon: "fingerprint", name: "Lock screen", about: "PIN, password, fingerprint", words: "security unlock swipe cover finger" },
        { id: "Users", icon: "group", name: "Users", about: "People who use this device", words: "accounts add person switch" },
        { id: "Keys", icon: "keyboard", name: "Keyboard", about: "Glass, pictures, key size", words: "typing gboard blur translucent" },
        { id: "Gestures", icon: "smartphone", name: "Gestures", about: "Back edges, navigation pill", words: "swipe navigation" },
        { id: "Language", icon: "language", name: "Language", about: "For apps and dates", words: "locale region translation" },
        { id: "Terminal", icon: "terminal", name: "Terminal", about: "Text size, extra keys, updates", words: "shell poopterm console version" },
        { id: "Android", icon: "android", name: "Android apps", about: "Waydroid", words: "waydroid play container" },
        { id: "About", icon: "info", name: "About this " + Backend.deviceModel, about: "Hardware, software, battery health, network", words: "device phone version kernel imei storage memory model reset" }
    ]

    SettingsPage {
        id: menu
        visible: root.page === ""
        Rectangle {
            width: parent.width; height: 52; radius: 26; color: Theme.containerHighest
            MIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "search"; color: Theme.textDim }
            TextInput {
                id: field
                anchors { left: parent.left; leftMargin: 52; right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
                color: Theme.text; selectionColor: Theme.primary; clip: true
                font { family: Theme.font; pixelSize: 16 * Theme.cfg.fontScale }
                Label { visible: !field.text; text: "Search settings"; size: 16; color: Theme.textDim }
            }
        }
        Grid {
            id: results
            width: parent.width
            columns: width >= 940 ? 2 : 1
            columnSpacing: 16
            rowSpacing: 2
            readonly property var shown: root.pages.filter(p => (p.name + " " + p.about + " " + p.words).toLowerCase().includes(field.text.trim().toLowerCase()))
            Repeater {
                model: results.shown
                ListRow {
                    required property var modelData
                    width: (results.width - (results.columns - 1) * results.columnSpacing) / results.columns
                    height: Math.max(60, implicitHeight)
                    icon: modelData.icon; title: modelData.name; subtitle: modelData.about
                    onClicked: root.page = modelData.id
                }
            }
        }
        Label { x: 18; visible: results.shown.length === 0; text: "Nothing matches “" + field.text + "”"; color: Theme.textDim }
    }
    Loader {
        id: sub
        anchors.fill: parent
        active: root.page !== ""
        source: active ? "settings/" + root.page + ".qml" : ""
        onLoaded: if (Theme.fx && !Theme.lite) enter.restart()
        ParallelAnimation {
            id: enter
            NumberAnimation { target: sub; property: "opacity"; from: 0; to: 1; duration: Theme.fast }
            NumberAnimation { target: slide; property: "x"; from: 56; to: 0; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized }
        }
        transform: Translate { id: slide }
    }
    Connections { target: sub.item; ignoreUnknownSignals: true; function onPickIcon(id) { picker.active = true; if (picker.item) picker.item.open(id) } }
    Loader { id: picker; anchors.fill: parent; active: false; sourceComponent: IconPicker {} }
    function back() {
        if (picker.item && picker.item.shown) { picker.item.shown = false; return true }
        if (page !== "") { page = ""; return true }
        return false
    }
}
