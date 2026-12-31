/* VolgaOS 1.0 Beta — Calamares sidebar: River Glass / «Волжское стекло» */
import io.calamares.ui 1.0
import io.calamares.core 1.0

import QtQuick 2.3
import QtQuick.Layouts 1.3

Rectangle {
    id: sideBar
    color: "#07192f"
    anchors.fill: parent

    // deep navy-teal gradient base
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#0b2646" }
            GradientStop { position: 0.55; color: "#071b35" }
            GradientStop { position: 1.0; color: "#041226" }
        }
    }

    // soft turquoise light at the bottom
    Rectangle {
        width: parent.width * 1.3
        height: parent.width * 1.3
        radius: width / 2
        x: -parent.width * 0.45
        y: parent.height - height * 0.62
        color: "#1a2dd4bf"
        opacity: 0.35
    }

    // glass card
    Rectangle {
        id: card
        anchors.fill: parent
        anchors.margins: 12
        radius: 22
        color: "#8c0a2440"
        border.width: 1
        border.color: "#5538bdf8"

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: 21
            color: "transparent"
            border.width: 1
            border.color: "#1f99f6e4"
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 24
        spacing: 0

        // system logo (volga-os-9.svg → volga-logo.png)
        Image {
            id: logo
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: 10
            Layout.bottomMargin: 8
            width: 78
            height: 78
            source: "file:/usr/share/volga/volga-logo.png"
            sourceSize.width: 156
            sourceSize.height: 156
            fillMode: Image.PreserveAspectFit
            smooth: true
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: "VolgaOS"
            color: "#f2fdff"
            font.family: "Inter"
            font.pixelSize: 23
            font.bold: true
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: 2
            Layout.bottomMargin: 16
            text: "1.0 Beta «Lada»"
            color: "#5eead4"
            font.family: "Inter"
            font.pixelSize: 12
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.leftMargin: 6
            Layout.rightMargin: 6
            Layout.bottomMargin: 12
            height: 1
            color: "#3345d4bf"
        }

        Repeater {
            model: ViewManager
            delegate: Rectangle {
                id: stepRow
                property bool current: (index === ViewManager.currentStepIndex)
                Layout.fillWidth: true
                Layout.leftMargin: 2
                Layout.rightMargin: 2
                Layout.bottomMargin: 6
                height: 40
                radius: 14
                color: current ? "#2e14b8a6" : "transparent"
                border.width: current ? 1 : 0
                border.color: "#805eead4"

                Behavior on color { ColorAnimation { duration: 180 } }

                // step indicator
                Rectangle {
                    id: dot
                    width: 10
                    height: 10
                    radius: 5
                    anchors.left: parent.left
                    anchors.leftMargin: 14
                    anchors.verticalCenter: parent.verticalCenter
                    color: stepRow.current ? "#5eead4" : "#3d7a99b8"
                    border.width: stepRow.current ? 3 : 0
                    border.color: "#335eead4"

                    Behavior on color { ColorAnimation { duration: 180 } }
                }

                Text {
                    anchors.left: dot.right
                    anchors.leftMargin: 12
                    anchors.right: parent.right
                    anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                    text: display
                    color: stepRow.current ? "#ffffff" : "#9fc3e8"
                    font.family: "Inter"
                    font.pixelSize: 13
                    font.bold: stepRow.current
                }
            }
        }

        Item { Layout.fillHeight: true }

        Rectangle {
            Layout.fillWidth: true
            Layout.leftMargin: 6
            Layout.rightMargin: 6
            Layout.bottomMargin: 10
            height: 1
            color: "#3345d4bf"
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            text: "Sura UI 1.0 Beta"
            color: "#bfe6f5"
            font.family: "Inter"
            font.pixelSize: 12
            font.bold: true
        }

        Text {
            Layout.alignment: Qt.AlignHCenter
            Layout.bottomMargin: 4
            text: "X11 · Sura WM"
            color: "#6f9dc0"
            font.family: "Inter"
            font.pixelSize: 11
        }
    }
}
