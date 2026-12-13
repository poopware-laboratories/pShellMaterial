import QtQuick
import M3
import "../../Shell"
SettingsPage {
    TextBox { hint: "Tap here to try the keyboard" }
    Section {
        title: "Background"
        ChoiceRow { key: "kbdBack"; options: [["glass", "Glass"], ["picture", "Picture"], ["solid", "Solid"]]; subtitle: "Glass shows the app behind the keys" }
        ToggleRow { visible: Theme.cfg.kbdBack === "glass"; key: "kbdOver"; icon: "smartphone"; title: "Let apps continue behind it"; subtitle: "Off always makes apps shorter. Terminals and browsers always do, so the prompt and address bar stay in reach." }
        SliderRow { visible: Theme.cfg.kbdBack !== "solid"; key: "kbdOpacity"; title: "Tint"; from: 0.1; to: 1; step: 0.05; live: true; format: v => Math.round(v * 100) + "%" }
    }
    PictureStrip { visible: Theme.cfg.kbdBack === "picture"; onPicked: url => Backend.set("kbdPicture", String(url)) }
    Section { ToggleRow { key: "kbdAuto"; icon: "keyboard"; title: "Hide with a real keyboard"; subtitle: "When one is plugged in or paired" } }
    Section {
        title: "Keys"
        SliderRow { key: "kbdHeight"; title: "Height"; from: 0.8; to: 1.3; step: 0.05; format: v => Math.round(v * 100) + "%" }
        ToggleRow { key: "kbdBorders"; icon: "keyboard"; title: "Key borders" }
        ToggleRow { key: "kbdPopup"; icon: "chat"; title: "Enlarge letters while typing" }
        ToggleRow { key: "kbdHaptics"; icon: "vibration"; title: "Vibrate on every key" }
    }
}
