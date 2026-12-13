import QtQuick
import M3
import "../../Shell"
import "../../Shell/Cutouts.js" as Cutouts
SettingsPage {
    id: root
    function mm(v) { return v.toFixed(v % 1 ? 1 : 0) }
    Section {
        Rectangle {
            // Drawn at full size, so it matches the real bar above it.
            width: parent.width; height: bar.height + 34; clip: true
            color: Theme.container
            Item {
                width: root.width + 32; height: parent.height; x: -16
                StatusBar { id: bar; width: parent.width; now: new Date(); notes: ["chat", "mail"] }
                CutoutShape { solid: true }
            }
            Label { anchors { bottom: parent.bottom; bottomMargin: 8; horizontalCenter: parent.horizontalCenter } text: "Preview"; size: 12; color: Theme.textDim }
        }
    }
    Section {
        title: "Camera cutout"
        Rectangle {
            width: parent.width; height: flow.height + 28; color: Theme.containerLow
            Flow {
                id: flow
                x: 18; y: 14; width: parent.width - 36; spacing: 8
                Repeater {
                    model: Cutouts.presets
                    Chip { required property var modelData; text: modelData.name; selected: Cutouts.matches(modelData, Theme.cfg); onClicked: Backend.setAll(modelData.cut) }
                }
            }
        }
        SliderRow { visible: Theme.cfg.cutout !== "none"; key: "cutX"; title: "Position across"; from: 0; to: 1; step: 0.0025; live: true; format: v => (v * 100).toFixed(1) + "%" }
        SliderRow { visible: Theme.cfg.cutout !== "none"; key: "cutY"; title: "Distance from top"; from: 0; to: 60; step: 0.5; live: true; format: root.mm }
        SliderRow { visible: Theme.cfg.cutout !== "none"; key: "cutW"; title: "Width"; from: 8; to: 300; step: 1; live: true }
        SliderRow { visible: Theme.cfg.cutout !== "none"; key: "cutH"; title: "Height"; from: 8; to: 80; step: 1; live: true }
        ToggleRow { visible: Theme.cfg.cutout !== "none"; key: "cutOutline"; icon: "photo_camera"; title: "Outline the cutout"; subtitle: "Move it until the line surrounds your camera" }
        SliderRow { key: "statusPad"; title: "Space at the corners"; from: 4; to: 60; step: 1; live: true }
    }
    Section { title: "Camera island"; ToggleRow { key: "island"; icon: "music_note"; title: "Show activity around the camera"; subtitle: "Calls, timers, music and charging. Tap it to open." } }
    Section {
        title: "Clock"
        ChoiceRow { key: "clockPos"; title: "Position"; options: [["left", "Left"], ["center", "Centre"], ["right", "Right"]]; subtitle: Theme.cfg.clockPos === "center" && Theme.cfg.cutout !== "none" ? "Goes left when the cutout is in the way" : "" }
        ToggleRow { key: "clock24"; icon: "schedule"; title: "24-hour clock" }
        ToggleRow { key: "clockSeconds"; icon: "schedule"; title: "Show seconds" }
    }
    Section {
        title: "Icons"
        ChoiceRow { key: "batteryStyle"; title: "Battery"; subtitle: "Green while charging, yellow under 30%, red under 15%"; options: [["pill", "With number"], ["icon", "Plain"], ["percent", "Percent"]] }
        ToggleRow { key: "showMobile"; icon: "signal_cellular_4_bar"; title: "Mobile signal" }
        ToggleRow { key: "showSpeed"; icon: "swap_vert"; title: "Network speed"; subtitle: "When there is room" }
        ToggleRow { key: "showNotifIcons"; icon: "notifications"; title: "Notification icons" }
    }
}
