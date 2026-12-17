import QtQuick
import M3
// A month, the day picked in it, and events that can repeat and remind.
Page {
    id: root
    title: editing ? (draft.id ? "Edit event" : "New event") : shown.toLocaleDateString(Qt.locale(), shown.getFullYear() === today.getFullYear() ? "MMMM" : "MMMM yyyy").replace(/^./, c => c.toUpperCase())
    canGoBack: editing
    onBackRequested: editing = false
    property string saved: Backend.load("calendar") || "[]"
    property date today: new Date()
    property date shown: new Date(today.getFullYear(), today.getMonth(), 1)
    property string picked: key(today)
    property bool editing: false
    property var draft: ({})
    readonly property bool wide: width > height && width > 700
    Timer { interval: 30000; running: true; repeat: true; onTriggered: if (root.key(new Date()) !== root.key(root.today)) root.today = new Date() }

    function key(d) { return d.getFullYear() + "-" + String(d.getMonth() + 1).padStart(2, "0") + "-" + String(d.getDate()).padStart(2, "0") }
    function day(k) { const p = k.split("-"); return new Date(+p[0], p[1] - 1, +p[2]) }
    function turn(n) { shown = new Date(shown.getFullYear(), shown.getMonth() + n, 1) }
    function pick(k) { picked = k; const d = day(k); if (d.getMonth() !== shown.getMonth() || d.getFullYear() !== shown.getFullYear()) shown = new Date(d.getFullYear(), d.getMonth(), 1) }
    // Six weeks, starting on the locale's first day of the week
    readonly property date first: { const d = new Date(shown), w = Qt.locale().firstDayOfWeek % 7; d.setDate(1 - (d.getDay() - w + 7) % 7); return d }
    readonly property var cells: { const out = []; for (let i = 0; i < 42; i++) out.push(new Date(first.getFullYear(), first.getMonth(), first.getDate() + i)); return out }
    readonly property var byDay: { const m = {}; Backend.events(saved, key(cells[0]), key(cells[41])).forEach(e => (m[e.on] = m[e.on] || []).push(e)); return m }
    readonly property var agenda: byDay[picked] || Backend.events(saved, picked, picked)

    function store(list) { saved = JSON.stringify(list); Backend.save("calendar", saved) }
    function create() {
        const h = new Date().getHours() + 1
        draft = { id: 0, title: "", date: picked, time: h < 24 ? String(h).padStart(2, "0") + ":00" : "", minutes: 60, repeat: "", remind: 10 }
        name.text = ""; editing = true; name.input.forceActiveFocus()
    }
    function edit(id) { draft = Object.assign({}, JSON.parse(saved).find(e => e.id === id)); name.text = draft.title; editing = true }
    function change(k, v) { const d = Object.assign({}, draft); d[k] = v; draft = d }
    function keep() {
        const e = Object.assign({}, draft, { title: name.text.trim() || "Untitled" })
        const rest = JSON.parse(saved).filter(x => x.id !== e.id)
        if (!e.id) e.id = Date.now()
        store(rest.concat([e])); pick(e.date); Qt.inputMethod.hide(); editing = false
    }
    function remove() { store(JSON.parse(saved).filter(x => x.id !== draft.id)); editing = false }
    function moveTime(n) {
        const p = draft.time.split(":"), t = ((+p[0] * 60 + +p[1] + n) % 1440 + 1440) % 1440
        change("time", String(Math.floor(t / 60)).padStart(2, "0") + ":" + String(t % 60).padStart(2, "0"))
    }
    function moveDay(n) { const d = day(draft.date); d.setDate(d.getDate() + n); change("date", key(d)) }
    function hour(t) { const p = t.split(":"); return Theme.time(new Date(2000, 0, 1, +p[0], +p[1])) }
    actions: [
        IconButton { visible: !root.editing; icon: "event"; Accessible.name: "Today"; onClicked: root.pick(root.key(root.today)) },
        IconButton { visible: !root.editing; icon: "arrow_back"; Accessible.name: "Month before"; onClicked: root.turn(-1) },
        IconButton { visible: !root.editing; icon: "arrow_forward"; Accessible.name: "Month after"; onClicked: root.turn(1) },
        IconButton { visible: root.editing && !!root.draft.id; icon: "delete"; Accessible.name: "Delete"; onClicked: root.remove() },
        MButton { visible: root.editing; text: "Save"; onClicked: root.keep() }
    ]

    Item {
        id: month
        visible: !root.editing
        x: 12
        width: root.wide ? parent.width * 0.56 : parent.width - 24
        height: root.wide ? parent.height - 12 : Math.min(parent.height * 0.56, width)
        readonly property real cw: width / 7
        readonly property real ch: (height - 28) / 6
        Row {
            Repeater {
                model: 7
                Label {
                    required property int index
                    width: month.cw; height: 28; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                    text: root.cells[index].toLocaleDateString(Qt.locale(), "ddd"); size: 13; color: Theme.textDim
                }
            }
        }
        Grid {
            y: 28; columns: 7
            Repeater {
                model: root.cells
                Pressable {
                    id: cell
                    required property date modelData
                    readonly property string at: root.key(modelData)
                    readonly property bool isPicked: at === root.picked
                    readonly property bool isToday: at === root.key(root.today)
                    readonly property var events: root.byDay[at] || []
                    width: month.cw; height: month.ch; corner: 16
                    Accessible.name: modelData.toLocaleDateString(Qt.locale(), "d MMMM")
                    onClicked: root.pick(at)
                    Rectangle {
                        id: disc
                        anchors.horizontalCenter: parent.horizontalCenter; y: Math.max(0, (parent.height - height - 8) / 2)
                        width: 36; height: 36; radius: cell.isPicked ? 12 : 18
                        color: cell.isPicked ? Theme.primary : cell.isToday ? Theme.primaryContainer : "transparent"
                        Label { anchors.centerIn: parent; text: cell.modelData.getDate(); size: 16; strong: cell.isToday; color: cell.isPicked ? Theme.primaryInk : cell.isToday ? Theme.primaryContainerInk : cell.modelData.getMonth() === root.shown.getMonth() ? Theme.text : Theme.textDim; opacity: cell.modelData.getMonth() === root.shown.getMonth() || cell.isPicked ? 1 : 0.5 }
                    }
                    Row {
                        anchors { top: disc.bottom; topMargin: 2; horizontalCenter: parent.horizontalCenter }
                        spacing: 3
                        Repeater { model: Math.min(3, cell.events.length); Rectangle { width: 5; height: 5; radius: 2.5; color: Theme.tertiary } }
                    }
                }
            }
        }
        // Sideways: another month. It only takes the finger once it has moved, so taps still pick days.
        DragHandler { id: swipe; target: null; yAxis.enabled: false; property real far: 0; onActiveTranslationChanged: if (active) far = activeTranslation.x; onActiveChanged: if (active) far = 0; else if (Math.abs(far) > 60) root.turn(far < 0 ? 1 : -1) }
    }
    ListView {
        id: list
        visible: !root.editing
        x: root.wide ? month.width + 28 : 16
        y: root.wide ? 0 : month.height + 8
        width: parent.width - x - 16; height: parent.height - y
        clip: true; spacing: 2; bottomMargin: 100
        model: root.agenda
        header: Label { height: 44; width: list.width; verticalAlignment: Text.AlignVCenter; text: root.day(root.picked).toLocaleDateString(Qt.locale(), "dddd, d MMMM"); strong: true; color: Theme.primary }
        delegate: ListRow {
            required property var modelData
            required property int index
            width: list.width
            topLeftRadius: index === 0 ? 20 : 4; topRightRadius: topLeftRadius
            bottomLeftRadius: index === list.count - 1 ? 20 : 4; bottomRightRadius: bottomLeftRadius
            icon: "event"; title: modelData.title
            subtitle: (modelData.time ? root.hour(modelData.time) : "All day") + ({ day: " · every day", week: " · every week", month: " · every month", year: " · every year" }[modelData.repeat] || "")
            onClicked: root.edit(modelData.id)
        }
        Label { visible: list.count === 0; x: 2; y: 52; text: "Nothing planned"; color: Theme.textDim }
    }
    Pressable {
        visible: !root.editing
        anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
        width: 72; height: 72; corner: 24; pressedCorner: 36
        color: Theme.primary; ink: Theme.primaryInk
        Accessible.name: "New event"
        onClicked: root.create()
        MIcon { anchors.centerIn: parent; name: "add"; size: 32; color: Theme.primaryInk }
    }

    Flickable {
        visible: root.editing
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        contentHeight: form.height + 32
        component Steps: ListRow {
            id: steps
            signal step(int n)
            property bool works: true
            Row {
                visible: steps.works
                IconButton { icon: "remove"; Accessible.name: steps.title + " earlier"; onClicked: steps.step(-1) }
                IconButton { icon: "add"; Accessible.name: steps.title + " later"; onClicked: steps.step(1) }
            }
        }
        component Picks: Rectangle {
            id: picks
            property string what
            property string title
            property var options: []
            width: parent ? parent.width : 0; height: inner.height + 28; radius: 4; color: Theme.containerLow
            Column {
                id: inner
                x: 18; y: 14; width: parent.width - 36; spacing: 10
                Label { text: picks.title; size: 16 }
                Flow { width: parent.width; spacing: 8; Repeater { model: picks.options; Chip { required property var modelData; text: modelData[1]; selected: root.draft[picks.what] === modelData[0]; onClicked: root.change(picks.what, modelData[0]) } } }
            }
        }
        Column {
            id: form
            width: Math.min(parent.width, 640); spacing: 16
            anchors.horizontalCenter: parent.horizontalCenter
            TextBox { id: name; hint: "What is it?"; onAccepted: root.keep() }
            Section {
                Steps { icon: "event"; title: root.draft.date ? root.day(root.draft.date).toLocaleDateString(Qt.locale(), "ddd, d MMMM yyyy") : ""; onStep: n => root.moveDay(n) }
                ListRow { icon: "light_mode"; title: "All day"; onClicked: root.change("time", root.draft.time ? "" : "09:00"); MSwitch { checked: !root.draft.time; enabled: false } }
                Steps { visible: !!root.draft.time; icon: "schedule"; title: root.draft.time ? root.hour(root.draft.time) : ""; subtitle: "Steps of 15 minutes"; onStep: n => root.moveTime(n * 15) }
                Picks { what: "repeat"; title: "Repeat"; options: [["", "Never"], ["day", "Every day"], ["week", "Every week"], ["month", "Every month"], ["year", "Every year"]] }
                Picks { what: "remind"; title: "Remind me"; options: [[-1, "No"], [0, "At the time"], [10, "10 min before"], [60, "1 hour before"], [1440, "1 day before"]] }
            }
        }
    }
}
