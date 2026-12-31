/* VolgaOS 1.0 Beta "Lada" — Calamares slideshow: River Glass / «Волжское стекло» */
import QtQuick 2.0;
import calamares.slideshow 1.0;

Presentation
{
    id: presentation
    property int currentSlide: 0

    Timer {
        interval: 7000
        repeat: true
        running: true
        onTriggered: {
            currentSlide = (currentSlide + 1) % 3;
            presentation.goToNextSlide();
        }
    }

    // ---- Slide 1: the system ----
    Slide {
        Item {
            width: parent.width; height: parent.height

            // outer glow ring
            Rectangle {
                width: 560; height: 340; radius: 30
                anchors.centerIn: parent
                color: "transparent"
                border.width: 2; border.color: "#2a38bdf8"
            }

            // glass card
            Rectangle {
                width: 540; height: 320; radius: 24
                anchors.centerIn: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#d90a1e3a" }
                    GradientStop { position: 0.55; color: "#c70b2848" }
                    GradientStop { position: 1.0; color: "#d9071a33" }
                }
                border.width: 1; border.color: "#665eead4"

                // icy highlight
                Rectangle {
                    x: 30; y: 22; width: 200; height: 90; radius: 45
                    color: "#1a67e8f9"
                }
                Rectangle {
                    x: 380; y: 200; width: 130; height: 80; radius: 40
                    color: "#262dd4bf"
                }

                Image {
                    id: logo1
                    source: "volga-logo.png"
                    width: 108; height: 108
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 26
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                }
                Text {
                    text: "VolgaOS 1.0 Beta «Lada»"
                    color: "#f2fdff"
                    font.family: "Inter"
                    font.pixelSize: 25
                    font.bold: true
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 146
                }
                Text {
                    text: "Рабочая среда Sura UI 1.0 Beta"
                    color: "#5eead4"
                    font.family: "Inter"
                    font.pixelSize: 16
                    font.bold: true
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 186
                }
                Text {
                    text: "X11 · Sura WM · Debian 13"
                    color: "#9fc3e8"
                    font.family: "Inter"
                    font.pixelSize: 13
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 216
                }

                // slide dots
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom; anchors.bottomMargin: 18
                    spacing: 8
                    Rectangle { width: 26; height: 6; radius: 3; color: "#5eead4" }
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                }
            }
        }
    }

    // ---- Slide 2: the style ----
    Slide {
        Item {
            width: parent.width; height: parent.height

            Rectangle {
                width: 560; height: 340; radius: 30
                anchors.centerIn: parent
                color: "transparent"
                border.width: 2; border.color: "#2a38bdf8"
            }
            Rectangle {
                width: 540; height: 320; radius: 24
                anchors.centerIn: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#d90a1e3a" }
                    GradientStop { position: 0.55; color: "#c70b2848" }
                    GradientStop { position: 1.0; color: "#d9071a33" }
                }
                border.width: 1; border.color: "#665eead4"

                Rectangle { x: 34; y: 34; width: 160; height: 70; radius: 35; color: "#222dd4bf" }
                Rectangle { x: 360; y: 210; width: 140; height: 80; radius: 40; color: "#1f38bdf8" }

                Text {
                    text: "«Волжское стекло»"
                    color: "#f2fdff"
                    font.family: "Inter"
                    font.pixelSize: 30
                    font.bold: true
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 54
                }
                Text {
                    text: "River Glass"
                    color: "#5eead4"
                    font.family: "Inter"
                    font.pixelSize: 15
                    font.letterSpacing: 2
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 96
                }
                Text {
                    text: "Тёмно-синие волжские волны и ледяные бирюзовые переливы.\nМатовое стекло, мягкие тени и закруглённые формы —\nна рабочем столе, экране входа и в установщике."
                    color: "#cfe7fa"
                    font.family: "Inter"
                    font.pixelSize: 14
                    horizontalAlignment: Text.Center
                    lineHeight: 1.25
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 142
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom; anchors.bottomMargin: 18
                    spacing: 8
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                    Rectangle { width: 26; height: 6; radius: 3; color: "#5eead4" }
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                }
            }
        }
    }

    // ---- Slide 3: ready ----
    Slide {
        Item {
            width: parent.width; height: parent.height

            Rectangle {
                width: 560; height: 340; radius: 30
                anchors.centerIn: parent
                color: "transparent"
                border.width: 2; border.color: "#2a38bdf8"
            }
            Rectangle {
                width: 540; height: 320; radius: 24
                anchors.centerIn: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#d90a1e3a" }
                    GradientStop { position: 0.55; color: "#c70b2848" }
                    GradientStop { position: 1.0; color: "#d9071a33" }
                }
                border.width: 1; border.color: "#665eead4"

                Rectangle { x: 380; y: 30; width: 130; height: 74; radius: 37; color: "#222dd4bf" }
                Rectangle { x: 40; y: 220; width: 110; height: 64; radius: 32; color: "#1f38bdf8" }

                Text {
                    text: "Готово к работе"
                    color: "#f2fdff"
                    font.family: "Inter"
                    font.pixelSize: 30
                    font.bold: true
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 58
                }
                Text {
                    text: "Firefox по умолчанию · Thunar · Volga UI\nТри парящих острова, лента задач и лаунчер\nУстановка займёт несколько минут"
                    color: "#cfe7fa"
                    font.family: "Inter"
                    font.pixelSize: 15
                    horizontalAlignment: Text.Center
                    lineHeight: 1.35
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.top: parent.top; anchors.topMargin: 128
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom; anchors.bottomMargin: 18
                    spacing: 8
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                    Rectangle { width: 8; height: 6; radius: 3; color: "#4d9fc3e8" }
                    Rectangle { width: 26; height: 6; radius: 3; color: "#5eead4" }
                }
            }
        }
    }
}
