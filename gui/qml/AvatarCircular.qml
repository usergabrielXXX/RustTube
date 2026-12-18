import QtQuick 2.15

Rectangle {
    id: avatarRoot
    property string source: ""
    property string inicial: "?"
    property int tamanho: 44
    property bool carregada: false
    property color corFundo: "#333333"

    width: tamanho
    height: tamanho
    radius: tamanho / 2
    color: corFundo
    clip: true

    Text {
        anchors.centerIn: parent
        text: avatarRoot.inicial || "?"
        color: "white"
        visible: !avatarRoot.carregada
    }

    Canvas {
        id: avatarCanvas
        anchors.fill: parent
        visible: avatarRoot.carregada
        onPaint: {
            var ctx = getContext("2d");
            ctx.reset();
            ctx.clearRect(0, 0, width, height);
            if (!avatarRoot.source || !avatarCanvas.isImageLoaded(avatarRoot.source)) {
                avatarRoot.carregada = false;
                return;
            }
            ctx.save();
            ctx.beginPath();
            ctx.arc(width / 2, height / 2, Math.min(width, height) / 2, 0, Math.PI * 2, false);
            ctx.closePath();
            ctx.clip();
            ctx.drawImage(avatarRoot.source, 0, 0, width, height);
            ctx.restore();
            avatarRoot.carregada = true;
        }
        onImageLoaded: requestPaint()
    }

    function atualizarImagem() {
        avatarRoot.carregada = false;
        if (!avatarRoot.source) {
            avatarCanvas.requestPaint();
            return;
        }
        if (avatarCanvas.isImageLoaded(avatarRoot.source)) {
            avatarCanvas.requestPaint();
        } else {
            avatarCanvas.loadImage(avatarRoot.source);
        }
    }

    onSourceChanged: atualizarImagem()
    Component.onCompleted: atualizarImagem()
}
