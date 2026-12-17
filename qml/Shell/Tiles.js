.pragma library
// Every quick settings tile, in the order offered. `needs` names the Backend property that must be true.
var all = [
    { key: "wifi", name: "Wi-Fi", icon: "wifi" }, { key: "mobile", name: "Mobile data", icon: "swap_vert" },
    { key: "bluetooth", name: "Bluetooth", icon: "bluetooth" }, { key: "dnd", name: "Do not disturb", icon: "do_not_disturb_on", setting: "dnd" },
    { key: "torch", name: "Flashlight", icon: "bolt" }, { key: "airplane", name: "Airplane mode", icon: "flight" },
    { key: "dark", name: "Dark theme", icon: "dark_mode", setting: "dark" }, { key: "themed", name: "Themed icons", icon: "palette", setting: "themedIcons" },
    { key: "rotate", name: "Auto-rotate", icon: "smartphone", setting: "autoRotate", needs: "rotates" }
]
