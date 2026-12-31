import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

QtObject {
    id: root

    property var desktopWin: Window {
        id: desktopWin
        title: "sura-desktop"
        width: Screen.width
        height: Screen.height
        x: 0
        y: 0
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint
        color: "#0f1320"

        Shortcut { sequence: "Meta"; onActivated: hubWin.visible = !hubWin.visible }

        property bool lassoActive: false
        property real lassoX: 0
        property real lassoY: 0
        property real lassoW: 0
        property real lassoH: 0

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#0a0f1a" }
                GradientStop { position: 1.0; color: "#1a2332" }
            }
        }

        // Desktop icons grid
        Repeater {
            model: backend.desktopIcons
            delegate: Item {
                id: deskIcon
                x: 24 + (index % 5) * 108
                y: 24 + Math.floor(index / 5) * 120
                width: 96
                height: 108

                Column {
                    anchors.centerIn: parent
                    spacing: 6
                    Image {
                        width: 52; height: 52
                        anchors.horizontalCenter: parent.horizontalCenter
                        source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : ""
                        fillMode: Image.PreserveAspectFit
                    }
                    Text {
                        width: parent.width
                        text: model.label
                        color: "white"
                        font.pixelSize: 12
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    drag.target: deskIcon
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onDoubleClicked: backend.launchCommand(model.path)
                    onClicked: (mouse) => {
                        if (mouse.button === Qt.RightButton) iconMenu.popup()
                    }
                    onReleased: {
                        deskIcon.x = Math.round(deskIcon.x / 80) * 80
                        deskIcon.y = Math.round(deskIcon.y / 80) * 80
                        if (deskIcon.y < 16) deskIcon.y = 16
                    }
                }

                Menu {
                    id: iconMenu
                    MenuItem { text: backend.text("open"); onTriggered: backend.launchCommand(model.path) }
                    MenuItem { text: backend.text("properties") }
                    MenuItem { text: backend.text("rename") }
                    MenuItem { text: backend.text("delete") }
                }
            }
        }

        // Lasso
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            propagateComposedEvents: true
            onPressed: (mouse) => {
                // only start lasso on empty area; allow icons to handle their own drags
                desktopWin.lassoActive = true
                desktopWin.lassoX = mouse.x
                desktopWin.lassoY = mouse.y
                desktopWin.lassoW = 0
                desktopWin.lassoH = 0
            }
            onPositionChanged: (mouse) => {
                if (desktopWin.lassoActive) {
                    desktopWin.lassoW = mouse.x - desktopWin.lassoX
                    desktopWin.lassoH = mouse.y - desktopWin.lassoY
                }
            }
            onReleased: desktopWin.lassoActive = false
        }

        Rectangle {
            visible: desktopWin.lassoActive
            x: desktopWin.lassoW >= 0 ? desktopWin.lassoX : desktopWin.lassoX + desktopWin.lassoW
            y: desktopWin.lassoH >= 0 ? desktopWin.lassoY : desktopWin.lassoY + desktopWin.lassoH
            width: Math.abs(desktopWin.lassoW)
            height: Math.abs(desktopWin.lassoH)
            color: "#3300D4B4"
            border.color: "#00D4B4"
            border.width: 1
        }

        // Empty desktop context menu
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.RightButton
            onClicked: (mouse) => desktopMenu.popup()
        }
        Menu {
            id: desktopMenu
            MenuItem { text: backend.text("create_file"); onTriggered: backend.launchCommand("touch ~/Desktop/newfile.txt") }
            MenuItem { text: backend.text("arrange"); onTriggered: backend.refreshDesktop() }
            MenuItem { text: backend.text("refresh"); onTriggered: backend.refreshDesktop() }
            MenuItem { text: backend.text("terminal"); onTriggered: backend.launchCommand("/usr/bin/vterminal") }
            MenuItem { text: backend.text("wallpaper") }
        }
    }

    // Top-left glass badge
    property var badgeWin: Window {
        id: badgeWin
        title: "sura-badge"
        width: 210
        height: 36
        x: 16
        y: 16
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"
        Rectangle {
            anchors.fill: parent
            radius: 10
            color: "#BF0C131D"
            border.color: "#00D4B4"
            border.width: 1
            Text {
                anchors.centerIn: parent
                text: "VolgaOS \u00B7 Sura UI"
                color: "#00D4B4"
                font.pixelSize: 13
                font.bold: true
            }
        }
    }

    // Top-right glass status island
    property var statusWin: Window {
        id: statusWin
        title: "sura-status"
        width: 204
        height: 44
        x: Screen.width - 220
        y: 16
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"
        Rectangle {
            anchors.fill: parent
            radius: 12
            color: "#BF0C131D"
            border.color: "#00D4B4"
            border.width: 1

            RowLayout {
                anchors.fill: parent
                anchors.margins: 8
                spacing: 6

                Text {
                    id: clockText
                    color: "white"
                    font.pixelSize: 16
                    font.bold: true
                    text: Qt.formatDateTime(new Date(), "hh:mm")
                }
                Text {
                    id: dateText
                    color: "#9aa4b2"
                    font.pixelSize: 10
                    text: Qt.formatDateTime(new Date(), "dd.MM")
                }
                Item { Layout.fillWidth: true }
                Text { text: "\uD83D\uDCF6"; color: "#00D4B4"; font.pixelSize: 14 }
                Text { text: "\uD83D\uDD0A"; color: "#00D4B4"; font.pixelSize: 14 }
                Text { text: "\uD83D\uDD0B"; color: "#FF9F1C"; font.pixelSize: 14 }
                Button {
                    text: backend.language === "ru" ? "RU" : "EN"
                    flat: true
                    onClicked: backend.language = (backend.language === "ru" ? "en" : "ru")
                }
            }
            Timer {
                interval: 1000
                running: true
                repeat: true
                onTriggered: {
                    clockText.text = Qt.formatDateTime(new Date(), "hh:mm")
                    dateText.text = Qt.formatDateTime(new Date(), "dd.MM")
                }
            }
        }
    }

    // Floating dock
    property var dockWin: Window {
        id: dockWin
        title: "sura-dock"
        width: 560
        height: 68
        x: (Screen.width - width) / 2
        y: Screen.height - 76
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"

        Shortcut { sequence: "Meta"; onActivated: hubWin.visible = !hubWin.visible }

        Rectangle {
            anchors.fill: parent
            radius: 22
            color: "#BF0C131D"
            border.color: "#00D4B4"
            border.width: 1

            RowLayout {
                anchors.centerIn: parent
                spacing: 10

                Button {
                    text: "Orbit"
                    highlighted: true
                    onClicked: hubWin.visible = !hubWin.visible
                }

                Repeater {
                    model: [
                        {"name":"Firefox","icon":"firefox","cmd":"/usr/bin/firefox"},
                        {"name":"VTerminal","icon":"vterminal","cmd":"/usr/bin/vterminal"},
                        {"name":"Settings","icon":"volga-settings","cmd":"/usr/bin/volga-settings"},
                        {"name":"Files","icon":"system-file-manager","cmd":"/usr/bin/nautilus"},
                        {"name":"Trash","icon":"user-trash","cmd":""}
                    ]
                    delegate: ToolButton {
                        icon.source: backend.resolveIcon(modelData.icon).startsWith("/") ? "file://" + backend.resolveIcon(modelData.icon) : ""
                        text: modelData.name
                        onClicked: {
                            if (modelData.cmd && modelData.cmd.length > 0) backend.launchCommand(modelData.cmd)
                        }
                    }
                }
            }
        }
    }

    // Radial hub
    property var hubWin: Window {
        id: hubWin
        title: "sura-hub"
        width: 520
        height: 520
        x: (Screen.width - width) / 2
        y: (Screen.height - height) / 2
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"

        Rectangle {
            anchors.fill: parent
            radius: 260
            color: "#D00C131D"
            border.color: "#00D4B4"
            border.width: 1

            TextField {
                id: hubSearch
                width: 260
                height: 36
                anchors.centerIn: parent
                placeholderText: backend.text("search")
                onTextChanged: {
                    if (text.startsWith("=")) {
                        calcResult.text = backend.calculate(text)
                    } else {
                        calcResult.text = ""
                    }
                }
            }

            Text {
                id: calcResult
                anchors.top: hubSearch.bottom
                anchors.topMargin: 8
                anchors.horizontalCenter: parent.horizontalCenter
                color: "#88ccff"
                text: ""
            }

            Repeater {
                model: backend.apps
                delegate: Item {
                    property real angle: (index / Math.max(1, backend.appCount())) * 2 * Math.PI - Math.PI / 2
                    property real radius: 190
                    x: hubWin.width / 2 + radius * Math.cos(angle) - 24
                    y: hubWin.height / 2 + radius * Math.sin(angle) - 24
                    width: 48
                    height: 64

                    Column {
                        anchors.centerIn: parent
                        spacing: 4
                        Image {
                            width: 40; height: 40
                            anchors.horizontalCenter: parent.horizontalCenter
                            source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : ""
                            fillMode: Image.PreserveAspectFit
                        }
                        Text {
                            width: 80
                            text: backend.language === "ru" ? model.nameRu : model.nameEn
                            color: "white"
                            font.pixelSize: 10
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            backend.launchCommand(model.exec)
                            hubWin.visible = false
                        }
                    }
                }
            }
        }
    }

    // Keyboard shortcut Super to open hub
    // (handled by window shortcuts not available; skip)
}
