import QtQuick
import M3
import "Calc.js" as Calc
Page {
    id: root
    title: "Calculator"
    property string expr: ""
    property bool done: false
    readonly property real preview: expr ? Calc.evaluate(expr) : NaN
    function press(k) {
        if (k === "C") expr = ""
        else if (k === "⌫") expr = done ? "" : expr.slice(0, -1)
        else if (k === "=") { if (expr) { const r = Calc.evaluate(expr); if (!isNaN(r)) expr = Calc.format(r); else { error.text = "Can't calculate that"; return } } done = true; return }
        else if (k === "( )") {
            const open = (expr.match(/\(/g) || []).length, close = (expr.match(/\)/g) || []).length
            expr += open > close && /[\d)%]$/.test(expr) ? ")" : "("
        } else {
            const op = /[+−×÷]/.test(k)
            if (op && /[+×÷−]$/.test(expr)) expr = expr.slice(0, -1)
            if (done && !op && k !== "%") expr = ""
            expr += k
        }
        done = false; error.text = ""
    }
    Column {
        anchors { left: parent.left; right: parent.right; bottom: keys.top; margins: 24; bottomMargin: 20 }
        spacing: 8
        Label { width: parent.width; horizontalAlignment: Text.AlignRight; text: root.expr || "0"; size: root.expr.length > 9 ? 40 : 64; elide: Text.ElideLeft; color: root.expr ? Theme.text : Theme.textDim }
        Label { id: error; width: parent.width; horizontalAlignment: Text.AlignRight; size: 16; color: Theme.error; visible: text !== "" }
        Label { width: parent.width; height: 34; horizontalAlignment: Text.AlignRight; size: 26; color: Theme.textDim; visible: error.text === ""; text: !root.done && !isNaN(root.preview) && /[+−×÷%(]/.test(root.expr) ? Calc.format(root.preview) : "" }
    }
    Grid {
        id: keys
        anchors { bottom: parent.bottom; bottomMargin: 20; horizontalCenter: parent.horizontalCenter }
        columns: 4; spacing: 8
        readonly property real cell: (root.width - 32 - 24) / 4
        Repeater {
            model: ["C", "( )", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".", "⌫", "="]
            Pressable {
                id: key
                required property string modelData
                readonly property bool op: /^[÷×−+]$/.test(modelData)
                readonly property bool util: ["C", "( )", "%"].includes(modelData)
                width: keys.cell; height: Math.min(keys.cell, 84)
                pressedCorner: 22
                color: modelData === "=" ? Theme.primary : modelData === "C" ? Theme.tertiaryContainer : op ? Theme.primaryContainer : util ? Theme.secondaryContainer : Theme.containerHigh
                ink: modelData === "=" ? Theme.primaryInk : modelData === "C" ? Theme.tertiaryContainerInk : op ? Theme.primaryContainerInk : util ? Theme.secondaryContainerInk : Theme.text
                Accessible.name: modelData
                onClicked: root.press(modelData)
                Label { anchors.centerIn: parent; visible: key.modelData !== "⌫"; text: key.modelData; size: 28; color: key.ink }
                MIcon { anchors.centerIn: parent; visible: key.modelData === "⌫"; name: "backspace"; color: key.ink }
            }
        }
    }
    focus: true
    Keys.onPressed: e => {
        const k = { "*": "×", "/": "÷", "-": "−", "\r": "=", "=": "=", "(": "(", ")": ")" }[e.text] || (/^[\d.+%]$/.test(e.text) ? e.text : e.key === Qt.Key_Backspace ? "⌫" : "")
        if (k) { press(k); e.accepted = true }
    }
}
