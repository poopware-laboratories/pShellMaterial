import QtQuick
import M3
SettingsPage {
    Section {
        title: "Firefox"
        visible: Backend.firefoxLayout !== ""
        ListRow { icon: "language"; title: Backend.firefoxLayout === "phone" ? "Phone layout is on" : "Firefox still uses its desktop layout"; subtitle: Backend.firefoxLayout === "phone" ? "From mobile-config-firefox" : "Install firefox-esr-mobile-config (Debian) or mobile-config-firefox (postmarketOS) for the address bar at the bottom" }
    }
    Section {
        title: "Brightness"
        Rectangle {
            width: parent.width; height: 76; color: Theme.containerLow
            MSlider { x: 18; y: 14; width: parent.width - 36; icon: "light_mode"; available: Backend.brightness >= 0; value: Math.max(0, Backend.brightness); onMoved: v => Backend.setBrightness(v) }
        }
        SliderRow { key: "screenTimeout"; title: "Turn the screen off after"; from: 0; to: 600; step: 15; format: v => v === 0 ? "Never" : v < 60 ? v + " seconds" : (v / 60).toFixed(v % 60 ? 2 : 0).replace(/0$/, "") + " minutes" }
        ChoiceRow { visible: Power.canSleep; key: "sleepAfter"; title: "Sleep after the screen turns off"; subtitle: "Saves the most battery. Wi-Fi is off while asleep. Calls, music and timers keep it awake."; options: [[0, "Never"], [30, "30 s"], [60, "1 min"], [300, "5 min"], [900, "15 min"]] }
        ToggleRow { visible: Power.canSleep; key: "powerSleeps"; icon: "power_settings_new"; title: "Sleep with the power button"; subtitle: "Otherwise it only turns the screen off" }
        ToggleRow { key: "tapToWake"; icon: "smartphone"; title: "Touch to wake"; subtitle: "If the panel still senses touch while dark" }
        ToggleRow { key: "dark"; icon: "dark_mode"; title: "Dark theme" }
    }
    Section {
        title: "Text and motion"
        SliderRow { key: "fontScale"; title: "Text size"; from: 0.8; to: 1.5; step: 0.05; format: v => Math.round(v * 100) + "%" }
        ChoiceRow { key: "effects"; title: "Expressive effects"; subtitle: "Springs, blur and changing shapes. Automatic turns them on when the graphics chip works; here that is " + (Backend.gpu || "this computer's own") + "."; options: [["auto", "Automatic"], ["full", "Always"], ["reduced", "Off"]] }
        ChoiceRow { key: "animScale"; title: "Animations"; options: [[0, "Off"], [0.5, "Fast"], [1, "Normal"], [1.5, "Slow"]] }
    }
}
