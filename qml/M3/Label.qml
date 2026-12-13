import QtQuick
Text {
    textFormat: Text.PlainText      // names and messages from outside must never act as markup
    property real size: 14
    property bool strong: false
    color: Theme.text
    font.family: Theme.font
    font.pixelSize: size * Theme.cfg.fontScale
    font.weight: strong ? Font.Medium : Font.Normal
    elide: Text.ElideRight
    verticalAlignment: Text.AlignVCenter
}
