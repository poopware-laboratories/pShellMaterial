import QtQuick
import M3
Item {
    id: root
    required property var shell
    readonly property int columns: shell.wide ? Math.floor((width - 24) / 112) : Theme.cfg.columns
    readonly property int rows: Theme.cfg.rows
    // Every icon with its page, column and row. Icons that were never moved fill the free places, low on
    // the page where thumbs reach. One that does not fit a smaller grid moves over until there is room again.
    readonly property var placed: {
        const at = Theme.cfg.homeAt, taken = {}, out = [], rest = []
        const free = (p, c, r) => !taken[[p, c, r]]
        const put = (app, p, c, r) => { taken[[p, c, r]] = true; out.push({ app: app, page: p, column: c, row: r }) }
        for (const app of Backend.home) {
            const a = at[app.id]
            if (a && a.page >= 0 && a.column < columns && a.row < rows && free(a.page, a.column, a.row)) put(app, a.page, a.column, a.row)
            else rest.push(app)
        }
        const first = Math.max(0, rows - Math.ceil(rest.length / columns))
        let p = 0, i = first * columns
        for (const app of rest) {
            while (!free(p, i % columns, Math.floor(i / columns)))
                if (++i >= columns * rows) { i = 0; p++ }
            put(app, p, i % columns, Math.floor(i / columns))
        }
        return out
    }
    readonly property int used: placed.reduce((n, x) => Math.max(n, x.page + 1), 1)
    property var carried: null          // the icon under the finger
    onPagesChanged: setPages()
    Component.onCompleted: setPages()
    function setPages() {
        while (pageList.count < pages) pageList.append({})
        if (pageList.count > pages) pageList.remove(pages, pageList.count - pages)
    }
    readonly property real pan: pages > 1 ? Math.max(0, Math.min(1, pager.contentX / (pager.width * (pages - 1)))) : 0.5
    readonly property int pages: used + (carried ? 1 : 0)       // an empty page to drop it on
    readonly property real cellWidth: (pager.width - 24) / columns
    readonly property real cellHeight: pager.height / rows

    // Pins every icon where it is, so that one leaving doesn't move the others.
    function keep() {
        const at = {}
        for (const i of placed) at[i.app.id] = { page: i.page, column: i.column, row: i.row }
        Backend.set("homeAt", at)
    }
    function drop(app, x, y) {
        const p = pager.mapFromItem(null, x, y), page = pager.currentIndex
        const column = Math.max(0, Math.min(columns - 1, Math.floor((p.x - 12) / cellWidth)))
        const row = Math.max(0, Math.min(rows - 1, Math.floor(p.y / cellHeight)))
        const under = placed.find(i => i.page === page && i.column === column && i.row === row && i.app.id !== app.id)
        // On the middle of another icon: into a folder. Next to it: they change places.
        const off = Math.hypot(p.x - 12 - (column + 0.5) * cellWidth, p.y - ((row + 1) * cellHeight - 8 - (Theme.cfg.labels ? 28 : 0) - Theme.cfg.iconSize / 2))
        if (under && !app.folder && off < Theme.cfg.iconSize * 0.4) {
            keep(); Backend.putInFolder(app.id, under.app.id)
            return
        }
        const old = placed.find(i => i.app.id === app.id), other = placed.find(i => i.page === page && i.column === column && i.row === row)
        const at = {}
        for (const i of placed) at[i.app.id] = { page: i.page, column: i.column, row: i.row }        // the others stay where they are
        if (other && old) at[other.app.id] = { page: old.page, column: old.column, row: old.row }
        at[app.id] = { page: page, column: column, row: row }
        // Close the gap when a page in the middle is empty now.
        const pagesUsed = [...new Set(Object.values(at).map(a => a.page))].sort((a, b) => a - b)
        for (const id in at) at[id].page = pagesUsed.indexOf(at[id].page)
        Backend.set("homeAt", at)
    }

    MouseArea {
        anchors.fill: parent
        onPressAndHold: e => root.shell.popup.show(e.x, e.y, [
            { text: "Wallpaper and colour", icon: "palette", run: () => root.shell.openSettings("Colour") },
            { text: "Home settings", icon: "settings", run: () => root.shell.openSettings("Home") },
            { text: "All apps", icon: "apps", run: () => root.shell.settleDrawer(true) }])
    }
    Column {
        id: glance
        x: 28; y: root.shell.barHeight + 32
        opacity: Theme.cfg.showGlance ? 1 : 0
        spacing: 2
        Label { text: root.shell.now.toLocaleDateString(Qt.locale(), "dddd"); size: 34; color: Theme.wallInk }
        Label { text: root.shell.now.toLocaleDateString(Qt.locale(), "d MMMM"); size: 16; color: Theme.onPicture ? Theme.wallInk : Theme.textDim }
    }
    ListView {
        id: pager
        anchors { left: parent.left; right: parent.right; top: glance.bottom; topMargin: 28; bottom: dots.top }
        orientation: ListView.Horizontal
        snapMode: ListView.SnapOneItem
        highlightRangeMode: ListView.StrictlyEnforceRange
        boundsBehavior: root.pages > 1 ? Flickable.DragAndOvershootBounds : Flickable.StopAtBounds
        model: ListModel { id: pageList }       // a plain number would rebuild every page when it changes
        interactive: !root.carried
        cacheBuffer: width * root.pages         // the page an icon is dragged from must stay alive
        highlightMoveDuration: Theme.medium
        delegate: Item {
            id: page
            required property int index
            width: pager.width; height: pager.height
            HomeGesture { shell: root.shell }     // a Flickable hides presses from handlers outside it
            Repeater {
                model: root.placed.filter(i => i.page === page.index)
                AppIcon {
                    id: icon
                    required property var modelData
                    app: modelData.app
                    x: 12 + modelData.column * root.cellWidth
                    y: (modelData.row + 1) * root.cellHeight - height - 8
                    width: root.cellWidth
                    opacity: moving ? 0 : 1
                    movable: true
                    ink: Theme.wallInk
                    onLaunch: r => app.folder ? root.shell.openFolder(app, r) : root.shell.open(app, r)
                    onMenu: (cx, top) => root.shell.iconMenu(app, cx, top)
                    onMoved: (x, y) => {
                        if (!root.carried) { root.shell.popup.shown = false; root.carried = app }
                        const p = root.mapFromItem(null, x, y)
                        ghost.x = p.x - ghost.width / 2; ghost.y = p.y - Theme.cfg.iconSize / 2
                        turn.by = p.x < 36 ? -1 : p.x > root.width - 36 ? 1 : 0
                    }
                    onDropped: (x, y, cancelled) => {
                        const home = root, app = home.carried      // moving it replaces this icon
                        turn.by = 0
                        if (app && !cancelled) home.drop(app, x, y)
                        home.carried = null
                    }
                }
            }
        }
    }
    Timer {
        id: turn        // holding an icon at the edge turns the page
        property int by: 0
        interval: 600
        running: by !== 0
        repeat: true
        onTriggered: pager.currentIndex = Math.max(0, Math.min(root.pages - 1, pager.currentIndex + by))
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
                color: index === pager.currentIndex ? Theme.primary : Theme.alpha(Theme.wallInk, 0.35)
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
    AppIcon {
        id: ghost
        visible: !!root.carried
        app: root.carried
        showLabel: false
        width: root.cellWidth
        z: 2
        enabled: false
    }
}
