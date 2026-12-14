import QtQuick
import M3
// Every picture on the device by month, and one at a time with pinch to zoom.
Page {
    id: root
    title: "Gallery"
    canGoBack: current >= 0
    onBackRequested: close()
    property bool viewing: false
    property var pictures: []
    property int current: -1
    readonly property int across: Math.max(3, Math.floor(width / 150))
    // Rows of the list: a month's name, or as many pictures as fit side by side.
    readonly property var rows: {
        const out = []
        let month = "", row = null
        pictures.forEach((p, i) => {
            const m = new Date(p.at).toLocaleDateString(Qt.locale(), "MMMM yyyy")
            if (m !== month) { month = m; row = null; out.push({ month: m, from: -1, n: 0 }) }
            if (!row || row.n === across) { row = { month: "", from: i, n: 0 }; out.push(row) }
            row.n++
        })
        return out
    }
    function load() { pictures = Backend.pictures() }
    function open(i) { viewing = true; viewer.currentIndex = i; viewer.positionViewAtIndex(i, ListView.Beginning); current = i }
    function close() { current = -1; viewing = false }
    function remove() {
        const i = current, path = pictures[i].path
        if (!Backend.trash(path)) { said.text = "This picture can't be deleted"; return }
        pictures = pictures.filter(p => p.path !== path)
        sure = false
        if (!pictures.length) close(); else open(Math.min(i, pictures.length - 1))
    }
    property bool sure: false
    onCurrentChanged: { sure = false; said.text = "" }
    Component.onCompleted: load()

    ListView {
        id: list
        anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
        visible: root.current < 0
        model: root.rows
        bottomMargin: 20
        delegate: Item {
            id: line
            required property var modelData
            readonly property real side: list.width / root.across
            width: list.width; height: modelData.month ? 48 : side
            Label { visible: !!line.modelData.month; x: 12; anchors { bottom: parent.bottom; bottomMargin: 8 } text: line.modelData.month; strong: true; color: Theme.primary }
            Row {
                Repeater {
                    model: line.modelData.n
                    Item {
                        id: cell
                        required property int index
                        readonly property var picture: root.pictures[line.modelData.from + index]
                        width: line.side; height: line.side
                        Rectangle {
                            anchors { fill: parent; margins: 2 }
                            color: Theme.containerHigh; radius: 4
                            Image { anchors.fill: parent; source: cell.picture ? cell.picture.url : ""; sourceSize { width: 240; height: 240 } fillMode: Image.PreserveAspectCrop; asynchronous: true; autoTransform: true }
                        }
                        Pressable { anchors.fill: parent; corner: 4; Accessible.name: cell.picture ? cell.picture.path.split("/").pop() : ""; onClicked: root.open(line.modelData.from + cell.index) }
                    }
                }
            }
        }
    }
    Column {
        anchors.centerIn: parent
        visible: root.pictures.length === 0
        spacing: 8
        MIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "image"; size: 48; color: Theme.textDim }
        Label { text: "No pictures yet"; size: 18; anchors.horizontalCenter: parent.horizontalCenter }
        Label { text: "Put some in Pictures or Downloads"; color: Theme.textDim; anchors.horizontalCenter: parent.horizontalCenter }
        MButton { anchors.horizontalCenter: parent.horizontalCenter; tonal: true; icon: "replay"; text: "Look again"; onClicked: root.load() }
    }

    // One picture at a time, over the whole window
    Rectangle {
        parent: root
        anchors.fill: parent
        visible: root.current >= 0
        color: "black"
        ListView {
            id: viewer
            anchors.fill: parent
            orientation: ListView.Horizontal
            snapMode: ListView.SnapOneItem
            highlightRangeMode: ListView.StrictlyEnforceRange
            highlightMoveDuration: 0
            cacheBuffer: width
            interactive: !(currentItem && currentItem.zoomed)
            model: root.viewing ? root.pictures : []
            onCurrentIndexChanged: if (root.current >= 0 && currentIndex >= 0) root.current = currentIndex
            delegate: Flickable {
                id: page
                required property var modelData
                readonly property bool zoomed: photo.zoom > 1.01
                width: viewer.width; height: viewer.height
                contentWidth: photo.width; contentHeight: photo.height
                interactive: zoomed
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Image {
                    id: photo
                    property real zoom: 1
                    width: page.width * zoom; height: page.height * zoom
                    source: page.modelData.url
                    // Twice the screen is enough to zoom into, and keeps big photos out of memory.
                    sourceSize { width: Math.min(2560, page.width * 2); height: Math.min(2560, page.height * 2) }
                    fillMode: Image.PreserveAspectFit; asynchronous: true; autoTransform: true
                    function to(z, x, y) {
                        z = Math.max(1, Math.min(6, z))
                        const k = z / zoom, px = page.contentX + x, py = page.contentY + y
                        zoom = z
                        page.contentX = Math.max(0, Math.min(width - page.width, px * k - x))
                        page.contentY = Math.max(0, Math.min(height - page.height, py * k - y))
                    }
                }
                PinchHandler {
                    target: null
                    property real from: 1
                    onActiveChanged: if (active) from = photo.zoom
                    onActiveScaleChanged: if (active) photo.to(from * activeScale, centroid.position.x - page.contentX, centroid.position.y - page.contentY)
                }
                TapHandler {
                    onSingleTapped: bars.shown = !bars.shown
                    onDoubleTapped: e => photo.to(page.zoomed ? 1 : 2.5, e.position.x - page.contentX, e.position.y - page.contentY)
                }
                Label { anchors.centerIn: parent; visible: photo.status === Image.Error; text: "This picture can't be opened"; color: "white" }
            }
        }
        Item {
            id: bars
            property bool shown: true
            anchors.fill: parent
            visible: shown
            readonly property var picture: root.current >= 0 ? root.pictures[root.current] : null
            Rectangle {
                width: parent.width; height: root.topInset + 64; color: "#99000000"
                MouseArea { anchors.fill: parent }
                IconButton { x: 4; anchors { bottom: parent.bottom; bottomMargin: 8 } icon: "arrow_back"; ink: "white"; Accessible.name: "Back"; onClicked: root.close() }
                Label { x: 60; width: parent.width - 80; anchors { bottom: parent.bottom; bottomMargin: 20 } color: "white"; size: 16; text: bars.picture ? new Date(bars.picture.at).toLocaleString(Qt.locale(), "d MMMM yyyy, hh:mm") : "" }
            }
            Rectangle {
                width: parent.width; height: root.bottomInset + 72; anchors.bottom: parent.bottom; color: "#99000000"
                MouseArea { anchors.fill: parent }
                Label { id: said; visible: text !== ""; y: -36; anchors.horizontalCenter: parent.horizontalCenter; color: "white" }
                Row {
                    y: 12; anchors.horizontalCenter: parent.horizontalCenter; spacing: 12
                    MButton { implicitHeight: 48; tonal: true; icon: "palette"; text: "Use as wallpaper"; onClicked: { Backend.useImage(bars.picture.url); said.text = "Wallpaper changed" } }
                    MButton { implicitHeight: 48; tonal: !root.sure; icon: "delete"; text: root.sure ? "Delete it?" : "Delete"; onClicked: root.sure ? root.remove() : root.sure = true }
                }
            }
        }
    }
}
