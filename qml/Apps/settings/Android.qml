import QtQuick
import M3
SettingsPage {
    id: root
    Component.onCompleted: Droid.refresh()
    readonly property var says: ({
        "": ["Looking", ""], preview: ["Only on the phone", "Waydroid runs on Linux"],
        kernel: ["This kernel can't run Android apps", "Waydroid needs the binder driver, which has to be built into the phone's kernel"],
        missing: ["Waydroid is not installed", "Install the waydroid package from your distribution, then come back"],
        init: ["Waydroid needs its Android system", "Run this once in the terminal. It downloads about 1 GB: sudo waydroid init"],
        sound: ["Sound is not running", "Waydroid needs PulseAudio, or PipeWire with its PulseAudio part (pipewire-pulse)"],
        stopped: ["Ready to start", "Takes a moment the first time"], running: ["Running", Droid.androidVersion] })[Droid.stage]
    Section {
        title: "Waydroid"
        ListRow { icon: "android"; title: root.says[0]; subtitle: root.says[1] }
        ListRow { visible: Droid.stage === "stopped"; icon: "play_arrow"; title: Droid.busy ? "Starting" : "Start"; available: !Droid.busy; onClicked: Droid.act("start") }
        ListRow { visible: Droid.stage === "running"; icon: "fullscreen"; title: "Open the Android screen"; onClicked: Droid.act("open") }
        ListRow { visible: Droid.stage === "running"; icon: "apps"; title: "Give each app its own window"; subtitle: "Restart Waydroid afterwards"; onClicked: Droid.setWindows(true) }
        ListRow { visible: Droid.stage === "running"; icon: "close"; title: "Stop"; subtitle: "Frees memory and battery"; onClicked: Droid.act("stop") }
    }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "Installed Android apps appear among your other apps." }
}
