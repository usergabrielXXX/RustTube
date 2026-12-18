import QtQuick 2.15
import QtQuick.Controls 2.15

Rectangle {
    id: root
    property string texto: ""
    property color corFundo: "#2a2a2a"
    property color corBordaToast: "#303030"
    property color corTextoLabel: "#F5F5F5"

    function mostrar() {
        visible = true;
        timer.restart();
    }

    visible: false
    z: 200
    anchors.right: parent ? parent.right : undefined
    anchors.bottom: parent ? parent.bottom : undefined
    anchors.rightMargin: 24
    anchors.bottomMargin: 24
    radius: 8
    color: corFundo
    border.color: corBordaToast
    implicitWidth: label.implicitWidth + 24
    implicitHeight: label.implicitHeight + 16

    Label {
        id: label
        anchors.centerIn: parent
        text: root.texto
        color: root.corTextoLabel
    }

    Timer {
        id: timer
        interval: 3000
        onTriggered: root.visible = false
    }
}
