import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts

QtObject {
    id: desktopRoot
    property var desktopWin: Window {
        id: desktopWin
    title: "sura-desktop"
    width: Screen.width
    height: Screen.height
    x: 0
    y: 0
    visible: true
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint
    color: "#0f1320"

    property string language: backend.language
    property bool lassoActive: false
    property real lassoX: 0
    property real lassoY: 0
    property real lassoW: 0
    property real lassoH: 0

    Image {
        id: desktopBg
        anchors.fill: parent
        source: "file:///usr/share/backgrounds/volga.jpg"
        fillMode: Image.PreserveAspectCrop
        onStatusChanged: if (status !== Image.Ready) source = ""
    }

    Rectangle {
        anchors.fill: parent
        color: "#101525"
        opacity: 0.35
        visible: desktopBg.status !== Image.Ready
    }

    // Desktop icons
    Repeater {
        model: backend.desktopIcons
        delegate: Item {
            id: deskIcon
            x: 40 + (index % 6) * 100
            y: 60 + Math.floor(index / 6) * 110
            width: 84
            height: 96

            Column {
                anchors.centerIn: parent
                spacing: 4
                Image {
                    width: 48; height: 48
                    anchors.horizontalCenter: parent.horizontalCenter
                    source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : model.icon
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
                drag.minimumY: 40
                drag.maximumY: desktopWin.height - 120
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: (mouse) => {
                    if (mouse.button === Qt.RightButton) {
                        iconMenu.popup()
                    }
                }
                onReleased: {
                    deskIcon.x = Math.round(deskIcon.x / 80) * 80
                    deskIcon.y = Math.round(deskIcon.y / 80) * 80
                    if (deskIcon.y < 40) deskIcon.y = 40
                }
                onDoubleClicked: backend.launchCommand(model.path)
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

    // Lasso selection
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
        color: "#3366cc33"
        border.color: "#66aaff"
        border.width: 1
    }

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

// Top panel
property var panelWin: Window {
    id: panelWin
    title: "sura-panel"
    width: Screen.width
    height: 32
    x: 0
    y: 0
    visible: true
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    color: "#1b2030"

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 8
        anchors.rightMargin: 8
        spacing: 10

        Button {
            text: backend.text("applications")
            onClicked: launcher.visible = !launcher.visible
        }

        Item { Layout.fillWidth: true }

        // Language switcher
        ComboBox {
            model: ["RU", "EN"]
            currentIndex: backend.language === "ru" ? 0 : 1
            onCurrentIndexChanged: backend.language = (currentIndex === 0 ? "ru" : "en")
            width: 60
        }

        Text {
            id: clockText
            color: "white"
            font.pixelSize: 13
            text: Qt.formatDateTime(new Date(), "dd.MM.yyyy hh:mm")
        }

        Timer {
            interval: 1000
            running: true
            repeat: true
            onTriggered: clockText.text = Qt.formatDateTime(new Date(), "dd.MM.yyyy hh:mm")
        }
    }
}

// Launcher popup
property var launcher: Window {
    id: launcher
    title: "sura-launcher"
    width: 420
    height: 520
    x: (Screen.width - width) / 2
    y: 40
    visible: false
    flags: Qt.FramelessWindowHint
    color: "#1e2433"

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 8

        TextField {
            id: searchField
            Layout.fillWidth: true
            placeholderText: backend.text("search")
            onTextChanged: {
                // filter handled by view? Simple: no filtering in model; keep all
            }
        }

        ListView {
            id: appList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: backend.apps
            delegate: ItemDelegate {
                width: parent.width
                RowLayout {
                    anchors.fill: parent
                    spacing: 8
                    Image {
                        width: 24; height: 24
                        source: (model.icon && model.icon.startsWith("/")) ? "file://" + model.icon : model.icon
                        fillMode: Image.PreserveAspectFit
                    }
                    Text {
                        text: backend.language === "ru" ? model.nameRu : model.nameEn
                        color: "white"
                        Layout.fillWidth: true
                    }
                }
                onClicked: {
                    if (searchField.text.startsWith("=")) {
                        calcResult.text = backend.calculate(searchField.text)
                    } else {
                        backend.launchCommand(model.exec)
                        launcher.visible = false
                    }
                }
            }
        }

        Text {
            id: calcResult
            color: "#88ccff"
            text: ""
        }
    }
}

// Dock
property var dockWin: Window {
    id: dockWin
    title: "sura-dock"
    width: Math.min(Screen.width - 100, 600)
    height: 48
    x: (Screen.width - width) / 2
    y: Screen.height - 52
    visible: true
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    color: "#1b2030"

    RowLayout {
        anchors.centerIn: parent
        spacing: 6

        Repeater {
            model: [
                {"name":"VTerminal","icon":"vterminal","cmd":"/usr/bin/vterminal"},
                {"name":"Settings","icon":"volga-settings","cmd":"/usr/bin/volga-settings"},
                {"name":"Firefox","icon":"firefox","cmd":"/usr/bin/firefox"},
                {"name":"Files","icon":"system-file-manager","cmd":"/usr/bin/nautilus"}
            ]
            delegate: ToolButton {
                icon.source: "file://" + backend.resolveIcon(modelData.icon)
                text: modelData.name
                onClicked: backend.launchCommand(modelData.cmd)
            }
        }
    }
}
}
