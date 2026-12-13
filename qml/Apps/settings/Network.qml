import QtQuick
import M3
import "parts"
SettingsPage {
    id: root
    component HardwareRow: ListRow {
        property string key
        readonly property var st: Backend.toggles[key]
        available: st.available
        onClicked: Backend.setToggle(key, !st.on)
        MSwitch { checked: parent.parent.st.on; enabled: parent.parent.st.available; onToggled: on => Backend.setToggle(parent.parent.key, on) }
    }
    Loader { width: parent.width; active: Backend.toggles.wifi.available; visible: active; sourceComponent: Networks {} }
    Section { visible: !Backend.toggles.wifi.available; HardwareRow { key: "wifi"; icon: "wifi"; title: "Wi-Fi"; subtitle: "Not available" } }
    Section {
        HardwareRow { key: "mobile"; icon: "swap_vert"; title: "Mobile data"; subtitle: !st.available ? "No modem" : Backend.mobile.note || Backend.mobile.operator }
        HardwareRow { key: "bluetooth"; icon: "bluetooth"; title: "Bluetooth"; subtitle: st.available ? "" : "Not available" }
        HardwareRow { key: "airplane"; icon: "flight"; title: "Airplane mode"; subtitle: st.available ? "" : "Not available" }
    }
    Section {
        title: "Mobile network"
        visible: Backend.mobile.present
        ListRow { title: "Operator"; subtitle: Backend.mobile.operator || Backend.mobile.note || "Unknown" }
        ListRow { title: "Signal"; subtitle: Backend.mobile.note || [Backend.mobile.tech, Backend.mobile.quality + "%"].filter(x => x).join(" · ") }
    }
    Section {
        title: "Mobile data this month"
        visible: Backend.mobile.present
        ListRow { title: Backend.usage.total; subtitle: Backend.usage.rx + " received · " + Backend.usage.tx + " sent" }
    }
    Section { ToggleRow { key: "showSpeed"; icon: "bolt"; title: "Show speed in the status bar" } }
}
