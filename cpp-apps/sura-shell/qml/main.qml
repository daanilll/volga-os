import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

QtObject {
    id: root

    function isRunning(name) {
        var low = name.toLowerCase();
        for (var i = 0; i < backend.openWindows.length; i++) {
            var t = String(backend.openWindows[i].title).toLowerCase();
            if (t.indexOf(low) >= 0) return true;
            if (low === "vterminal" && t.indexOf("terminal") >= 0) return true;
            if (low === "settings" && t.indexOf("settings") >= 0) return true;
            if (low === "files" && t.indexOf("files") >= 0) return true;
            if (low === "firefox" && t.indexOf("firefox") >= 0) return true;
        }
        return false;
    }

    property var desktopWin: Window {
        id: desktopWin
        title: "sura-desktop"
        width: Screen.width
        height: Screen.height
        x: 0
        y: 0
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint
        color: "transparent"

        Shortcut { sequence: "Meta"; onActivated: hubWin.visible = !hubWin.visible }

        property bool lassoActive: false
        property real lassoX: 0
        property real lassoY: 0
        property real lassoW: 0
        property real lassoH: 0

        // Wallpaper: Volga-inspired gradient with soft glows
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#07111F" }
                GradientStop { position: 0.55; color: "#0D2233" }
                GradientStop { position: 1.0; color: "#122B3A" }
            }
        }
        Rectangle {
            width: parent.width * 0.7; height: parent.height * 0.6
            x: -width * 0.2; y: -height * 0.15
            radius: width / 2
            color: "#1A00D4B4"
        }
        Rectangle {
            width: parent.width * 0.5; height: parent.height * 0.45
            x: parent.width * 0.55; y: parent.height * 0.4
            radius: width / 2
            color: "#12FF9F1C"
        }
        Rectangle {
            width: parent.width * 0.35; height: parent.height * 0.3
            x: parent.width * 0.1; y: parent.height * 0.65
            radius: width / 2
            color: "#0DFFFFFF"
        }

        // Desktop icons: vertical columns starting below the badge
        Repeater {
            model: backend.desktopIcons
            delegate: Item {
                id: deskIcon
                x: 16 + Math.floor(index / 6) * 104
                y: 76 + (index % 6) * 104
                width: 96
                height: 108

                Column {
                    anchors.centerIn: parent
                    spacing: 6
                    Image {
                        width: 48; height: 48
                        anchors.horizontalCenter: parent.horizontalCenter
                        source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : ""
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }
                    Text {
                        width: parent.width
                        text: model.label
                        color: "#F0F6FC"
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
                    hoverEnabled: true
                    onDoubleClicked: backend.launchCommand(model.path)
                    onClicked: (mouse) => {
                        if (mouse.button === Qt.RightButton) iconMenu.popup()
                    }
                    onReleased: {
                        deskIcon.x = Math.round(deskIcon.x / 8) * 8
                        deskIcon.y = Math.round(deskIcon.y / 8) * 8
                        if (deskIcon.y < 76) deskIcon.y = 76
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
        width: 236
        height: 44
        x: Screen.width - 252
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
                    color: "#F0F6FC"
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
                Rectangle {
                    width: 34; height: 24; radius: 8
                    color: "#131D2B"
                    border.color: "#00D4B4"; border.width: 1
                    Text {
                        anchors.centerIn: parent
                        text: backend.language === "ru" ? "RU" : "EN"
                        color: "#F0F6FC"
                        font.pixelSize: 11
                        font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: backend.language = (backend.language === "ru" ? "en" : "ru")
                    }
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
        width: 600
        height: 68
        x: (Screen.width - width) / 2
        y: Screen.height - 76
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"

        Shortcut { sequence: "Meta"; onActivated: hubWin.visible = !hubWin.visible }

        Timer {
            interval: 2000
            running: true
            repeat: true
            onTriggered: backend.refreshWindows()
        }

        Rectangle {
            anchors.fill: parent
            radius: 22
            color: "#BF0C131D"
            border.color: "#00D4B4"
            border.width: 1

            RowLayout {
                anchors.centerIn: parent
                spacing: 8

                Rectangle {
                    width: 72; height: 36; radius: 18
                    color: "#131D2B"
                    border.color: "#00D4B4"; border.width: 1
                    Text {
                        anchors.centerIn: parent
                        text: "Orbit"
                        color: "#F0F6FC"
                        font.pixelSize: 13
                        font.bold: true
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: hubWin.visible = !hubWin.visible
                    }
                }

                Repeater {
                    model: [
                        {"name":"Firefox","icon":"firefox","cmd":"/usr/bin/firefox"},
                        {"name":"VTerminal","icon":"vterminal","cmd":"/usr/bin/vterminal"},
                        {"name":"Settings","icon":"volga-settings","cmd":"/usr/bin/volga-settings"},
                        {"name":"Files","icon":"system-file-manager","cmd":"/usr/bin/nautilus"},
                        {"name":"Trash","icon":"user-trash","cmd":""}
                    ]
                    delegate: Item {
                        width: 36
                        height: 44
                        ToolTip.visible: mouseArea.containsMouse
                        ToolTip.text: modelData.name
                        ToolTip.delay: 350

                        Image {
                            id: dockIcon
                            width: 32; height: 32
                            anchors.top: parent.top
                            anchors.horizontalCenter: parent.horizontalCenter
                            source: backend.resolveIcon(modelData.icon).startsWith("/") ? "file://" + backend.resolveIcon(modelData.icon) : ""
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                        }
                        Rectangle {
                            width: 6; height: 6; radius: 3
                            color: "#FF9F1C"
                            anchors.bottom: parent.bottom
                            anchors.horizontalCenter: parent.horizontalCenter
                            visible: root.isRunning(modelData.name)
                        }
                        MouseArea {
                            id: mouseArea
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (modelData.cmd && modelData.cmd.length > 0) backend.launchCommand(modelData.cmd)
                            }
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
        width: 480
        height: 480
        x: (Screen.width - width) / 2
        y: (Screen.height - height) / 2
        visible: false
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"

        Rectangle {
            anchors.centerIn: parent
            width: 440
            height: 440
            radius: 220
            color: "#D00C131D"
            border.color: "#00D4B4"
            border.width: 1

            // Custom search field
            Rectangle {
                id: hubSearchBox
                width: 260
                height: 36
                anchors.horizontalCenter: parent.horizontalCenter
                y: 34
                radius: 18
                color: "#131D2B"
                border.color: "#00D4B4"
                border.width: 1

                TextInput {
                    id: hubSearch
                    anchors.fill: parent
                    anchors.margins: 8
                    color: "#F0F6FC"
                    font.pixelSize: 13
                    verticalAlignment: TextInput.AlignVCenter
                    onTextChanged: {
                        if (text.startsWith("=")) {
                            calcResult.text = backend.calculate(text)
                        } else {
                            calcResult.text = ""
                        }
                    }
                }
                Text {
                    visible: hubSearch.text.length === 0
                    anchors.left: parent.left
                    anchors.leftMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    text: backend.text("search")
                    color: "#9aa4b2"
                    font.pixelSize: 13
                }
            }

            Text {
                id: calcResult
                anchors.top: hubSearchBox.bottom
                anchors.topMargin: 6
                anchors.horizontalCenter: parent.horizontalCenter
                color: "#88ccff"
                text: ""
                font.pixelSize: 12
            }

            Repeater {
                model: backend.apps
                delegate: Item {
                    property real angle: (index / Math.max(1, backend.appCount())) * 2 * Math.PI - Math.PI / 2
                    property real radius: 186
                    x: (parent.width / 2) + radius * Math.cos(angle) - 24
                    y: (parent.height / 2) + radius * Math.sin(angle) - 24
                    width: 48
                    height: 64

                    Column {
                        anchors.centerIn: parent
                        spacing: 4
                        Image {
                            width: 36; height: 36
                            anchors.horizontalCenter: parent.horizontalCenter
                            source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : ""
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                        }
                        Text {
                            width: 76
                            text: backend.language === "ru" ? model.nameRu : model.nameEn
                            color: "#F0F6FC"
                            font.pixelSize: 10
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideRight
                            maximumLineCount: 1
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            backend.launchCommand(model.exec)
                            hubWin.visible = false
                        }
                    }
                }
            }
        }
    }
}
