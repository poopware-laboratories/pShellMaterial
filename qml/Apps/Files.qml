import QtQuick
import M3
// Places first, then folders. Holding a file picks it; more can be picked with a tap.
Page {
    id: root
    property string folder: ""                  // empty: the places
    property var trail: []                      // folders to go back through
    property var entries: []
    property var places: []
    property var picked: ({})
    property var carried: null                  // { paths, move } between picking and "here"
    property bool searching: false
    property bool busy: false
    property string asking: ""                  // "rename" or "make"
    property bool sure: false
    readonly property int count: Object.keys(picked).length
    property var look: Object.assign({ order: "name", grid: false, hidden: false }, JSON.parse(Backend.load("files") || "{}"))
    title: count ? count + " selected" : searching ? "" : folder === "" ? "Files" : name(folder)
    canGoBack: count > 0 || searching || asking !== "" || folder !== ""
    onBackRequested: {
        if (asking) asking = ""
        else if (count) picked = {}
        else if (searching) { searching = false; words.text = ""; load() }
        else { const t = trail.slice(); folder = t.pop(); trail = t; load() }
    }
    function name(path) { const p = places.find(p => p.path === path); return p ? p.name : path.split("/").pop() }
    function size(b) { const u = ["B", "kB", "MB", "GB", "TB"]; let i = 0; while (b >= 1000 && i < 4) { b /= 1000; i++ } return (i && b < 100 ? b.toFixed(1) : Math.round(b)) + " " + u[i] }
    function enter(path) { trail = trail.concat([folder]); folder = path; searching = false; words.text = ""; load() }
    function load() {
        picked = {}; sure = false; said.text = ""
        if (folder === "") { places = Backend.places(); entries = [] }
        else entries = Backend.folder(folder, look.order, look.hidden, searching ? words.text : "")
    }
    function set(key, value) { const l = Object.assign({}, look); l[key] = value; look = l; Backend.save("files", JSON.stringify(l)); load() }
    function pick(path) { const p = Object.assign({}, picked); if (p[path]) delete p[path]; else p[path] = true; picked = p; sure = false }
    function open(e) { if (count) pick(e.path); else if (e.folder) enter(e.path); else Qt.openUrlExternally(e.url) }
    function carry(move) { carried = { paths: Object.keys(picked), move: move }; picked = {} }
    function drop() { busy = true; Backend.transfer(carried.paths, folder, carried.move); carried = null }
    function remove() {
        if (!sure) { sure = true; return }
        const left = Object.keys(picked).filter(p => !Backend.trash(p))
        load()
        if (left.length) said.text = name(left[0]) + " can't be deleted"
    }
    function answer() {
        const text = reply.text.trim()
        const ok = asking === "make" ? Backend.makeFolder(folder, text) : Backend.rename(Object.keys(picked)[0], text)
        if (!ok) { wrong.text = "That name is taken or not allowed"; return }
        asking = ""; load()
    }
    function ask(what) { reply.text = what === "rename" ? name(Object.keys(picked)[0]) : ""; wrong.text = ""; asking = what; reply.input.forceActiveFocus() }
    onAskingChanged: if (!asking) reply.input.focus = false        // the keyboard goes with it
    onSearchingChanged: if (!searching) words.input.focus = false
    Component.onCompleted: load()
    Connections {
        target: Backend
        function onFolderChanged() { refresh.restart() }
        function onTransferred(problem) { root.busy = false; root.load(); said.text = problem }
    }
    // A download changes its folder many times a second.
    Timer { id: refresh; interval: 400; onTriggered: if (!root.count && !root.asking) { const y = list.contentY; root.load(); list.contentY = y } }

    actions: [
        IconButton { visible: root.folder !== "" && !root.count; icon: root.searching ? "close" : "search"; Accessible.name: root.searching ? "Close search" : "Search"; onClicked: { root.searching = !root.searching; words.text = ""; if (root.searching) words.input.forceActiveFocus(); root.load() } },
        IconButton { visible: root.folder !== "" && !root.count && !root.searching; icon: "create_new_folder"; Accessible.name: "New folder"; onClicked: root.ask("make") },
        IconButton { visible: root.folder !== "" && !root.count && !root.searching; icon: root.look.grid ? "view_list" : "grid_view"; Accessible.name: root.look.grid ? "Show as list" : "Show as grid"; onClicked: root.set("grid", !root.look.grid) },
        IconButton { visible: root.folder !== "" && !root.count && !root.searching; icon: "sort"; Accessible.name: "Sort"; onClicked: sorting.shown = !sorting.shown },
        IconButton { visible: root.count > 0; icon: "content_copy"; Accessible.name: "Copy"; onClicked: root.carry(false) },
        IconButton { visible: root.count > 0; icon: "drive_file_move"; Accessible.name: "Move"; onClicked: root.carry(true) },
        IconButton { visible: root.count === 1; icon: "edit"; Accessible.name: "Rename"; onClicked: root.ask("rename") },
        IconButton { visible: root.count > 0 && !root.sure; icon: "delete"; Accessible.name: "Delete"; onClicked: root.remove() },
        MButton { visible: root.sure; text: "Move to trash?"; onClicked: root.remove() }
    ]
    TextBox {
        id: words
        parent: root
        visible: root.searching && !root.count
        x: 60; y: root.topInset + 8; width: root.width - 120; implicitHeight: 48
        hint: "Search in " + root.name(root.folder)
        input.onTextEdited: typed.restart()
        onAccepted: root.load()
        Timer { id: typed; interval: 350; onTriggered: root.load() }
    }

    // Places
    Flickable {
        id: home
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        visible: root.folder === ""
        contentHeight: shelf.height + 24
        Column {
            id: shelf
            width: parent.width
            spacing: 24
            Flow {
                id: tiles
                width: parent.width
                spacing: 8
                readonly property int across: Math.max(2, Math.floor(width / 220))
                Repeater {
                    model: root.places.filter(p => !p.total)
                    Pressable {
                        id: tile
                        required property var modelData
                        width: (tiles.width - 8 * (tiles.across - 1)) / tiles.across - 0.01; height: 64
                        corner: 16; color: Theme.containerLow
                        Accessible.name: modelData.name
                        onClicked: root.enter(modelData.path)
                        MIcon { x: 18; anchors.verticalCenter: parent.verticalCenter; name: tile.modelData.icon; color: Theme.primary }
                        Label { x: 56; width: parent.width - 68; anchors.verticalCenter: parent.verticalCenter; text: tile.modelData.name; size: 16 }
                    }
                }
            }
            Column {
                width: parent.width
                spacing: 8
                Label { x: 4; text: "Storage"; strong: true; color: Theme.primary }
                Repeater {
                    model: root.places.filter(p => p.total)
                    Pressable {
                        id: drive
                        required property var modelData
                        width: parent.width; height: 92
                        corner: 16; color: Theme.containerLow
                        Accessible.name: modelData.name
                        onClicked: root.enter(modelData.path)
                        MIcon { x: 18; y: 20; name: drive.modelData.icon; color: Theme.textDim }
                        Label { x: 56; y: 14; width: parent.width - 74; text: drive.modelData.name; size: 16 }
                        Label { x: 56; y: 38; width: parent.width - 74; text: root.size(drive.modelData.free) + " free of " + root.size(drive.modelData.total); size: 13; color: Theme.textDim }
                        Rectangle {
                            x: 56; y: 68; width: parent.width - 74; height: 6; radius: 3; color: Theme.containerHighest
                            Rectangle { height: 6; radius: 3; width: Math.max(6, parent.width * (1 - drive.modelData.free / drive.modelData.total)); color: Theme.primary }
                        }
                    }
                }
            }
        }
    }

    // One folder. A row of the list is one file, or as many tiles as fit.
    ListView {
        id: list
        anchors { fill: parent; leftMargin: 16; rightMargin: 16; bottomMargin: foot.visible ? foot.height : 0 }
        visible: root.folder !== ""
        readonly property int across: root.look.grid ? Math.max(3, Math.floor(width / 130)) : 1
        model: visible ? Math.ceil(root.entries.length / across) : 0
        spacing: root.look.grid ? 0 : 2
        bottomMargin: 20
        clip: true
        delegate: Row {
            id: line
            required property int index
            Repeater {
                model: list.across
                Loader {
                    id: spot
                    required property int index
                    readonly property int at: line.index * list.across + index
                    property var entry: root.entries[at] || null
                    property bool on: !!entry && !!root.picked[entry.path]
                    width: list.width / list.across
                    active: !!entry
                    sourceComponent: root.look.grid ? gridTile : listRow
                }
            }
        }
    }
    Component {
        id: listRow
        ListRow {
            id: row
            readonly property var entry: parent ? parent.entry : null
            readonly property bool on: parent ? parent.on : false
            readonly property int at: parent ? parent.at : 0
            topLeftRadius: at === 0 ? 20 : 4; topRightRadius: topLeftRadius
            bottomLeftRadius: at === root.entries.length - 1 ? 20 : 4; bottomRightRadius: bottomLeftRadius
            color: on ? Theme.secondaryContainer : Theme.containerLow
            icon: !entry ? "" : on ? "check" : ({ folder: "folder", picture: "image", music: "music_note", film: "movie" })[entry.kind] || "draft"
            title: entry ? entry.name : ""
            subtitle: !entry ? "" : (entry.folder ? "" : root.size(entry.size) + " · ") + new Date(entry.at).toLocaleDateString(Qt.locale(), "d MMM yyyy")
            onClicked: root.open(entry)
            onHeld: root.pick(entry.path)
        }
    }
    Component {
        id: gridTile
        Pressable {
            id: tile
            readonly property var entry: parent ? parent.entry : null
            readonly property bool on: parent ? parent.on : false
            width: parent ? parent.width : 0; height: width + 36
            corner: 16
            color: on ? Theme.secondaryContainer : "transparent"
            Accessible.name: entry ? entry.name : ""
            onClicked: root.open(entry)
            onHeld: root.pick(entry.path)
            Rectangle {
                id: plate
                x: 8; y: 8; width: parent.width - 16; height: width; radius: 12
                color: Theme.containerLow
                clip: true
                MIcon { anchors.centerIn: parent; size: 40; name: !tile.entry ? "" : ({ folder: "folder", picture: "image", music: "music_note", film: "movie" })[tile.entry.kind] || "draft"; color: tile.entry && tile.entry.folder ? Theme.primary : Theme.textDim }
                Image { anchors.fill: parent; visible: status === Image.Ready; source: tile.entry && tile.entry.kind === "picture" ? tile.entry.url : ""; sourceSize { width: 200; height: 200 } fillMode: Image.PreserveAspectCrop; asynchronous: true; autoTransform: true }
                Rectangle { visible: tile.on; x: 6; y: 6; width: 24; height: 24; radius: 12; color: Theme.primary; MIcon { anchors.centerIn: parent; name: "check"; size: 16; color: Theme.primaryInk } }
            }
            Label { anchors { top: plate.bottom; topMargin: 6; left: parent.left; right: parent.right; margins: 8 } text: tile.entry ? tile.entry.name : ""; size: 13; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideMiddle }
        }
    }
    Label {
        anchors.centerIn: parent
        visible: root.folder !== "" && root.entries.length === 0
        text: root.searching && words.text ? "Nothing found" : "This folder is empty"
        size: 16; color: Theme.textDim
    }

    // Sorting
    MouseArea { anchors.fill: parent; visible: sorting.shown; onClicked: sorting.shown = false }
    Rectangle {
        id: sorting
        property bool shown: false
        visible: shown && !root.count
        anchors { right: parent.right; rightMargin: 16 }
        width: 240; height: choices.height + 16; radius: 16; color: Theme.containerHigh
        Column {
            id: choices
            y: 8; width: parent.width
            Repeater {
                model: [["name", "Name"], ["new", "Newest first"], ["large", "Largest first"]]
                ListRow { required property var modelData; color: "transparent"; implicitHeight: 48; title: modelData[1]; icon: root.look.order === modelData[0] ? "check" : "sort"; onClicked: { sorting.shown = false; root.set("order", modelData[0]) } }
            }
            ListRow { color: "transparent"; implicitHeight: 48; title: "Hidden files"; icon: root.look.hidden ? "check" : "draft"; onClicked: { sorting.shown = false; root.set("hidden", !root.look.hidden) } }
        }
    }

    // Copying, and what went wrong
    Rectangle {
        id: foot
        visible: root.folder !== "" && (!!root.carried || root.busy || said.text !== "")
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 72; color: Theme.containerHigh
        Label { id: said; visible: !root.carried && !root.busy; anchors { left: parent.left; leftMargin: 24; right: parent.right; rightMargin: 24; verticalCenter: parent.verticalCenter } }
        Label { visible: root.busy; anchors { left: parent.left; leftMargin: 24; verticalCenter: parent.verticalCenter } text: "Working on it…" }
        Row {
            visible: !!root.carried && !root.busy
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            spacing: 8
            MButton { implicitHeight: 48; filled: false; text: "Cancel"; onClicked: root.carried = null }
            MButton { implicitHeight: 48; icon: "content_paste"; text: root.carried && root.carried.move ? "Move here" : "Copy here"; onClicked: root.drop() }
        }
    }

    // A name for a new folder, or another one for a file
    Rectangle {
        parent: root
        anchors.fill: parent
        visible: root.asking !== ""
        color: "#99000000"
        MouseArea { anchors.fill: parent; onClicked: root.asking = "" }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: root.topInset + 72
            width: Math.min(parent.width - 32, 420); height: form.height + 48; radius: 28; color: Theme.containerHigh
            MouseArea { anchors.fill: parent }
            Column {
                id: form
                x: 24; y: 24; width: parent.width - 48; spacing: 16
                Label { text: root.asking === "rename" ? "Rename" : "New folder"; size: 22 }
                TextBox { id: reply; hint: "Name"; onAccepted: root.answer() }
                Label { id: wrong; visible: text !== ""; color: Theme.error }
                Row {
                    anchors.right: parent.right; spacing: 8
                    MButton { filled: false; text: "Cancel"; onClicked: root.asking = "" }
                    MButton { text: root.asking === "rename" ? "Rename" : "Create"; onClicked: root.answer() }
                }
            }
        }
    }
}
