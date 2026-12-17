import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15

ApplicationWindow {
    id: win
    visible: true
    width: 1360
    height: 860
    minimumWidth: 980
    minimumHeight: 640
    title: "RustTube"
    color: "#101010"
    visibility: backend.tela_cheia ? Window.FullScreen : Window.Maximized

    property var itens: { try { return JSON.parse(backend.itens_json || "[]") } catch(e) { return [] } }
    property var filtros: { try { return JSON.parse(backend.filtros_json || "{}") } catch(e) { return ({}) } }
    property var canal: { try { return JSON.parse(backend.canal_json || "{}") } catch(e) { return ({}) } }
    property var player: { try { return JSON.parse(backend.player_json || "{}") } catch(e) { return ({}) } }
    property var detalhes: { try { return JSON.parse(backend.detalhes_json || "{}") } catch(e) { return ({}) } }
    property var comentarios: { try { return JSON.parse(backend.comentarios_json || "{}") } catch(e) { return ({}) } }
    property var lateral: { try { return JSON.parse(backend.lateral_json || "{}") } catch(e) { return ({}) } }
    property var sugestoes: { try { return JSON.parse(backend.sugestoes_json || "[]") } catch(e) { return [] } }
    property var dialogo: { try { return JSON.parse(backend.dialogo_json || "{}") } catch(e) { return ({}) } }
    property int colunas: width >= 1600 ? 4 : (width >= 1100 ? 3 : (width >= 700 ? 2 : 1))
    property bool modoPlayer: backend.modo_player
    property bool videoRecolhido: backend.video_recolhido
    property bool videoVisivel: backend.video_visivel
    property string dialogoAberto: String(backend.dialogo_aberto || "")

    function corTexto() { return "#F5F5F5" }
    function corMeta() { return "#A1A1A1" }
    function corCard() { return "#181818" }
    function corBorda() { return "#303030" }
    function corAcento() { return "#FF4B1F" }

    Component.onCompleted: backend.iniciar()
    onVisibilityChanged: backend.sincronizar_tela_cheia(win.visibility === Window.FullScreen)
    onDialogoAbertoChanged: if (dialogoAberto === "") buscaCampo.focus = false

    Connections {
        target: backend
        function onFoco_busca_seqChanged() { buscaCampo.forceActiveFocus(); buscaCampo.selectAll(); }
        function onHistorico_limpar_seqChanged() { filtroHistorico.text = "" }
        function onToast_seqChanged() { toastTimer.restart(); toastBox.visible = true }
    }

    Shortcut { sequence: "F11"; onActivated: backend.alternar_tela_cheia() }
    Shortcut { sequence: "Escape"; onActivated: { if (dialogoAberto !== "") backend.fechar_dialogo(); else if (backend.tela_cheia) backend.alternar_tela_cheia(); else backend.fechar_sugestoes() } }
    Shortcut { sequence: "Space"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.alternar_pausa() }
    Shortcut { sequence: "J"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.buscar_relativo(-10) }
    Shortcut { sequence: "L"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.buscar_relativo(10) }
    Shortcut { sequence: "M"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.alternar_mudo() }
    Shortcut { sequence: "Up"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.ajustar_volume(5) }
    Shortcut { sequence: "Down"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus; onActivated: backend.ajustar_volume(-5) }

    header: ToolBar {
        visible: !backend.tela_cheia
        background: Rectangle { color: "#141414"; border.color: corBorda() }
        RowLayout {
            anchors.fill: parent
            anchors.margins: 8
            spacing: 8
            ToolButton {
                text: backend.barra_recolhida ? "☰" : "☰"
                onClicked: backend.alternar_barra_lateral()
                ToolTip.visible: hovered; ToolTip.text: "Mostrar/ocultar barra lateral"
            }
            Label { text: "RustTube"; color: corAcento(); font.pixelSize: 20; font.bold: true; MouseArea { anchors.fill: parent; onClicked: backend.carregar_tendencias() } }
            Item { Layout.fillWidth: true }
            TextField {
                id: buscaCampo
                Layout.preferredWidth: Math.min(560, win.width * 0.38)
                placeholderText: "Buscar vídeos, canais, playlists ou colar URL..."
                text: backend.texto_busca
                color: corTexto()
                background: Rectangle { radius: 8; color: "#1d1d1d"; border.color: buscaCampo.activeFocus ? corAcento() : corBorda() }
                selectByMouse: true
                onTextEdited: backend.texto_busca_editado(text)
                onAccepted: backend.buscar(text)
                Keys.onDownPressed: { if (backend.sugestoes_visiveis && sugestoesList.count > 0) { sugestoesList.forceActiveFocus(); sugestoesList.currentIndex = 0 } }
                onActiveFocusChanged: if (activeFocus) backend.mostrar_sugestoes()
            }
            Button {
                text: "Buscar"
                onClicked: backend.buscar(buscaCampo.text)
                background: Rectangle { radius: 8; color: corAcento() }
                contentItem: Text { text: parent.text; color: "white"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
            }
            ToolButton { text: "⚙"; onClicked: backend.abrir_configuracoes(); ToolTip.visible: hovered; ToolTip.text: "Configurações" }
            ToolButton { text: "⋮"; onClicked: menuMais.open(); ToolTip.visible: hovered; ToolTip.text: "Mais" }
            Menu {
                id: menuMais
                MenuItem { text: "Uso da API"; onTriggered: backend.abrir_uso_api() }
                MenuItem { text: "Diagnóstico"; onTriggered: backend.abrir_diagnostico() }
                MenuItem { text: "Como atualizar"; onTriggered: backend.abrir_como_atualizar() }
                MenuItem { text: "Atalhos"; onTriggered: backend.abrir_atalhos() }
                MenuItem { text: "Sobre"; onTriggered: backend.abrir_sobre() }
                MenuSeparator {}
                MenuItem { text: "Sair"; onTriggered: backend.sair() }
            }
        }
    }

    // suggestions popup
    Popup {
        id: sugestoesPopup
        x: buscaCampo.mapToItem(win.contentItem, 0, 0).x
        y: buscaCampo.mapToItem(win.contentItem, 0, buscaCampo.height).y + 6
        width: buscaCampo.width
        visible: backend.sugestoes_visiveis && sugestoes.length > 0 && !backend.tela_cheia
        modal: false
        focus: false
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        padding: 4
        background: Rectangle { color: "#1a1a1a"; border.color: corBorda(); radius: 8 }
        ListView {
            id: sugestoesList
            width: parent.width
            implicitHeight: Math.min(contentHeight, 320)
            model: sugestoes
            clip: true
            delegate: ItemDelegate {
                width: ListView.view.width
                highlighted: ListView.isCurrentItem
                contentItem: RowLayout {
                    spacing: 8
                    Text { text: modelData.cabecalho || ""; color: corMeta(); font.pixelSize: 11; visible: !!modelData.cabecalho; Layout.preferredWidth: visible ? 90 : 0 }
                    Text { text: modelData.texto || ""; color: corTexto(); Layout.fillWidth: true; elide: Text.ElideRight }
                    ToolButton {
                        visible: !modelData.remota
                        text: "✕"
                        onClicked: backend.remover_busca_recente(modelData.texto || "")
                    }
                }
                onClicked: backend.aceitar_sugestao(modelData.texto || "")
            }
            Keys.onReturnPressed: if (currentIndex >= 0) backend.aceitar_sugestao(sugestoes[currentIndex].texto || "")
            Keys.onEscapePressed: backend.fechar_sugestoes()
        }
    }
    RowLayout {
        anchors.fill: parent
        spacing: 0

        // Sidebar
        Rectangle {
            Layout.preferredWidth: backend.barra_recolhida ? 56 : 220
            Layout.fillHeight: true
            visible: !backend.tela_cheia
            color: "#141414"
            border.color: corBorda()
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 8
                spacing: 4
                Repeater {
                    model: [
                        {id:"inicio", label:"Início", icon:"🏠"},
                        {id:"inscricoes", label:"Inscrições", icon:"📺"},
                        {id:"fila", label:"Assistir depois", icon:"🕒"},
                        {id:"historico", label:"Histórico", icon:"🕘"}
                    ]
                    delegate: Button {
                        Layout.fillWidth: true
                        text: backend.barra_recolhida ? modelData.icon : (modelData.icon + "  " + modelData.label)
                        flat: true
                        onClicked: {
                            if (modelData.id === "inicio") backend.carregar_tendencias()
                            else if (modelData.id === "inscricoes") backend.mostrar_inscricoes()
                            else if (modelData.id === "fila") backend.mostrar_fila()
                            else if (modelData.id === "historico") backend.mostrar_historico()
                        }
                        background: Rectangle { radius: 8; color: backend.nav_ativo === modelData.id ? "#2a1a16" : (hovered ? "#202020" : "transparent"); border.color: backend.nav_ativo === modelData.id ? corAcento() : "transparent" }
                        contentItem: Text { text: parent.text; color: corTexto(); elide: Text.ElideRight; verticalAlignment: Text.AlignVCenter }
                    }
                }
                Item { Layout.fillHeight: true }
                Button {
                    Layout.fillWidth: true
                    flat: true
                    visible: !backend.barra_recolhida
                    text: "📁 Abrir pasta de config"
                    onClicked: backend.abrir_pasta_config()
                    contentItem: Text { text: parent.text; color: corMeta(); elide: Text.ElideRight }
                }
            }
        }

        // Main content
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Filters / search refinement
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: filtrosRow.implicitHeight + 16
                visible: !backend.tela_cheia
                color: "#101010"
                RowLayout {
                    id: filtrosRow
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 8
                    Label { text: backend.cabecalho; color: corTexto(); font.pixelSize: 20; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                    ComboBox {
                        model: (filtros.categorias || ["Todas as categorias"])
                        currentIndex: filtros.categoria_indice || 0
                        visible: (filtros.categorias || []).length > 1
                        onActivated: backend.definir_categoria_indice(currentIndex)
                    }
                    ComboBox {
                        model: filtros.ordens || ["Relevância","Data","Visualizações","Avaliação"]
                        currentIndex: filtros.ordem_indice || 0
                        onActivated: {
                            var vals=["relevance","date","viewCount","rating"]; backend.definir_filtro_ordem(vals[currentIndex] || "relevance")
                        }
                    }
                    ComboBox {
                        model: filtros.tipos || ["Vídeos","Canais","Playlists"]
                        currentIndex: filtros.tipo_indice || 0
                        onActivated: { var vals=["video","channel","playlist"]; backend.definir_filtro_tipo(vals[currentIndex]||"video") }
                    }
                    Button { text: "Filtros" + ((filtros.ativos||0) > 0 ? " ("+filtros.ativos+")" : ""); onClicked: filtrosPopup.open() }
                }
            }

            // Channel header
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: canal.visivel ? canalCol.implicitHeight + 20 : 0
                visible: canal.visivel && !backend.tela_cheia
                color: "#151515"
                border.color: corBorda()
                ColumnLayout {
                    id: canalCol
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 6
                    RowLayout {
                        spacing: 10
                        Rectangle { width: 48; height: 48; radius: 24; color: "#333"; clip: true
                            Image { anchors.fill: parent; source: canal.avatar_caminho || ""; fillMode: Image.PreserveAspectCrop; visible: !!canal.avatar_caminho }
                            Text { anchors.centerIn: parent; text: canal.avatar_inicial || "?"; color: "white"; visible: !canal.avatar_caminho }
                        }
                        ColumnLayout {
                            Label { text: canal.titulo || "Canal"; color: corTexto(); font.pixelSize: 18; font.bold: true }
                            Label { text: canal.detalhe || ""; color: corMeta(); visible: !!canal.detalhe }
                        }
                        Item { Layout.fillWidth: true }
                        Button { text: canal.botao_inscrever || "Inscrever"; onClicked: backend.inscrever_canal_atual() }
                    }
                    Label { text: canal.descricao || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true; visible: !!canal.descricao; maximumLineCount: 3; elide: Text.ElideRight }
                    RowLayout {
                        spacing: 8
                        Button { text: "Uploads"; onClicked: backend.mostrar_uploads_canal() }
                        Button { text: "Populares"; onClicked: backend.mostrar_populares_canal() }
                        Button { text: "Playlists"; onClicked: backend.mostrar_playlists_canal() }
                        Button { text: "Seções"; onClicked: backend.mostrar_secoes_canal() }
                        Button { text: "Abrir no player"; visible: modoPlayer; onClicked: backend.abrir_canal_atual() }
                    }
                }
            }

            // History filter
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: backend.historico_visivel ? 44 : 0
                visible: backend.historico_visivel && !backend.tela_cheia
                color: "#101010"
                RowLayout {
                    anchors.fill: parent; anchors.margins: 8
                    TextField { id: filtroHistorico; Layout.preferredWidth: 320; placeholderText: "Filtrar histórico por título ou canal..."; onTextChanged: backend.filtrar_historico(text) }
                    Button { text: "Limpar histórico"; onClicked: backend.abrir_limpar_historico() }
                }
            }

            // Player + content area
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                // Left/main column
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 420
                    spacing: 0

                    // Video embed area (mpv embeds into this window region)
                    Rectangle {
                        id: videoArea
                        Layout.fillWidth: true
                        Layout.preferredHeight: modoPlayer && !videoRecolhido ? Math.max(260, Math.min(width * 9 / 16, win.height * 0.62)) : 0
                        visible: modoPlayer && !videoRecolhido
                        color: "black"
                        clip: true

                        Text {
                            anchors.centerIn: parent
                            visible: player.carregando || player.ocioso
                            text: player.carregando ? "Carregando vídeo…" : (player.ocioso ? "Vídeo ocioso" : "")
                            color: "#dddddd"
                        }

                        function reportGeom() {
                            if (!visible) return;
                            var p = videoArea.mapToItem(null, 0, 0)
                            backend.definir_geometria_video(p.x, p.y, videoArea.width, videoArea.height, Screen.devicePixelRatio || 1.0)
                        }
                        onXChanged: reportGeom(); onYChanged: reportGeom(); onWidthChanged: reportGeom(); onHeightChanged: reportGeom(); onVisibleChanged: reportGeom()
                        Component.onCompleted: reportGeom()
                        Connections { target: win; function onWidthChanged() { videoArea.reportGeom() } function onHeightChanged() { videoArea.reportGeom() } }
                    }
                    // Player controls
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: backend.barra_visivel ? controlsCol.implicitHeight + 16 : 0
                        visible: backend.barra_visivel
                        color: "#141414"
                        border.color: corBorda()
                        ColumnLayout {
                            id: controlsCol
                            anchors.fill: parent
                            anchors.margins: 8
                            spacing: 6
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Label { text: player.tempo || "0:00 / --:--"; color: corTexto(); Layout.preferredWidth: 180 }
                                Slider {
                                    id: seekSlider
                                    Layout.fillWidth: true
                                    from: 0
                                    to: Math.max(1, player.duracao || 1)
                                    value: player.posicao || 0
                                    enabled: (player.duracao || 0) > 0
                                    onPressedChanged: { if (pressed) backend.iniciar_ajuste_barra(); else backend.finalizar_ajuste_barra(value) }
                                }
                                Label { text: player.tempo_tooltip || ""; color: corMeta(); visible: !!player.tempo_tooltip }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                Button { text: "⏮ -" + (player.pulo || 5) + "s"; onClicked: backend.pular_atras() }
                                Button { text: player.pausado ? "▶" : "⏸"; onClicked: backend.alternar_pausa() }
                                Button { text: "+" + (player.pulo || 5) + "s ⏭"; onClicked: backend.pular_frente() }
                                Button { text: "⏹"; onClicked: backend.parar(); ToolTip.visible: hovered; ToolTip.text: "Parar reprodução" }
                                Label { text: "Vol"; color: corMeta() }
                                Slider { from: 0; to: 130; value: player.volume || 0; Layout.preferredWidth: 120; onMoved: backend.definir_volume(value) }
                                Button { text: (player.volume || 0) <= 0.5 ? "🔇" : "🔊"; onClicked: backend.alternar_mudo() }
                                CheckBox { text: "Autoplay"; checked: !!player.autoplay; onToggled: function(checked) { backend.definir_autoplay(checked) } }
                                Item { Layout.fillWidth: true }
                                Button { text: player.video_recolhido ? "Mostrar vídeo" : "Ocultar vídeo"; onClicked: backend.alternar_video() }
                                Button { text: "Tela cheia"; onClicked: backend.alternar_tela_cheia() }
                                Button { text: "Opções"; onClicked: playerMenu.open() }
                            }
                        }
                        Menu {
                            id: playerMenu
                            Menu {
                                title: "Qualidade"
                                Repeater {
                                    model: player.qualidades || []
                                    delegate: MenuItem { text: modelData; onTriggered: { var vals=["auto","720","480","360","1080","1440","2160","best"]; backend.definir_qualidade(vals[index]||"auto") } }
                                }
                            }
                            Menu {
                                title: "Velocidade"
                                Repeater {
                                    model: player.velocidades || []
                                    delegate: MenuItem { text: modelData; onTriggered: { var vals=[0.25,0.5,0.75,1.0,1.25,1.5,1.75,2.0]; backend.definir_velocidade(vals[index]||1.0) } }
                                }
                            }
                            Menu {
                                title: "Pulo"
                                Repeater { model: player.pulos || [5,10,15,30]; delegate: MenuItem { text: modelData + " s"; onTriggered: backend.definir_pulo_segundos(modelData) } }
                            }
                            MenuItem { text: (player.repetir ? "✓ " : "") + "Repetir"; onTriggered: backend.alternar_repeticao(!player.repetir) }
                            MenuItem { text: (player.sponsorblock ? "✓ " : "") + "SponsorBlock"; onTriggered: backend.alternar_sponsorblock() }
                            MenuItem { text: (player.legendas ? "✓ " : "") + "Legendas/CC"; onTriggered: backend.definir_legendas(!player.legendas) }
                            MenuItem { text: "Escolher faixa de legenda..."; onTriggered: backend.abrir_dialogo_legendas() }
                            MenuSeparator {}
                            MenuItem { text: "Abrir canal"; onTriggered: backend.abrir_canal_atual() }
                            MenuItem { text: "Adicionar a Assistir depois"; onTriggered: backend.enfileirar_atual() }
                            MenuItem { text: "Tocar próximo da fila"; onTriggered: backend.tocar_fila() }
                            MenuItem { text: "Começar do início"; onTriggered: backend.recomecar_video() }
                            MenuItem { text: "Abrir log do mpv"; onTriggered: backend.abrir_log_mpv() }
                            MenuItem { text: "Parar reprodução"; onTriggered: backend.parar() }
                        }
                    }
                    // Content / details area
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        background: Rectangle { color: "#101010" }

                        ColumnLayout {
                            width: parent.width
                            spacing: 10

                            // Details panel (player mode)
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                visible: modoPlayer
                                color: "#151515"
                                radius: 8
                                border.color: corBorda()
                                implicitHeight: detalhesCol.implicitHeight + 16
                                ColumnLayout {
                                    id: detalhesCol
                                    anchors.fill: parent
                                    anchors.margins: 10
                                    spacing: 6
                                    Label { text: detalhes.titulo || "Selecione um vídeo"; color: corTexto(); font.pixelSize: 20; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                    Label { text: detalhes.meta || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true; visible: !!detalhes.meta }
                                    Label { text: detalhes.curtidas || ""; color: corMeta(); visible: !!detalhes.curtidas }
                                    RowLayout {
                                        spacing: 8
                                        Button { text: "Abrir canal"; onClicked: backend.abrir_canal_atual() }
                                        Button { text: "Assistir depois"; onClicked: backend.enfileirar_atual() }
                                        Button { text: "Tocar próximo"; onClicked: backend.tocar_fila() }
                                    }
                                    Label { text: detalhes.descricao || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                                    Button { text: detalhes.descricao_botao || "Mostrar mais"; visible: !!detalhes.descricao_longa; onClicked: backend.alternar_descricao() }
                                    Label { text: "Capítulos"; color: corTexto(); font.bold: true; visible: !!detalhes.capitulos_visivel }
                                    Repeater {
                                        model: detalhes.capitulos || []
                                        delegate: Button {
                                            Layout.fillWidth: true
                                            text: (modelData.ativo ? "▶ " : "") + (modelData.rotulo || "")
                                            flat: true
                                            onClicked: backend.ir_para_capitulo(modelData.segundos || 0)
                                            contentItem: Text { text: parent.text; color: modelData.ativo ? corAcento() : corTexto(); elide: Text.ElideRight }
                                        }
                                    }
                                }
                            }

                            // Comments (player mode)
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                visible: modoPlayer
                                color: "#151515"
                                radius: 8
                                border.color: corBorda()
                                implicitHeight: commentsCol.implicitHeight + 16
                                ColumnLayout {
                                    id: commentsCol
                                    anchors.fill: parent
                                    anchors.margins: 10
                                    spacing: 8
                                    RowLayout {
                                        Layout.fillWidth: true
                                        Label { text: "Comentários"; color: corTexto(); font.pixelSize: 16; font.bold: true }
                                        Item { Layout.fillWidth: true }
                                        ComboBox {
                                            model: ["Mais relevantes", "Mais recentes"]
                                            currentIndex: (comentarios.ordem === "time") ? 1 : 0
                                            onActivated: backend.definir_ordem_comentarios(currentIndex === 1 ? "time" : "relevance")
                                        }
                                    }
                                    Label { text: comentarios.status || ""; color: corMeta(); visible: !!comentarios.status_visivel; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                    Repeater {
                                        model: comentarios.itens || []
                                        delegate: Rectangle {
                                            Layout.fillWidth: true
                                            implicitHeight: ccol.implicitHeight + 12
                                            color: "#181818"
                                            radius: 6
                                            border.color: corBorda()
                                            ColumnLayout {
                                                id: ccol
                                                anchors.fill: parent
                                                anchors.margins: 8
                                                spacing: 4
                                                Label { text: (modelData.autor || "") + (modelData.meta ? "  •  " + modelData.meta : ""); color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                Label { text: modelData.texto || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                Button {
                                                    visible: !!modelData.respostas_botao
                                                    enabled: !!modelData.respostas_sensivel
                                                    text: modelData.respostas_texto || ""
                                                    onClicked: backend.carregar_respostas_comentario(modelData.id || "")
                                                }
                                                Repeater {
                                                    model: modelData.respostas_itens || []
                                                    delegate: Rectangle {
                                                        Layout.fillWidth: true
                                                        Layout.leftMargin: 16
                                                        implicitHeight: rcol.implicitHeight + 10
                                                        color: "#1b1b1b"
                                                        radius: 6
                                                        ColumnLayout {
                                                            id: rcol
                                                            anchors.fill: parent; anchors.margins: 8
                                                            Label { text: (modelData.autor || "") + (modelData.meta ? "  •  " + modelData.meta : ""); color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                            Label { text: modelData.texto || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Button { text: "Carregar mais comentários"; visible: !!comentarios.mais_visivel; enabled: !!comentarios.mais_sensivel; onClicked: backend.carregar_mais_comentarios() }
                                }
                            }

                            // Main list/grid
                            Label {
                                Layout.margins: 12
                                visible: !modoPlayer && itens.length === 0
                                text: backend.estado || ""
                                color: backend.estado_erro ? "#ff7b72" : corMeta()
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }

                            // Grid for videos
                            Flow {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                spacing: 10
                                visible: !modoPlayer && (backend.modo_conteudo === "videos" || backend.modo_conteudo === "historico" || backend.modo_conteudo === "fila")
                                Repeater {
                                    model: itens
                                    delegate: Rectangle {
                                        width: Math.floor((parent.width - 10 * (colunas - 1) - 2) / colunas)
                                        height: col.height + 14
                                        radius: 10
                                        color: cardMouse.containsMouse ? "#202020" : corCard()
                                        border.color: corBorda()
                                        Column {
                                            id: col
                                            anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 8
                                            spacing: 6
                                            Rectangle {
                                                width: parent.width
                                                height: Math.round(width * 9 / 16)
                                                radius: 8
                                                color: "#111"
                                                clip: true
                                                Image { anchors.fill: parent; source: modelData.miniatura || ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                                                Rectangle { anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 6; radius: 4; color: "#cc000000"; visible: !!modelData.duracao; implicitWidth: durLbl.implicitWidth + 8; implicitHeight: durLbl.implicitHeight + 4
                                                    Label { id: durLbl; anchors.centerIn: parent; text: modelData.duracao || ""; color: "white"; font.pixelSize: 11 } }
                                                Row { anchors.left: parent.left; anchors.top: parent.top; anchors.margins: 6; spacing: 4
                                                    Repeater { model: modelData.selos || []; delegate: Rectangle { radius: 4; color: "#aa000000"; implicitWidth: sLbl.implicitWidth+8; implicitHeight: sLbl.implicitHeight+4; Label { id:sLbl; anchors.centerIn: parent; text: modelData; color: "white"; font.pixelSize: 10 } } } }
                                            }
                                            Label { width: parent.width; text: modelData.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; font.bold: true }
                                            Label { width: parent.width; text: (modelData.canal || "canal desconhecido") + (modelData.meta ? " • " + modelData.meta : ""); color: corMeta(); wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; font.pixelSize: 12 }
                                            Label { width: parent.width; text: modelData.retomar || ""; color: corAcento(); visible: !!modelData.retomar; font.pixelSize: 12 }
                                            RowLayout {
                                                width: parent.width
                                                visible: backend.modo_conteudo === "fila" || backend.modo_conteudo === "historico"
                                                Button { visible: backend.modo_conteudo === "fila"; text: "↑"; onClicked: backend.mover_fila(modelData.id || "", true); enabled: !modelData.primeiro }
                                                Button { visible: backend.modo_conteudo === "fila"; text: "↓"; onClicked: backend.mover_fila(modelData.id || "", false); enabled: !modelData.ultimo }
                                                Button { visible: backend.modo_conteudo === "fila"; text: "Remover"; onClicked: backend.remover_fila(modelData.id || "") }
                                                Button { visible: backend.modo_conteudo === "historico"; text: "Remover"; onClicked: backend.remover_do_historico(modelData.id || "") }
                                                Item { Layout.fillWidth: true }
                                            }
                                        }
                                        MouseArea {
                                            id: cardMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            acceptedButtons: Qt.LeftButton
                                            onClicked: backend.abrir_video(modelData.url || "", modelData.titulo || "", modelData.canal || "")
                                        }
                                        Button {
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 10
                                            text: "+"
                                            visible: backend.modo_conteudo !== "fila"
                                            onClicked: backend.adicionar_fila(modelData.id || "")
                                            ToolTip.visible: hovered; ToolTip.text: "Adicionar a Assistir depois"
                                        }
                                    }
                                }
                            }
                            // List for channels/playlists/inscricoes/secoes
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                spacing: 8
                                visible: !modoPlayer && (backend.modo_conteudo === "canais" || backend.modo_conteudo === "playlists" || backend.modo_conteudo === "inscricoes" || backend.modo_conteudo === "secoes")
                                Repeater {
                                    model: (backend.modo_conteudo === "canais" || backend.modo_conteudo === "playlists" || backend.modo_conteudo === "inscricoes" || backend.modo_conteudo === "secoes") ? itens : []
                                    delegate: Rectangle {
                                        Layout.fillWidth: true
                                        implicitHeight: row.implicitHeight + 16
                                        radius: 8
                                        color: ma.containsMouse ? "#202020" : corCard()
                                        border.color: corBorda()
                                        RowLayout {
                                            id: row
                                            anchors.fill: parent; anchors.margins: 8; spacing: 10
                                            Rectangle { width: 44; height: 44; radius: 22; color: "#333"; visible: modelData.tipo === "canal" || modelData.tipo === "inscricao"
                                                Image { anchors.fill: parent; source: modelData.avatar_caminho || ""; visible: !!modelData.avatar_caminho; fillMode: Image.PreserveAspectCrop; clip: true }
                                                Text { anchors.centerIn: parent; text: modelData.inicial || "?"; color: "white"; visible: !modelData.avatar_caminho }
                                            }
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                Label { text: modelData.titulo || modelData.nome || modelData.texto || ""; color: corTexto(); font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                Label { text: modelData.descricao || modelData.feed || modelData.canal || modelData.quantidade_texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true; visible: !!(modelData.descricao || modelData.feed || modelData.canal || modelData.quantidade_texto) }
                                            }
                                            Button { visible: modelData.tipo === "inscricao"; text: "Abrir feed"; onClicked: backend.mostrar_feed_inscricao(modelData.nome||"", modelData.feed||"", modelData.id||"") }
                                            Button { visible: modelData.tipo === "inscricao"; text: "Remover"; onClicked: backend.remover_inscricao_pagina(modelData.id||"") }
                                        }
                                        MouseArea {
                                            id: ma; anchors.fill: parent; hoverEnabled: true
                                            onClicked: {
                                                if (modelData.tipo === "canal") backend.abrir_canal(modelData.id || "")
                                                else if (modelData.tipo === "playlist") backend.abrir_playlist(modelData.id || "")
                                                else if (modelData.tipo === "secao") backend.abrir_playlist(modelData.id || "")
                                                else if (modelData.tipo === "inscricao") backend.mostrar_feed_inscricao(modelData.nome||"", modelData.feed||"", modelData.id||"")
                                            }
                                        }
                                    }
                                }
                            }

                            RowLayout {
                                Layout.margins: 8
                                visible: !modoPlayer
                                Button { text: "Carregar mais"; visible: backend.tem_mais; onClicked: backend.carregar_mais() }
                                Label { text: backend.estado || ""; color: backend.estado_erro ? "#ff7b72" : corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                            }
                        }
                    }
                }

                // Right side panel (recommendations / lateral) in player mode
                Rectangle {
                    visible: modoPlayer && !backend.tela_cheia
                    Layout.preferredWidth: 360
                    Layout.minimumWidth: 260
                    Layout.fillHeight: true
                    color: "#121212"
                    border.color: corBorda()
                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 8
                        Label { text: lateral.titulo || "A seguir"; color: corTexto(); font.bold: true; font.pixelSize: 16 }
                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            model: lateral.itens || []
                            spacing: 8
                            delegate: Rectangle {
                                width: ListView.view.width
                                height: 84
                                radius: 8
                                color: lma.containsMouse ? "#202020" : "#181818"
                                border.color: corBorda()
                                RowLayout {
                                    anchors.fill: parent; anchors.margins: 6; spacing: 8
                                    Rectangle { width: 120; height: 68; radius: 6; color: "#111"; clip: true
                                        Image { anchors.fill: parent; source: modelData.miniatura || ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Label { text: modelData.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; Layout.fillWidth: true }
                                        Label { text: modelData.canal || ""; color: corMeta(); elide: Text.ElideRight; Layout.fillWidth: true; font.pixelSize: 11 }
                                    }
                                }
                                MouseArea { id: lma; anchors.fill: parent; hoverEnabled: true; onClicked: backend.abrir_video(modelData.url||"", modelData.titulo||"", modelData.canal||"") }
                            }
                        }
                    }
                }
            }
        }
    }
    // Filters popup
    Popup {
        id: filtrosPopup
        modal: true
        focus: true
        anchors.centerIn: parent
        width: 420
        padding: 16
        background: Rectangle { color: "#181818"; border.color: corBorda(); radius: 10 }
        ColumnLayout {
            anchors.fill: parent
            spacing: 10
            Label { text: "Filtros de busca"; color: corTexto(); font.bold: true; font.pixelSize: 16 }
            GridLayout {
                columns: 2
                columnSpacing: 8; rowSpacing: 8
                Label { text: "Duração"; color: corMeta() }
                ComboBox { model: filtros.duracoes || []; currentIndex: filtros.duracao_indice || 0; onActivated: { var vals=["any","short","medium","long"]; backend.definir_filtro_duracao(vals[currentIndex]||"any") } }
                Label { text: "Data"; color: corMeta() }
                ComboBox { model: filtros.periodos || []; currentIndex: filtros.periodo_indice || 0; onActivated: { var vals=["any","hour","day","week","month"]; backend.definir_filtro_periodo(vals[currentIndex]||"any") } }
                Label { text: "Definição"; color: corMeta() }
                ComboBox { model: filtros.definicoes || []; currentIndex: filtros.definicao_indice || 0; onActivated: { var vals=["any","high","standard"]; backend.definir_filtro_definicao(vals[currentIndex]||"any") } }
            }
            CheckBox { text: "Ao vivo"; checked: !!filtros.ao_vivo; onToggled: function(checked) { backend.definir_filtro_ao_vivo(checked) } }
            CheckBox { text: "Com legendas/CC"; checked: !!filtros.legenda; onToggled: function(checked) { backend.definir_filtro_legenda(checked) } }
            CheckBox { text: "Incorporável"; checked: !!filtros.incorporavel; onToggled: function(checked) { backend.definir_filtro_incorporavel(checked) } }
            Button { text: "Fechar"; onClicked: filtrosPopup.close() }
        }
    }

    // Generic dialog overlay
    Rectangle {
        anchors.fill: parent
        visible: dialogoAberto !== ""
        color: "#80000000"
        z: 100
        MouseArea { anchors.fill: parent; onClicked: backend.fechar_dialogo() }

        Rectangle {
            id: dialogCard
            width: Math.min(parent.width - 80, 760)
            height: Math.min(parent.height - 80, dialogContent.implicitHeight + 40)
            anchors.centerIn: parent
            radius: 10
            color: "#181818"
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
                    Label { visible: dialogoAberto === "sobre"; text: dialogo.site || ""; color: corAcento() }
                    Label { visible: dialogoAberto === "sobre"; text: dialogo.issues || ""; color: corAcento() }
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
                    TextArea {
                        visible: dialogoAberto === "diagnostico"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 320
                        readOnly: true
                        text: dialogo.texto || ""
                        color: corTexto()
                        background: Rectangle { color: "#111"; border.color: corBorda(); radius: 6 }
                        wrapMode: TextArea.Wrap
                    }
                    RowLayout {
                        visible: dialogoAberto === "diagnostico"
                        Button { text: "Copiar"; onClicked: backend.copiar_diagnostico() }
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
                        ComboBox { id: comboRegiao; Layout.fillWidth: true; model: (dialogo.regioes || []).map(function(x){ return x.rotulo || x.codigo || "" }); currentIndex: dialogo.regiao_indice || 0 }
                    }
                    RowLayout {
                        visible: dialogoAberto === "config"
                        Label { text: "Idioma"; color: corTexto(); Layout.preferredWidth: 90 }
                        ComboBox { id: comboIdioma; Layout.fillWidth: true; model: (dialogo.idiomas || []).map(function(x){ return x.rotulo || x.codigo || "" }); currentIndex: dialogo.idioma_indice || 0 }
                    }
                    Label { visible: dialogoAberto === "config"; text: dialogo.status || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        visible: dialogoAberto === "config"
                        Button { text: "Salvar"; onClicked: { var r=(dialogo.regioes||[])[comboRegiao.currentIndex]; var i=(dialogo.idiomas||[])[comboIdioma.currentIndex]; backend.salvar_regiao_idioma((r&&r.codigo)||"BR", (i&&i.codigo)||"pt-BR") } }
                        Button { text: "Gerenciar inscrições"; onClicked: backend.abrir_gerenciar_inscricoes() }
                        Button { text: "Abrir pasta de config"; onClicked: backend.abrir_pasta_config() }
                    }

                    Label { visible: dialogoAberto === "inscricoes"; text: "Inscrições RSS"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                    Label { visible: dialogoAberto === "inscricoes"; text: "Cole a URL do feed RSS de um canal."; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        visible: dialogoAberto === "inscricoes"
                        Layout.fillWidth: true
                        TextField { id: feedInput; Layout.fillWidth: true; placeholderText: "https://.../feeds/videos.xml?channel_id=..." }
                        Button { text: "Adicionar"; onClicked: { backend.adicionar_inscricao_dialogo(feedInput.text); } }
                    }
                    Label { visible: dialogoAberto === "inscricoes"; text: dialogo.status || ""; color: dialogo.status_erro ? "#ff7b72" : corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    Repeater {
                        model: dialogoAberto === "inscricoes" ? (dialogo.itens || []) : []
                        delegate: RowLayout {
                            Layout.fillWidth: true
                            ColumnLayout { Layout.fillWidth: true; Label { text: modelData.nome || ""; color: corTexto() } Label { text: modelData.feed || ""; color: corMeta(); elide: Text.ElideRight; Layout.fillWidth: true } }
                            Button { text: "Remover"; onClicked: backend.remover_inscricao_dialogo(modelData.id || "") }
                        }
                    }

                    Label { visible: dialogoAberto === "retomar"; text: "Retomar vídeo?"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                    Label { visible: dialogoAberto === "retomar"; text: dialogo.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    Label { visible: dialogoAberto === "retomar"; text: dialogo.texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        visible: dialogoAberto === "retomar"
                        Button { text: "Começar do início"; onClicked: backend.retomar_inicio() }
                        Button { text: dialogo.continuar_rotulo || "Continuar"; onClicked: backend.retomar_continuar() }
                    }

                    Label { visible: dialogoAberto === "limparHistorico"; text: dialogo.titulo || "Limpar histórico?"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                    Label { visible: dialogoAberto === "limparHistorico"; text: dialogo.texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        visible: dialogoAberto === "limparHistorico"
                        Button { text: "Cancelar"; onClicked: backend.fechar_dialogo() }
                        Button { text: "Limpar"; onClicked: backend.confirmar_limpar_historico() }
                    }

                    Label { visible: dialogoAberto === "legendas"; text: "Legendas/CC"; color: corTexto(); font.pixelSize: 20; font.bold: true }
                    Repeater {
                        model: dialogoAberto === "legendas" ? (dialogo.faixas || []) : []
                        delegate: Button {
                            Layout.fillWidth: true
                            text: (modelData.selecionado ? "✓ " : "") + (modelData.rotulo || "") + " — " + (modelData.detalhe || "")
                            onClicked: backend.definir_idioma_legenda(modelData.codigo || "")
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Item { Layout.fillWidth: true }
                        Button { visible: dialogoAberto !== "retomar" && dialogoAberto !== "limparHistorico"; text: "Fechar"; onClicked: backend.fechar_dialogo() }
                    }
                }
            }
        }
    }

    // Toast
    Rectangle {
        id: toastBox
        visible: false
        z: 200
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 24
        radius: 8
        color: "#2a2a2a"
        border.color: corBorda()
        implicitWidth: toastLabel.implicitWidth + 24
        implicitHeight: toastLabel.implicitHeight + 16
        Label { id: toastLabel; anchors.centerIn: parent; text: backend.toast_texto; color: corTexto() }
        Timer { id: toastTimer; interval: 3000; onTriggered: toastBox.visible = false }
    }
}
