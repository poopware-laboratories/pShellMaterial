import QtQuick
import QtQuick.Effects
import M3
import "Cutouts.js" as Cutouts

Item {
    id: root
    // --- state -----------------------------------------------------------
    property date now: new Date()
    property int activeWid: -1
    property int nextWid: 1
    property bool recentsOpen: false
    readonly property bool recentsShown: recents.progress > 0
    property real navDrag: 0
    property real drawer: 0
    readonly property real barHeight: Cutouts.layout(width, Theme.cfg, Theme.cfg.statusPad).height
    // Tablets and monitors get a taskbar; phones keep the pill, also when turned sideways.
    readonly property bool wide: Theme.cfg.desktop === "on" || Theme.cfg.desktop === "auto" && Math.min(width, height) >= 600
    readonly property bool floats: wide && Theme.cfg.windowMode !== "full"
    readonly property bool floatWindows: floats && (Theme.cfg.windowMode === "float" || width >= 1100)
    readonly property real navHeight: wide ? 52 : 24
    property real keyboardHeight: 0
    property real keyboardPush: 0          // how much of it apps must make room for
    readonly property bool keyboardMayCover: { if (settingUp) return false; const a = activeFrame ? Backend.app(activeFrame.appId) : null; return !a || !["terminal", "language"].includes(a.glyph) }
    readonly property bool settingUp: !Theme.cfg.setupDone        // the first-start steps, over everything but the lock and calls
    onSettingUpChanged: if (settingUp) { popup.shown = false; goHome() }
    readonly property Item keyboardGlass: locked || settingUp ? null : stage       // never what is behind the lock
    readonly property alias stage: stage
    // Calls and videos keep the screen on.
    readonly property bool keepAwake: callScreen.live || !locked && !!activeFrame && !!activeFrame.keepAwake
    onKeepAwakeChanged: Power.setInhibited(keepAwake)
    readonly property bool busy: callScreen.live || !!Media.now.playing || Object.keys(Backend.activities).length > 0
    onBusyChanged: Power.setBusy(busy)
    property bool callMinimised: callScreen.minimised
    readonly property alias callLength: callScreen.length
    property var pending: null             // what to do once unlocked
    readonly property var activeFrame: { windows.count; return activeWid >= 0 && !recentsShown ? frame(activeWid) : null }
    // Dark text on light apps, light text on dark ones.
    readonly property color barInk: activeFrame && activeFrame.floating ? Theme.text : inkOn(activeFrame ? activeFrame.topColor : Theme.surface)
    readonly property color navInk: inkOn(activeFrame ? activeFrame.bottomColor : Theme.surface)
    function inkOn(c) {
        if (!activeFrame || activeFrame.openness < 0.6) return shade.progress > 0.4 || drawer > 0.4 ? Theme.text : Theme.wallInk
        const light = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b > 0.45
        return light === !Theme.dark ? Theme.text : Theme.inverseOnSurface
    }
    readonly property bool barHidden: !!activeFrame && activeFrame.fullscreen && activeFrame.openness === 1
    property var noteGlyphs: []
    readonly property alias statusFits: statusBar.fits
    readonly property alias headsUpShown: headsUp.shown
    property var surfaces: ({})       // wid -> Wayland toplevel (compositor mode)
    property var pendingOrigin: null
    property alias popup: popup
    property alias notifications: notifications
    readonly property bool locked: lockScreen.locked
    readonly property alias windows: windows
    readonly property int windowCount: windows.count
    readonly property real shadeProgress: shade.progress
    readonly property alias shade: shade
    signal surfaceActivated(var surface)

    Timer { interval: 1000; running: Power.screenOn; triggeredOnStart: true; repeat: true; onTriggered: root.now = new Date() }
    ListModel { id: windows }
    ListModel { id: notifications }
    Connections {
        target: Backend
        function onNotified(n) {
            const note = { nid: n.nid, app: n.app, appId: n.appId, title: n.title, body: n.body, glyph: n.glyph, image: n.image,
                           time: n.time, urgency: n.urgency, openable: n.openable, actions: JSON.stringify(n.actions) }
            root.dropNote(n.nid)
            if (!n["transient"]) notifications.insert(0, note)
            root.countNotes()
            Power.feedback(n.sound || (n.appId === "clock" ? "alarm-clock-elapsed" : n.appId === "messages" ? "message-new-sms" : "message-new-instant"))
            if (Theme.cfg.headsUp && (!Theme.cfg.dnd || n.urgency === 2) && shade.progress === 0 && !lockScreen.locked) headsUp.show(note)
        }
        function onNotificationClosed(nid) { root.dropNote(nid) }
    }

    Connections {
        target: Power
        function onLockNow() { if (Lock.secure || Theme.cfg.lockOnStart) root.lock() }
        function onPowerMenu() { powerMenu.open() }
        function onVolumePressed() { if (callScreen.ringing) Power.endFeedback("phone-incoming-call") }
        function onChanged() { if (Power.screenOn && root.locked) Lock.startFinger() }
    }
    Connections {
        target: Tel
        function onSmsArrived(number, name, text) { Backend.notify("messages", name || number, text); }
        function onMissed(number, name) { Backend.notify("phone", "Missed call", name || number || "Unknown number") }
    }
    // --- lock and calls ---------------------------------------------------
    function lock() { popup.shown = false; folderView.close(); iconPicker.shown = false; settleShade(false); settleDrawer(false); surfaceActivated(null); lockScreen.lock() }
    function whenUnlocked(f) { if (!lockScreen.locked) return f(); pending = f; lockScreen.ask() }
    function unlocked() {
        if (Theme.fx && activeWid < 0) arrive.restart()
        const f = pending
        pending = null
        if (activeWid >= 0) surfaceActivated(surfaces[activeWid] || null); else forceActiveFocus()
        if (f) f()
    }
    function showCall() { callScreen.minimised = false }
    function closePowerMenu() { powerMenu.shown = false }
    function showPowerMenu() { powerMenu.open() }

    // --- notifications ---------------------------------------------------
    function dropNote(nid) {
        for (let i = 0; i < notifications.count; i++) if (notifications.get(i).nid === nid) { notifications.remove(i); break }
        if (headsUp.note && headsUp.note.nid === nid) headsUp.shown = false
        countNotes()
    }
    function hideHeadsUp() { headsUp.shown = false }
    function countNotes() {
        const v = []
        for (let i = 0; i < notifications.count; i++) if (!v.includes(notifications.get(i).glyph)) v.push(notifications.get(i).glyph)
        noteGlyphs = v
    }
    function dismissNote(nid) { Backend.notificationDismissed(nid); dropNote(nid) }
    function clearNotes() { while (notifications.count) dismissNote(notifications.get(0).nid) }
    function noteAction(note, key) { Backend.notificationAction(note.nid, key); dismissNote(note.nid); settleShade(false) }
    function openNote(note) {
        const nid = note.nid, app = Backend.app(note.appId)
        if (note.openable) Backend.notificationAction(nid, "default")
        if (app) open(app); else settleShade(false)
        dismissNote(nid)
    }

    // --- windows ---------------------------------------------------------
    function indexOf(wid) { for (let i = 0; i < windows.count; i++) if (windows.get(i).wid === wid) return i; return -1 }
    function frame(wid) { const i = indexOf(wid); return i < 0 ? null : frames.itemAt(i) }
    function openSettings(page) { Backend.set("settingsPage", page); openById("settings") }
    function openById(id) { open(Backend.app(id)) }
    function open(app, origin) {
        if (!app) return
        settleShade(false); settleDrawer(false); popup.shown = false; folderView.close()
        recentsOpen = false; recentsAnim.run(0)
        for (let i = 0; i < windows.count; i++)
            if (windows.get(i).appId === app.id) {
                if (origin) frames.itemAt(i).origin = origin
                return activate(windows.get(i).wid)
            }
        pendingOrigin = origin || null
        const source = Backend.launch(app.id)
        if (source) add(app.id, app.name, source)
    }
    function add(appId, title, source) {
        const wid = nextWid++
        windows.append({ wid, appId, title, source })
        if (pendingOrigin) frames.itemAt(windows.count - 1).origin = pendingOrigin
        pendingOrigin = null
        activate(wid)
        return wid
    }
    // Called by Compositor.qml for every new xdg-shell toplevel.
    function addSurface(surface) {
        const id = String(surface.appId || ""), appId = Backend.matchApp(id)
        for (let i = 0; i < windows.count; i++)
            if (windows.get(i).appId === appId && !surface.toplevel.parentToplevel && frames.itemAt(i).addTab(surface)) return activate(windows.get(i).wid)
        surfaces[nextWid] = surface
        return add(appId, surface.title || id || "App", "")
    }
    function minimise(wid) {
        const f = frame(wid)
        if (f) f.minimised = true
        if (activeWid !== wid) return
        activeWid = -1
        for (let i = windows.count - 1; i >= 0; i--) if (!frames.itemAt(i).minimised) return activate(windows.get(i).wid)
        surfaceActivated(null)
    }
    function taskClicked(app, origin) {
        if (activeFrame && activeFrame.appId === app.id) { if (floats) minimise(activeWid); else goHome() } else open(app, origin)
    }
    function activate(wid) {
        activeWid = wid
        if (frame(wid)) frame(wid).minimised = false
        // Keep most recent last, without disturbing order while recents is up.
        const i = indexOf(wid)
        if (i >= 0 && i !== windows.count - 1) windows.move(i, windows.count - 1, 1)
        surfaceActivated(surfaces[wid] || null)
    }
    function closeWindow(wid) { const f = frame(wid); if (f) f.requestClose() }
    function forget(wid) {
        const i = indexOf(wid)
        if (i < 0) return
        if (activeWid === wid) activeWid = -1
        windows.remove(i)
        delete surfaces[wid]
        if (recentsOpen && windows.count === 0) goHome()
    }
    function closeAll() {
        const ids = []
        for (let i = 0; i < windows.count; i++) ids.push(windows.get(i).wid)
        ids.forEach(closeWindow)
        goHome()
    }
    function goHome() {
        navDrag = 0; recentsOpen = false; recentsAnim.run(0)
        activeWid = -1
        if (floats) for (let i = 0; i < windows.count; i++) frames.itemAt(i).minimised = true
        settleDrawer(false); settleShade(false); folderView.close()
        surfaceActivated(null)
    }
    function openRecents() {
        if (recentsOpen) return
        const wid = activeWid >= 0 ? activeWid : windows.count ? windows.get(windows.count - 1).wid : -1
        settleDrawer(false)
        recents.startScale = activeWid >= 0 ? (1 - 0.45 * navDrag) / 0.7 : 0.85
        recentsOpen = true
        recents.showWid(wid)
        recentsAnim.run(1)
        if (activeWid >= 0) frame(activeWid).instant = true
        activeWid = -1
        navDrag = 0
    }
    function leaveRecents(wid) {
        recents.showWid(wid)
        recents.startScale = 1 / 0.7
        recentsOpen = false
        recentsAnim.landOn = wid
        recentsAnim.run(0)
    }
    function switchApp(step) {
        if (windows.count === 0) return
        // Walk the list without reordering so repeated swipes keep going back.
        const i = activeWid < 0 ? windows.count - 1 : indexOf(activeWid) + step
        if (i < 0 || i >= windows.count) return
        const wid = windows.get(i).wid
        if (activeWid >= 0) frame(activeWid).instant = true
        frame(wid).instant = true
        activeWid = wid
        surfaceActivated(surfaces[wid] || null)
    }
    function back() {
        if (settingUp) return setup.item && setup.item.back()
        if (popup.shown) popup.shown = false
        else if (folderView.shown) folderView.close()
        else if (iconPicker.shown) iconPicker.shown = false
        else if (shade.progress > 0) settleShade(false)
        else if (recentsOpen) goHome()
        else if (drawer > 0) settleDrawer(false)
        else if (activeWid >= 0 && !frame(activeWid).back()) goHome()
    }

    // --- gestures --------------------------------------------------------
    function finishUp(up) {
        if (recentsOpen) { if (up > 60) goHome(); return }
        if (activeWid >= 0) { if (up > 70) goHome(); else navBack.start() }
        else settleDrawer(drawer > 0.18)
    }
    NumberAnimation { id: navBack; target: root; property: "navDrag"; to: 0; duration: Theme.fast }

    function dragDrawer(p) { drawerAnim.stop(); drawer = Math.max(0, Math.min(1, p)) }
    function settleDrawer(open, focus) {
        drawerAnim.stop(); drawerAnim.to = open ? 1 : 0; drawerAnim.start()
        if (!open) drawerView.reset()
        else if (focus) drawerView.focusSearch()
    }
    NumberAnimation { id: drawerAnim; target: root; property: "drawer"; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized }

    function dragShade(p) { shadeAnim.stop(); shade.progress = Math.max(0, Math.min(1, p)) }
    function settleShade(open) { shadeAnim.stop(); shadeAnim.to = open ? 1 : 0; shadeAnim.start() }
    NumberAnimation { id: shadeAnim; target: shade; property: "progress"; duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized }

    NumberAnimation {
        id: recentsAnim
        property int landOn: -1
        target: recents; property: "progress"
        duration: Theme.medium
        easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized
        function run(v) { stop(); to = v; start() }
        onFinished: if (landOn >= 0) {
            const f = root.frame(landOn)
            if (f) { f.instant = true; root.activate(landOn) }
            landOn = -1
        }
    }

    function openFolder(app, r) { folderView.open(app, r) }
    function changeIcon(id) { iconPicker.open(id) }
    function iconMenu(app, cx, top) {
        if (app.folder) {
            popup.show(cx, top, [{ text: "Open", icon: "folder", run: () => folderView.open(app, Qt.rect(cx, top, 0, 0)) }, { text: "Take apart", icon: "apps", run: () => Backend.undoFolder(app.id) }])
            return
        }
        const has = (list, id) => list.some(a => a.id === id)
        const onHome = has(Backend.home, app.id), docked = has(Backend.dock, app.id), items = []
        items.push(onHome ? { text: "Remove from home", icon: "close", run: () => Backend.setPinned("home", app.id, false) }
                          : { text: "Add to home", icon: "home", run: () => Backend.setPinned("home", app.id, true) })
        if (docked || Backend.dock.length < 6)
            items.push({ text: docked ? "Remove from dock" : "Add to dock", icon: "apps", run: () => Backend.setPinned("dock", app.id, !docked) })
        items.push({ text: "Change icon", icon: "palette", run: () => iconPicker.open(app.id) })
        for (let i = 0; i < windows.count; i++)
            if (windows.get(i).appId === app.id) { const w = windows.get(i).wid; items.push({ text: "Close app", icon: "delete", run: () => closeWindow(w) }) }
        popup.show(cx, top, items)
    }

    // --- layers ----------------------------------------------------------
    Item {
    id: stage
    anchors.fill: parent
    visible: !lockScreen.covering && !(setup.item && setup.item.covering)         // nothing behind the lock screen or setup is drawn
    layer.enabled: Theme.fx && (shade.progress > 0 || powerMenu.visible)
    layer.effect: MultiEffect { blurEnabled: true; blurMax: 48; blur: Math.max(shade.progress, powerMenu.opacity); autoPaddingEnabled: false }
    Item {
    id: scene
    anchors.fill: parent
    // The frosted glass of the app drawer.
    layer.enabled: Theme.fx && root.drawer > 0
    layer.effect: MultiEffect { blurEnabled: true; blurMax: 64; blur: Math.min(1, root.drawer * 1.4); autoPaddingEnabled: false }
    Wallpaper {
        anchors.fill: parent; scale: Theme.lite ? 1 : 1 + 0.06 * root.drawer
        shaded: true
        reach: Theme.lite || root.wide ? 0 : 0.12; pan: home.pan
        id: wall
        layer.enabled: Theme.lite && settled || Theme.fx && root.recentsShown      // painted once when lite
        layer.effect: Theme.lite ? null : wallpaperBlur
        Component { id: wallpaperBlur; MultiEffect { blurEnabled: true; blurMax: 48; blur: recents.progress; autoPaddingEnabled: false } }
    }
    Home {
        id: home
        anchors.fill: parent
        shell: root
        enabled: root.activeWid < 0 && root.drawer < 0.5 && !root.recentsOpen && !lockScreen.locked
        opacity: root.recentsShown ? 1 - recents.progress : Theme.lite ? (root.drawer < 0.5 ? 1 : 0) : Math.max(0, 1 - root.drawer * 1.6)
        scale: (Theme.lite ? 1 : 1 - 0.06 * root.drawer) * arriving
        // Unlocking brings the home screen forward.
        property real arriving: 1
        NumberAnimation on arriving { id: arrive; running: false; from: 0.9; to: 1; duration: Theme.slow; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy }
        HomeGesture { shell: root }
    }
    Item {
        anchors.fill: parent      // own layer, so a raised window stays below the bars
        Repeater {
            id: frames
            model: windows
            WindowFrame { shell: root }
        }
    }
    Recents { id: recents; anchors.fill: parent; shell: root; enabled: root.recentsOpen }
    }
    Drawer { id: drawerView; anchors.fill: parent; shell: root; progress: root.drawer; visible: root.drawer > 0; enabled: root.drawer > 0.5 }
    }
    Rectangle {
        // A ripple from the bottom edge when the charger goes in.
        id: ripple
        property real spread: 0
        readonly property real reach: Math.hypot(root.width / 2, root.height) * 2
        visible: spread > 0 && spread < 1
        width: reach * spread; height: width; radius: width / 2
        x: (root.width - width) / 2; y: root.height - height / 2
        color: Theme.primary; opacity: 0.35 * (1 - spread)
        NumberAnimation on spread { id: rippling; running: false; from: 0; to: 1; duration: Theme.slow * 2.4; easing.type: Easing.OutCubic }
        Connections { target: Backend; property bool was: Backend.charging; function onSystemChanged() { if (Backend.charging && !was && Theme.fx) rippling.restart(); was = Backend.charging } }
    }
    StatusBar { id: statusBar; width: parent.width; cut: island.cut; now: root.now; notes: root.noteGlyphs; ink: lockScreen.locked ? (lockScreen.asking ? Theme.text : Theme.wallInk) : root.barInk; visible: !root.barHidden }
    MouseArea {
        // Pull down from the top edge, over anything.
        width: parent.width; height: root.barHeight
        preventStealing: true
        property real from: 0
        onPressed: e => from = e.y
        onPositionChanged: e => root.dragShade((e.y - from) / (root.height * 0.5))
        onReleased: root.settleShade(shade.progress > 0.2)
    }
    Shade { id: shade; anchors.fill: parent; shell: root }
    Repeater {
        // Back gesture from the screen edges.
        model: ["left", "right"]
        MouseArea {
            required property string modelData
            readonly property int way: modelData === "left" ? 1 : -1
            x: way > 0 ? 0 : root.width - width
            width: 14; y: 60; height: root.height - 120
            preventStealing: true
            enabled: ["both", modelData].includes(Theme.cfg.backEdge) && (root.activeWid >= 0 || root.drawer > 0.5)
            property real from: 0
            onPressed: e => from = e.x
            onReleased: e => { if ((e.x - from) * way > 50) root.back() }
        }
    }
    FolderView { id: folderView; shell: root }
    PopupMenu { id: popup }
    IconPicker { id: iconPicker }
    HeadsUp { id: headsUp; shell: root }
    Loader { id: setup; anchors.fill: parent; enabled: !lockScreen.locked; active: root.settingUp; source: active ? "../Setup/Setup.qml" : ""; onLoaded: item.shell = root; onStatusChanged: if (status === Loader.Error) Backend.set("setupDone", true) }
    LockScreen { id: lockScreen; shell: root; Component.onCompleted: if ((!Theme.cfg.lockOnStart || root.settingUp) && !Lock.secure) unlock() }
    StatusBar { width: parent.width; cut: island.cut; now: root.now; notes: []; ink: lockScreen.locked && !lockScreen.asking ? Theme.wallInk : Theme.text; visible: lockScreen.locked && lockScreen.y === 0 || root.settingUp && !root.locked }
    Loader { active: root.wide; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } visible: !lockScreen.locked && !root.barHidden && !root.settingUp; sourceComponent: Taskbar { shell: root } }
    NavBar { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } shell: root; ink: root.navInk; visible: !lockScreen.locked && !root.wide && !root.settingUp }
    CallScreen { id: callScreen; shell: root }
    Island { id: island; anchors.fill: parent; shell: root }
    VolumePanel {}
    PowerMenu { id: powerMenu; shell: root }
    CutoutShape {}
    Rectangle { anchors.fill: parent; z: 100; visible: !Power.screenOn; color: "black" }
    focus: true
    Keys.onEscapePressed: if (!locked) back()
    Keys.onBackPressed: if (!locked) back()
}
