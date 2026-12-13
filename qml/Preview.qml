import QtQuick
import QtQuick.Window
import "Shell"
Window {
    width: PreviewSize[0]; height: PreviewSize[1]
    visible: true
    title: Backend.brandName
    color: "black"
    Shell { id: shell; objectName: "shell"; anchors.fill: parent }
    Loader { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } source: "Keyboard.qml"; z: 10; onLoaded: { item.shell = shell; item.navHeight = shell.navHeight; shell.keyboardHeight = Qt.binding(() => item.height); shell.keyboardPush = Qt.binding(() => item.push ? item.height : 0) } }
}
