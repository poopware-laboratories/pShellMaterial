import QtQuick
import QtQuick.VirtualKeyboard
import QtQuick.VirtualKeyboard.Styles
import M3
// Material keys for Qt's virtual keyboard. Keyboard.qml draws what is behind them.
KeyboardStyle {
    id: look
    readonly property var cfg: Theme.cfg
    readonly property bool clear: cfg.kbdBack !== "solid"
    readonly property color keyColor: !cfg.kbdBorders ? "transparent" : clear ? Theme.dark ? Qt.rgba(1, 1, 1, 0.09) : Theme.alpha(Theme.surfaceBright, 0.5) : Theme.dark ? Theme.containerHighest : Theme.surfaceBright
    readonly property color specialColor: clear ? Theme.dark ? Qt.rgba(1, 1, 1, 0.04) : Theme.alpha(Theme.secondaryContainer, 0.5) : Theme.secondaryContainer
    function px(v) { return Math.max(1, Math.round(v * scaleHint) || 1) }      // scaleHint is not a number before the first layout
    readonly property real gap: 5 * scaleHint

    keyboardDesignWidth: 412 * Theme.keyStretch
    keyboardDesignHeight: 226 * cfg.kbdHeight
    keyboardRelativeLeftMargin: 4 / 412
    keyboardRelativeRightMargin: 4 / 412
    keyboardRelativeTopMargin: 4 / keyboardDesignHeight
    keyboardRelativeBottomMargin: 2 / keyboardDesignHeight
    keyboardBackground: Item {}

    component Cap: KeyPanel {
        id: cap
        property string icon
        property string label
        property bool special: true
        property color fill: special ? look.specialColor : look.keyColor
        property color ink: special && !look.clear ? Theme.secondaryContainerInk : Theme.text
        property real round: 8 * look.scaleHint
        property real textSize: 22 * look.scaleHint
        Rectangle {
            anchors { fill: parent; leftMargin: look.gap / 2; rightMargin: look.gap / 2; topMargin: look.gap; bottomMargin: look.gap }
            radius: cap.control && cap.control.pressed ? Math.min(height / 2, cap.round * 1.8) : Math.min(height / 2, cap.round)
            color: cap.fill
            Behavior on radius { enabled: Theme.fx; NumberAnimation { duration: Theme.fast } }
            Rectangle { anchors.fill: parent; radius: parent.radius; color: cap.ink; opacity: cap.control && cap.control.pressed ? 0.16 : 0 }
            MIcon { anchors.centerIn: parent; visible: cap.icon !== ""; name: cap.icon; size: 21 * look.scaleHint; color: cap.ink }
            Text { anchors.centerIn: parent; visible: cap.icon === ""; text: cap.label; color: cap.ink; font { family: Theme.font; pixelSize: Math.max(1, Math.round(cap.textSize)) } }
        }
    }
    keyPanel: Cap {
        id: letter
        special: control && control.functionKey
        label: !control ? "" : control.uppercased ? control.displayText.toUpperCase() : control.displayText
        textSize: (label.length > 2 ? 15 : 22) * look.scaleHint
        // Holding a letter of the top row types its digit, which shows in the corner.
        readonly property string digit: {
            const key = control, row = key ? key.parent : null, rows = row ? row.parent : null
            if (!rows || rows.inputMode === undefined || key.functionKey || key.text.length !== 1 || key.text.toLowerCase() === key.text.toUpperCase() || rows.children[0] !== row) return ""
            const at = Array.from(row.children).filter(k => k.text !== undefined && k.functionKey === false).indexOf(key)
            return at >= 0 && at < 10 ? "1234567890"[at] : ""
        }
        function addDigit() {
            if (!digit) return
            const all = Array.from(control.alternativeKeys || [])
            if (all.includes(digit)) return
            const i = all.indexOf(control.text)
            control.alternativeKeys = i < 0 ? [control.text, digit, ...all] : [...all.slice(0, i + 1), digit, ...all.slice(i + 1)]
        }
        onDigitChanged: addDigit()
        Component.onCompleted: addDigit()
        Text {
            anchors { right: parent.right; top: parent.top; rightMargin: 7 * look.scaleHint; topMargin: 6 * look.scaleHint }
            visible: letter.digit !== "" || !!letter.control && letter.control.smallTextVisible
            text: letter.digit || (letter.control ? letter.control.smallText : "")
            color: Theme.textDim
            font { family: Theme.font; pixelSize: look.px(10) }
        }
    }
    backspaceKeyPanel: Cap { icon: "backspace" }
    languageKeyPanel: Cap { icon: "language"; special: false; fill: "transparent" }
    hideKeyPanel: Cap { icon: "keyboard_hide"; special: false; fill: "transparent" }
    handwritingKeyPanel: Cap { icon: "draw" }
    symbolKeyPanel: Cap { label: control ? control.displayText : ""; textSize: 15 * look.scaleHint; round: 99 }
    modeKeyPanel: Cap { label: control ? control.displayText : ""; textSize: 15 * look.scaleHint; fill: control && control.mode ? Theme.primary : look.specialColor }
    shiftKeyPanel: Cap {
        readonly property bool caps: InputContext.capsLockActive
        readonly property bool on: caps || InputContext.shiftActive
        icon: caps ? "keyboard_capslock" : "shift"
        fill: on ? Theme.primary : look.specialColor
        ink: on ? Theme.primaryInk : Theme.secondaryContainerInk
    }
    spaceKeyPanel: Cap { special: false; label: Qt.locale(InputContext.locale).nativeLanguageName; ink: Theme.textDim; textSize: 13 * look.scaleHint; round: 99 }
    enterKeyPanel: Cap {
        round: 99
        fill: Theme.primary; ink: Theme.primaryInk
        icon: !control ? "" : ({ [EnterKeyAction.Search]: "search", [EnterKeyAction.Send]: "send", [EnterKeyAction.Go]: "arrow_forward", [EnterKeyAction.Next]: "arrow_forward", [EnterKeyAction.Done]: "check" })[control.actionId] || "keyboard_return"
    }

    characterPreviewMargin: cfg.kbdPopup ? 4 * scaleHint : 0
    characterPreviewDelegate: Item {
        id: bubble
        property string text
        property string flickLeft
        property string flickTop
        property string flickRight
        property string flickBottom
        Rectangle {
            anchors { fill: parent; margins: 2 }
            visible: look.cfg.kbdPopup
            radius: Math.min(width, height) / 2
            color: Theme.primaryContainer
            Text { anchors.centerIn: parent; text: bubble.text; color: Theme.primaryContainerInk; font { family: Theme.font; pixelSize: look.px(28) } }
        }
    }
    alternateKeysListItemWidth: 38 * scaleHint
    alternateKeysListItemHeight: 50 * scaleHint
    alternateKeysListDelegate: Item {
        id: alt
        required property var model
        readonly property bool current: ListView.isCurrentItem
        width: look.alternateKeysListItemWidth; height: look.alternateKeysListItemHeight
        Text { anchors.centerIn: parent; text: alt.model.text; color: alt.current ? Theme.primaryInk : Theme.text; font { family: Theme.font; pixelSize: look.px(22) } }
    }
    alternateKeysListHighlight: Rectangle { color: Theme.primary; radius: 19 * look.scaleHint }
    alternateKeysListBackground: Item { Rectangle { anchors { fill: parent; margins: -6 * look.scaleHint } radius: 25 * look.scaleHint; color: Theme.containerHighest } }

    selectionListHeight: 40 * scaleHint
    selectionListDelegate: SelectionListItem {
        id: word
        width: Math.max(72 * look.scaleHint, guess.width + 32 * look.scaleHint)
        Text {
            id: guess
            anchors.centerIn: parent
            text: display
            color: Theme.text
            font { family: Theme.font; pixelSize: look.px(16); weight: word.ListView.isCurrentItem ? Font.DemiBold : Font.Normal }
        }
    }
    selectionListBackground: Item {}

    popupListDelegate: SelectionListItem {
        width: line.width + 32; height: 46 * look.scaleHint
        Text { id: line; x: 16; anchors.verticalCenter: parent.verticalCenter; text: display; color: Theme.text; font { family: Theme.font; pixelSize: look.px(16) } }
    }
    popupListBackground: Rectangle { color: Theme.containerHighest; radius: 16 }
    popupListHighlight: Rectangle { color: Theme.secondaryContainer; radius: 16 }
    languagePopupListEnabled: true
    languageListDelegate: SelectionListItem {
        id: lang
        width: 220 * look.scaleHint; height: 46 * look.scaleHint
        Text { x: 20; anchors.verticalCenter: parent.verticalCenter; text: languageNameFormatter.elidedText; color: Theme.text; font { family: Theme.font; pixelSize: look.px(16) } }
        TextMetrics { id: languageNameFormatter; font { family: Theme.font; pixelSize: look.px(16) } elide: Text.ElideRight; elideWidth: 190 * look.scaleHint; text: displayName }
    }
    languageListBackground: Rectangle { color: Theme.containerHighest; radius: 20 }
    languageListHighlight: Rectangle { color: Theme.secondaryContainer; radius: 20 }
    navigationHighlight: Rectangle { color: "transparent"; border { color: Theme.primary; width: 3 } radius: 12 }
    selectionHandle: Rectangle { width: 22; height: 22; radius: 11; color: Theme.primary }
}
