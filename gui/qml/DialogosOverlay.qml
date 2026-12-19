import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15

Rectangle {
    id: root
    property var backendRef
    property var temaRef
    property string dialogoAberto: ""
    property var dialogo: ({})
    property var player: ({})

    function corTexto() { return temaRef ? temaRef.text : "#F5F5F5" }
    function corMeta() { return temaRef ? temaRef.meta : "#A1A1A1" }
    function corBorda() { return temaRef ? temaRef.border : "#303030" }
    function corAcento() { return temaRef ? temaRef.accent : "#FF4B1F" }

    anchors.fill: parent
    visible: dialogoAberto !== ""
    color: temaRef.overlay
    z: 100
    MouseArea { anchors.fill: parent; onClicked: backendRef.fechar_dialogo() }

    Rectangle {
        id: dialogCard
        width: Math.min(parent.width - 80, 760)
        height: Math.min(parent.height - 80, dialogContent.implicitHeight + 40)
        anchors.centerIn: parent
        radius: 10
        color: temaRef.card
        border.color: corBorda()
        MouseArea { anchors.fill: parent } // block click-through

        Flickable {
            anchors.fill: parent
            anchors.margins: 20
            contentWidth: width
            contentHeight: dialogContent.implicitHeight
            clip: true
            ColumnLayout {
                id: dialogContent
                width: parent.width
                spacing: 10

                Label { visible: dialogoAberto === "sobre"; text: (dialogo.nome || "RustTube") + " " + (dialogo.versao || ""); color: corTexto(); font.pixelSize: 22; font.bold: true }
                Label { visible: dialogoAberto === "sobre"; text: dialogo.comentarios || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Label { visible: dialogoAberto === "sobre"; text: "Desenvolvedores: " + (dialogo.desenvolvedores || ""); color: corTexto() }
                Label { visible: dialogoAberto === "sobre"; text: dialogo.copyright || ""; color: corMeta() }
                Text {
                    visible: dialogoAberto === "sobre" && !!dialogo.site
                    text: "<a style=\"color:#FF4B1F; text-decoration:underline;\" href=\"" + (dialogo.site || "") + "\">" + (dialogo.site || "") + "</a>"
                    color: corAcento()
                    linkColor: corAcento()
                    textFormat: Text.RichText
                    onLinkActivated: function(link) { Qt.openUrlExternally(link) }
                    MouseArea { anchors.fill: parent; acceptedButtons: Qt.NoButton; cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Text {
                    visible: dialogoAberto === "sobre" && !!dialogo.issues
                    text: "<a style=\"color:#FF4B1F; text-decoration:underline;\" href=\"" + (dialogo.issues || "") + "\">Reportar problema</a>"
                    color: corAcento()
                    linkColor: corAcento()
                    textFormat: Text.RichText
                    onLinkActivated: function(link) { Qt.openUrlExternally(link) }
                    MouseArea { anchors.fill: parent; acceptedButtons: Qt.NoButton; cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Label { visible: dialogoAberto === "sobre"; text: "Licença: " + (dialogo.licenca || ""); color: corMeta() }

                Label { visible: dialogoAberto === "atualizar"; text: dialogo.titulo || "Como atualizar"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "atualizar"; text: dialogo.dica || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Repeater {
                    model: dialogoAberto === "atualizar" ? (dialogo.passos || []) : []
                    delegate: ColumnLayout { Layout.fillWidth: true; Label { text: modelData.titulo || ""; color: corTexto(); font.bold: true } Label { text: modelData.valor || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true } }
                }
                Label { visible: dialogoAberto === "atualizar"; text: dialogo.nota || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }

                Label { visible: dialogoAberto === "usoApi"; text: "Uso da API do YouTube"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "usoApi"; text: dialogo.estado || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Repeater {
                    model: dialogoAberto === "usoApi" ? (dialogo.linhas || []) : []
                    delegate: ColumnLayout { Layout.fillWidth: true; Label { text: modelData.titulo || ""; color: corTexto(); font.bold: true } Label { text: modelData.valor || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true } }
                }
                Label { visible: dialogoAberto === "usoApi"; text: dialogo.notas || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }

                Label { visible: dialogoAberto === "diagnostico"; text: "Diagnóstico"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Rectangle {
                    visible: dialogoAberto === "diagnostico"
                    Layout.fillWidth: true
                    Layout.preferredHeight: 320
                    color: temaRef.thumb
                    border.color: corBorda()
                    radius: 6
                    clip: true
                    Flickable {
                        id: diagScroll
                        anchors.fill: parent
                        clip: true
                        contentWidth: width
                        contentHeight: diagTexto.implicitHeight + 16
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                        TextArea {
                            id: diagTexto
                            x: 8
                            y: 8
                            width: Math.max(0, diagScroll.width - 24)
                            readOnly: true
                            text: dialogo.texto || ""
                            color: corTexto()
                            background: Rectangle { color: "transparent" }
                            padding: 0
                            wrapMode: TextArea.Wrap
                        }
                    }
                }
                RowLayout {
                    visible: dialogoAberto === "diagnostico"
                    Button { text: "Copiar"; onClicked: backendRef.copiar_diagnostico() }
                    Label { text: dialogo.status || ""; color: corMeta() }
                }

                Label { visible: dialogoAberto === "atalhos"; text: "Atalhos"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Repeater {
                    model: dialogoAberto === "atalhos" ? (dialogo.secoes || []) : []
                    delegate: ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 4
                        Label { text: modelData.titulo || ""; color: corTexto(); font.bold: true }
                        Repeater {
                            model: modelData.grupos || []
                            delegate: ColumnLayout {
                                Layout.fillWidth: true
                                Label { text: modelData.titulo || ""; color: corMeta() }
                                Repeater {
                                    model: modelData.atalhos || []
                                    delegate: RowLayout { Layout.fillWidth: true; Label { text: modelData.tecla || ""; color: corAcento(); Layout.preferredWidth: 100 } Label { text: modelData.descricao || ""; color: corTexto(); Layout.fillWidth: true; wrapMode: Text.Wrap } }
                                }
                            }
                        }
                    }
                }

                Label { visible: dialogoAberto === "config"; text: "Configurações"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "config"; text: "Região e idioma afetam tendências e busca."; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                RowLayout {
                    visible: dialogoAberto === "config"
                    Label { text: "Região"; color: corTexto(); Layout.preferredWidth: 90 }
                    ComboBox { id: comboRegiao; Layout.fillWidth: true; implicitContentWidthPolicy: ComboBox.WidestText; model: (dialogo.regioes || []).map(function(x){ return x.rotulo || x.codigo || "" }); currentIndex: dialogo.regiao_indice || 0 }
                }
                RowLayout {
                    visible: dialogoAberto === "config"
                    Label { text: "Idioma"; color: corTexto(); Layout.preferredWidth: 90 }
                    ComboBox { id: comboIdioma; Layout.fillWidth: true; implicitContentWidthPolicy: ComboBox.WidestText; model: (dialogo.idiomas || []).map(function(x){ return x.rotulo || x.codigo || "" }); currentIndex: dialogo.idioma_indice || 0 }
                }
                Label { visible: dialogoAberto === "config"; text: dialogo.status || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                RowLayout {
                    visible: dialogoAberto === "config"
                    spacing: 8
                    CheckBox { id: chkAutoplayConfig; text: "Autoplay"; checked: !!player.autoplay; onToggled: backendRef.definir_autoplay(chkAutoplayConfig.checked) }
                    CheckBox { id: chkSponsorBlockConfig; text: "SponsorBlock"; checked: !!player.sponsorblock; onToggled: backendRef.alternar_sponsorblock() }
                }
                RowLayout {
                    visible: dialogoAberto === "config"
                    Button { text: "Salvar região/idioma"; onClicked: { var r=(dialogo.regioes||[])[comboRegiao.currentIndex]; var i=(dialogo.idiomas||[])[comboIdioma.currentIndex]; backendRef.salvar_regiao_idioma((r&&r.codigo)||dialogo.regiao_atual||"BR", (i&&i.codigo)||dialogo.idioma_atual||"pt_BR") } }
                    Button { text: "Gerenciar inscrições"; onClicked: backendRef.abrir_gerenciar_inscricoes() }
                    Button { text: "Abrir pasta de config"; onClicked: backendRef.abrir_pasta_config() }
                }

                Label { visible: dialogoAberto === "inscricoes"; text: "Inscrições RSS"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "inscricoes"; text: "Cole a URL do feed RSS de um canal."; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                RowLayout {
                    visible: dialogoAberto === "inscricoes"
                    Layout.fillWidth: true
                    TextField {
                        id: feedInput
                        Layout.fillWidth: true
                        placeholderText: "https://.../feeds/videos.xml?channel_id=..."
                        color: corTexto()
                        placeholderTextColor: corMeta()
                        selectionColor: corAcento()
                        selectedTextColor: "#ffffff"
                        background: Rectangle {
                            implicitHeight: 36
                            radius: 8
                            color: temaRef.input
                            border.width: feedInput.activeFocus ? 2 : 1
                            border.color: feedInput.activeFocus ? corAcento() : corBorda()
                        }
                    }
                    Button { text: "Adicionar"; onClicked: { backendRef.adicionar_inscricao_dialogo(feedInput.text); } }
                }
                Label { visible: dialogoAberto === "inscricoes"; text: dialogo.status || ""; color: dialogo.status_erro ? temaRef.danger : corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Repeater {
                    model: dialogoAberto === "inscricoes" ? (dialogo.itens || []) : []
                    delegate: RowLayout {
                        Layout.fillWidth: true
                        ColumnLayout { Layout.fillWidth: true; Label { text: modelData.nome || ""; color: corTexto() } Label { text: modelData.feed || ""; color: corMeta(); elide: Text.ElideRight; Layout.fillWidth: true } }
                        Button { text: "Remover"; onClicked: backendRef.remover_inscricao_dialogo(modelData.id || "") }
                    }
                }

                Label { visible: dialogoAberto === "retomar"; text: "Retomar vídeo?"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "retomar"; text: dialogo.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Label { visible: dialogoAberto === "retomar"; text: dialogo.texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                RowLayout {
                    visible: dialogoAberto === "retomar"
                    Button { text: "Começar do início"; onClicked: backendRef.retomar_inicio() }
                    Button { text: dialogo.continuar_rotulo || "Continuar"; onClicked: backendRef.retomar_continuar() }
                }

                Label { visible: dialogoAberto === "limparHistorico"; text: dialogo.titulo || "Limpar histórico?"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "limparHistorico"; text: dialogo.texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                RowLayout {
                    visible: dialogoAberto === "limparHistorico"
                    Button { text: "Cancelar"; onClicked: backendRef.fechar_dialogo() }
                    Button { text: "Limpar"; onClicked: backendRef.confirmar_limpar_historico() }
                }

                Label { visible: dialogoAberto === "legendas"; text: "Legendas/CC"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Repeater {
                    model: dialogoAberto === "legendas" ? (dialogo.faixas || []) : []
                    delegate: Button {
                        Layout.fillWidth: true
                        text: (modelData.selecionado ? "✓ " : "") + (modelData.rotulo || "") + " — " + (modelData.detalhe || "")
                        onClicked: backendRef.definir_idioma_legenda(modelData.codigo || "")
                    }
                }

                Label { visible: dialogoAberto === "download"; text: "Baixar vídeo"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                Label { visible: dialogoAberto === "download"; text: dialogo.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                Label { visible: dialogoAberto === "download"; text: dialogo.url || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true; font.pixelSize: 12 }
                RowLayout {
                    visible: dialogoAberto === "download"
                    spacing: 8
                    Label { text: "Tipo"; color: corTexto(); Layout.preferredWidth: 90 }
                    ComboBox {
                        id: comboDownloadModo
                        Layout.fillWidth: true
                        enabled: !(dialogo.em_andamento)
                        model: ["Vídeo", "Áudio (mp3)"]
                        currentIndex: (dialogo.modo === "audio") ? 1 : 0
                        onActivated: backendRef.definir_download_modo(currentIndex === 1 ? "audio" : "video")
                    }
                }
                RowLayout {
                    visible: dialogoAberto === "download"
                    spacing: 8
                    Label { text: "Qualidade"; color: corTexto(); Layout.preferredWidth: 90 }
                    ComboBox {
                        id: comboDownloadQualidade
                        Layout.fillWidth: true
                        enabled: (dialogo.modo !== "audio") && !(dialogo.em_andamento)
                        model: ["Melhor", "1080p", "720p", "480p", "360p"]
                        currentIndex: {
                            var v = dialogo.qualidade || "720";
                            if (v === "best") return 0;
                            if (v === "1080") return 1;
                            if (v === "720") return 2;
                            if (v === "480") return 3;
                            if (v === "360") return 4;
                            return 2;
                        }
                        onActivated: {
                            var vals = ["best","1080","720","480","360"];
                            backendRef.definir_download_qualidade(vals[currentIndex] || "720");
                        }
                    }
                }
                RowLayout {
                    visible: dialogoAberto === "download"
                    spacing: 8
                    Layout.fillWidth: true
                    Label { text: "Pasta"; color: corTexto(); Layout.preferredWidth: 90 }
                    TextField {
                        id: campoDownloadDestino
                        Layout.fillWidth: true
                        enabled: !(dialogo.em_andamento)
                        text: dialogo.destino || ""
                        color: corTexto()
                        placeholderTextColor: corMeta()
                        selectionColor: corAcento()
                        selectedTextColor: "#ffffff"
                        background: Rectangle { implicitHeight: 36; radius: 8; color: temaRef.input; border.width: campoDownloadDestino.activeFocus ? 2 : 1; border.color: campoDownloadDestino.activeFocus ? corAcento() : corBorda() }
                        onEditingFinished: backendRef.definir_download_destino(text)
                    }
                }
                Label {
                    visible: dialogoAberto === "download"
                    text: dialogo.status || ""
                    color: corMeta()
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                ProgressBar {
                    visible: dialogoAberto === "download"
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    value: dialogo.progresso || 0
                    indeterminate: !!dialogo.em_andamento && ((dialogo.progresso || 0) <= 0)
                }
                RowLayout {
                    visible: dialogoAberto === "download"
                    spacing: 8
                    Button {
                        text: dialogo.em_andamento ? "Baixando..." : (dialogo.concluido ? "Baixar novamente" : "Iniciar download")
                        enabled: !(dialogo.em_andamento)
                        onClicked: {
                            backendRef.definir_download_destino(campoDownloadDestino.text);
                            backendRef.iniciar_download();
                        }
                    }
                    Button {
                        visible: !!dialogo.em_andamento
                        text: "Cancelar download"
                        onClicked: backendRef.cancelar_download()
                    }
                    Button {
                        text: dialogo.concluido ? "Abrir pasta (concluído)" : "Abrir pasta"
                        highlighted: !!dialogo.concluido
                        onClicked: {
                            backendRef.definir_download_destino(campoDownloadDestino.text);
                            backendRef.abrir_pasta_download();
                        }
                    }
                    Label { text: dialogo.em_andamento ? "O download continua em segundo plano." : ""; color: corMeta(); Layout.fillWidth: true; wrapMode: Text.Wrap }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Item { Layout.fillWidth: true }
                    Button { visible: dialogoAberto !== "retomar" && dialogoAberto !== "limparHistorico"; text: "Fechar"; onClicked: backendRef.fechar_dialogo() }
                }
            }
        }
    }
}
