import QtQuick
import M3
Rectangle {
    id: root
    clip: true
    color: Theme.dark ? Theme.surface : Theme.mix(Theme.surface, Theme.primaryContainer, 0.45)
    property string style: Theme.cfg.wallpaper
    readonly property color a: Theme.dark ? Theme.mix(Theme.surface, Theme.primaryContainer, 0.75) : Theme.mix(Theme.primaryContainer, Theme.primary, 0.12)
    readonly property color b: Theme.dark ? Theme.mix(Theme.surface, Theme.tertiaryContainer, 0.6) : Theme.tertiaryContainer
    readonly property color c: Theme.dark ? Theme.mix(Theme.surface, Theme.secondaryContainer, 0.7) : Theme.mix(Theme.secondaryContainer, Theme.primary, 0.08)

    Item {
        anchors.fill: parent
        visible: root.style === "bloom"
        Cookie { width: root.width * 1.25; height: width; x: root.width * 0.2; y: root.height * 0.3; color: root.a; rotation: 8 }
        Cookie { width: root.width * 0.7; height: width; x: -root.width * 0.22; y: root.height * 0.56; color: root.b; lobes: 6; depth: 0.1; rotation: 20 }
        Cookie { width: root.width * 0.42; height: width; x: root.width * 0.66; y: root.height * 0.2; color: root.c; lobes: 12; depth: 0.05 }
    }
    Item {
        anchors.fill: parent
        visible: root.style === "arches"
        Repeater {
            model: 4
            Rectangle {
                required property int index
                width: root.width * (1.3 - index * 0.28); height: root.height
                radius: width / 2
                anchors.horizontalCenter: parent.horizontalCenter
                y: root.height * (0.28 + index * 0.11)
                color: [root.c, root.a, root.b, Theme.mix(root.b, Theme.primary, 0.25)][index]
            }
        }
    }
    Loader {
        anchors.fill: parent
        active: ["waves", "dunes", "orbit", "petals", "sunrise"].includes(root.style)
        sourceComponent: ({ waves: waves, dunes: waves, orbit: orbit, petals: petals, sunrise: sunrise })[root.style] || null
    }
    Component {
        id: waves
        Item {
            readonly property bool dunes: root.style === "dunes"
            Cookie { visible: parent.dunes; width: root.width * 0.34; height: width; x: root.width * 0.56; y: root.height * 0.2; lobes: 1; depth: 0; color: root.b }
            Repeater {
                model: 5
                Wave { required property int index; width: root.width; height: root.height; phase: index * 1.9; level: 0.4 + index * 0.13; swell: parent.dunes ? 0.05 : 0.028; turns: parent.dunes ? 0.55 : 1.25
                       color: [root.c, root.a, Theme.mix(root.a, root.b, 0.6), root.b, Theme.mix(root.b, Theme.primary, 0.3)][index] }
            }
        }
    }
    Component {
        id: orbit
        Item {
            Repeater {
                model: 5
                Rectangle { required property int index; readonly property real d: root.width * (1.9 - index * 0.36); width: d; height: d; radius: d / 2; x: root.width * 0.72 - d / 2; y: root.height * 0.62 - d / 2
                            color: [Theme.mix(root.color, root.c, 0.6), root.c, root.a, root.b, Theme.mix(root.b, Theme.primary, 0.4)][index] }
            }
            Rectangle { width: root.width * 0.13; height: width; radius: width / 2; x: root.width * 0.12; y: root.height * 0.36; color: Theme.mix(root.a, Theme.primary, 0.6) }
        }
    }
    Component {
        id: petals
        Item {
            Repeater {
                model: 7
                Cookie { required property int index; width: root.width * (0.34 + (index * 37 % 5) * 0.09); height: width; x: root.width * [0.62, -0.1, 0.3, 0.78, -0.16, 0.42, 0.05][index]; y: root.height * [0.1, 0.24, 0.4, 0.46, 0.62, 0.7, 0.88][index]
                         lobes: [5, 8, 4, 6, 7, 5, 9][index]; depth: 0.13; rotation: index * 41; color: [root.a, root.b, root.c][index % 3] }
            }
        }
    }
    Component {
        id: sunrise
        Item {
            Rectangle { anchors.fill: parent; gradient: Gradient { GradientStop { position: 0.2; color: root.color } GradientStop { position: 0.75; color: root.b } GradientStop { position: 1; color: root.a } } }
            Cookie { width: root.width * 0.72; height: width; anchors.horizontalCenter: parent.horizontalCenter; y: root.height * 0.5; lobes: 14; depth: 0.035; color: Theme.mix(root.b, Theme.tertiary, 0.35) }
            Wave { width: root.width; height: root.height; level: 0.74; phase: 1; swell: 0.03; turns: 0.7; color: root.a }
            Wave { width: root.width; height: root.height; level: 0.85; phase: 3.4; swell: 0.03; turns: 0.8; color: Theme.mix(root.a, Theme.primary, 0.25) }
        }
    }
    // Pictures fade in, and move a little less than the home pages in front of them.
    property bool shaded: false
    property real pan: 0               // 0 to 1 across the home screen's pages
    property real reach: 0             // how much wider than the screen the picture is
    // False for a moment after every change. A copy painted once must not outlive what it shows.
    property bool settled: false
    function changed() { settled = false; settle.restart() }
    onStyleChanged: changed()
    onColorChanged: changed()
    onWidthChanged: changed()
    onHeightChanged: changed()
    Component.onCompleted: changed()
    Timer { id: settle; interval: 400; onTriggered: root.settled = photo.status !== Image.Loading }
    readonly property string picture: style.startsWith("file:") ? style : style.startsWith("picture:") ? Qt.resolvedUrl("../Wallpapers/" + style.slice(8) + ".jpg") : ""
    Image {
        id: photo
        width: root.width * (1 + root.reach); height: parent.height
        x: -root.width * root.reach * root.pan
        visible: root.picture !== ""
        source: root.picture
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        sourceSize.height: Math.ceil(root.height * Screen.devicePixelRatio)
        opacity: Theme.lite || status === Image.Ready ? 1 : 0
        onStatusChanged: root.changed()
        Behavior on opacity { NumberAnimation { duration: Theme.slow } }
    }
    Rectangle {
        id: veil
        // Keeps the clock and status bar readable over a bright sky or a dark one.
        visible: root.shaded && root.picture !== "" && Theme.onPicture
        width: root.width; height: root.height * 0.34
        readonly property color shade: Theme.cfg.wallpaperInk === "light" ? "#000000" : "#ffffff"
        gradient: Gradient { GradientStop { position: 0; color: Theme.alpha(veil.shade, 0.5) } GradientStop { position: 1; color: Theme.alpha(veil.shade, 0) } }
    }
}
