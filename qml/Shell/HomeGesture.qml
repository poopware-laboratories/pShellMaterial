import QtQuick
// Vertical drags on the home screen: up opens the drawer, down the shade.
DragHandler {
    id: root
    required property var shell
    property bool down: false
    target: null
    xAxis.enabled: false
    // Steal from icons and the pager, but never from another gesture handler.
    grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.ApprovesTakeOverByAnything
    onActiveChanged: {
        if (active) down = activeTranslation.y > 0
        else if (down) shell.settleShade(shell.shadeProgress > 0.25)
        else shell.settleDrawer(shell.drawer > 0.18)
    }
    onActiveTranslationChanged: {
        if (!active) return
        if (down) shell.dragShade(activeTranslation.y / (shell.height * 0.5))
        else shell.dragDrawer(-activeTranslation.y / (shell.height * 0.6))
    }
}
