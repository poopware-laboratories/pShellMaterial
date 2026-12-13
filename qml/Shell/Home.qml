import QtQuick
import M3
Item {
    id: root
    required property var shell
    readonly property int columns: shell.wide ? Math.floor((width - 24) / 112) : Theme.cfg.columns
    readonly property int perPage: columns * Theme.cfg.rows
    readonly property var apps: Backend.home
    readonly property int pages: Math.max(1, Math.ceil(apps.length / perPage))

    MouseArea {
        anchors.fill: parent
        onPressAndHold: e => root.shell.popup.show(e.x, e.y, [
            { text: "Wallpaper & style", icon: "palette", run: () => root.shell.openById("settings") },
            { text: "All apps", icon: "apps", run: () => root.shell.settleDrawer(true) }])
    }
    Column {
        id: glance
        x: 28; y: root.shell.barHeight + 32
        opacity: Theme.cfg.showGlance ? 1 : 0
        spacing: 2
        Label { text: root.shell.now.toLocaleDateString(Qt.locale(), "dddd"); size: 34 }
        Label { text: root.shell.now.toLocaleDateString(Qt.locale(), "d MMMM"); size: 16; color: Theme.textDim }
    }
    ListView {
        id: pager
        anchors { left: parent.left; right: parent.right; top: glance.bottom; topMargin: 28; bottom: dots.top }
        orientation: ListView.Horizontal
        snapMode: ListView.SnapOneItem
        highlightRangeMode: ListView.StrictlyEnforceRange
        boundsBehavior: root.pages > 1 ? Flickable.DragAndOvershootBounds : Flickable.StopAtBounds
        model: root.pages
        delegate: Item {
            id: page
            required property int index
            width: pager.width; height: pager.height
            HomeGesture { shell: root.shell }     // a Flickable hides presses from handlers outside it
            Grid {
                // Sit low on the page, where thumbs reach.
                anchors { bottom: parent.bottom; bottomMargin: 8; left: parent.left; leftMargin: 12 }
                columns: root.columns
                rowSpacing: 14
                Repeater {
                    model: root.apps.slice(page.index * root.perPage, (page.index + 1) * root.perPage)
                    AppIcon {
                        required property var modelData
                        app: modelData
                        width: (pager.width - 24) / root.columns
                        onLaunch: r => root.shell.open(modelData, r)
                        onMenu: (cx, top) => root.shell.iconMenu(modelData, cx, top)
                    }
                }
            }
        }
    }
    Row {
        id: dots
        anchors { bottom: dock.top; bottomMargin: 10; horizontalCenter: parent.horizontalCenter }
        height: 16; spacing: 6
        opacity: root.pages > 1 ? 1 : 0
        Repeater {
            model: root.pages
            Rectangle {
                required property int index
                anchors.verticalCenter: parent.verticalCenter
                width: index === pager.currentIndex ? 18 : 6; height: 6; radius: 3
                color: index === pager.currentIndex ? Theme.primary : Theme.alpha(Theme.text, 0.35)
                Behavior on width { NumberAnimation { duration: Theme.fast } }
            }
        }
    }
    Row {
        id: dock
        anchors { bottom: searchBar.top; bottomMargin: 18; horizontalCenter: parent.horizontalCenter }
        Repeater {
            model: root.shell.wide ? [] : Backend.dock
            AppIcon {
                required property var modelData
                app: modelData
                showLabel: false
                width: (root.width - 24) / Math.max(4, Backend.dock.length)
                onLaunch: r => root.shell.open(modelData, r)
                onMenu: (cx, top) => root.shell.iconMenu(modelData, cx, top)
            }
        }
    }
    Pressable {
        id: searchBar
        visible: Theme.cfg.showSearch && !root.shell.wide
        anchors { bottom: parent.bottom; bottomMargin: root.shell.wide ? 0 : Theme.cfg.showSearch ? 40 : -10; left: parent.left; right: parent.right; margins: 24 }
        height: 52
        color: Theme.glass(Theme.containerHigh, 0.75)
        Accessible.name: "Search apps"
        onClicked: root.shell.settleDrawer(true, true)
        MIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "search"; color: Theme.primary }
        Label { x: 52; anchors.verticalCenter: parent.verticalCenter; text: "Search apps"; size: 16; color: Theme.textDim }
    }
}
