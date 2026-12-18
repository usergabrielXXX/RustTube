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
    color: tema.bg
    palette.window: tema.bg
    palette.windowText: tema.text
    palette.base: tema.input
    palette.alternateBase: tema.card
    palette.text: tema.text
    palette.button: tema.card
    palette.buttonText: tema.text
    palette.brightText: "#ffffff"
    palette.highlight: tema.accent
    palette.highlightedText: "#ffffff"
    palette.toolTipBase: tema.popup
    palette.toolTipText: tema.text
    palette.placeholderText: tema.meta
    palette.mid: tema.border
    palette.dark: tema.surface2
    palette.shadow: "#000000"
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
    property var scrollPosPorModo: ({})
    property string chaveScrollAtual: ""
    property real scrollAlvo: -1
    property string scrollAlvoChave: ""
    property real scrollAnterior: -1
    property int tentativasComentario: 0
    property string _ultimaChaveScroll: ""
    function chaveScroll() { return String(backend.nav_ativo || "inicio") + "|" + String(backend.modo_conteudo || "videos") + "|" + String(backend.cabecalho || "") }
    function salvarScroll() {
        if (buscaCampo.focus) buscaCampo.focus = false
        if (backend.sugestoes_visiveis) backend.fechar_sugestoes()
        if (!mainScroll || !mainScroll.contentItem) return;
        var k = chaveScroll();
        if (scrollAlvoChave === k && scrollAlvo >= 0) return;
        scrollPosPorModo[k] = mainScroll.contentItem.contentY;
    }
    function aplicarScrollAlvo() {
        if (scrollAlvo < 0 || !mainScroll || !mainScroll.contentItem) return false;
        if (chaveScroll() !== scrollAlvoChave) { scrollAlvo = -1; scrollAlvoChave = ""; return false; }
        var f = mainScroll.contentItem;
        if (f.contentHeight > f.height) {
            var maxY = Math.max(0, f.contentHeight - f.height);
            f.contentY = Math.min(scrollAlvo, maxY);
            scrollAlvo = -1;
            scrollAlvoChave = "";
            return true;
        }
        return false;
    }
    function restaurarScroll() {
        var k = chaveScroll();
        var y = scrollPosPorModo[k];
        if (y !== undefined && y > 0) {
            scrollAlvo = y;
            scrollAlvoChave = k;
            aplicarScrollAlvo();
        } else {
            scrollAlvo = -1;
            scrollAlvoChave = "";
        }
    }
    function fecharPopups() {
        var fechou = false;
        if (playerMenu.visible) { playerMenu.close(); fechou = true; }
        if (menuMais.visible) { menuMais.close(); fechou = true; }
        if (filtrosPopup.visible) { filtrosPopup.close(); fechou = true; }
        if (backend.sugestoes_visiveis) { backend.fechar_sugestoes(); fechou = true; }
        return fechou;
    }
    function limparFiltroHistorico() {
        if (filtroHistorico.text.length > 0) { filtroHistorico.text = ""; backend.filtrar_historico(""); }
    }
    function preservarScrollComentarios() {
        if (mainScroll && mainScroll.contentItem) {
            scrollAnterior = mainScroll.contentItem.contentY;
            tentativasComentario = 0;
        }
    }
    function aplicarScrollComentarios() {
        if (scrollAnterior < 0 || !mainScroll || !mainScroll.contentItem) return;
        var f = mainScroll.contentItem;
        f.contentY = Math.min(scrollAnterior, Math.max(0, f.contentHeight - f.height));
        tentativasComentario += 1;
        if (tentativasComentario >= 6) {
            scrollAnterior = -1;
            restaurarTimer.stop();
        }
    }
    function abrirMenu(btn, menu, acima) {
        menu.open();
        var p = btn.mapToItem(win.contentItem, 0, 0);
        var mw = Math.max(menu.width, menu.implicitWidth || 0);
        var mh = Math.max(menu.height, menu.implicitHeight || 0);
        var x = p.x + btn.width - mw;
        x = Math.max(8, Math.min(win.width - mw - 8, x));
        var y = acima ? p.y - mh - 4 : p.y + btn.height + 4;
        y = Math.max(8, Math.min(win.height - mh - 8, y));
        menu.x = x;
        menu.y = y;
    }

    Timer {
        interval: 200
        running: !modoPlayer
        repeat: true
        onTriggered: {
            if (!mainScroll || !mainScroll.contentItem) return;
            var k = win.chaveScroll();
            if (k !== win._ultimaChaveScroll) {
                if (win._ultimaChaveScroll !== "" && win.scrollAlvoChave !== win._ultimaChaveScroll) {
                    scrollPosPorModo[win._ultimaChaveScroll] = mainScroll.contentItem.contentY;
                }
                win._ultimaChaveScroll = k;
                win.restaurarScroll();
            } else if (win.scrollAlvo >= 0) {
                win.aplicarScrollAlvo();
            } else {
                scrollPosPorModo[k] = mainScroll.contentItem.contentY;
            }
        }
    }
    Timer {
        id: restaurarTimer
        interval: 60
        repeat: true
        running: false
        onTriggered: win.aplicarScrollComentarios()
    }

    component AvatarCircular: Rectangle {
        id: avatarRoot
        property string source: ""
        property string inicial: "?"
        property int tamanho: 44
        property bool carregada: false
        width: tamanho
        height: tamanho
        radius: tamanho / 2
        color: tema.avatar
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

    QtObject {
        id: tema
        readonly property color bg: "#101010"
        readonly property color surface: "#141414"
        readonly property color surface2: "#121212"
        readonly property color card: "#181818"
        readonly property color cardHover: "#202020"
        readonly property color cardAlt: "#151515"
        readonly property color border: "#303030"
        readonly property color text: "#F5F5F5"
        readonly property color meta: "#A1A1A1"
        readonly property color accent: "#FF4B1F"
        readonly property color accentSoft: "#2a1a16"
        readonly property color input: "#1d1d1d"
        readonly property color popup: "#1a1a1a"
        readonly property color thumb: "#111111"
        readonly property color toast: "#2a2a2a"
        readonly property color avatar: "#333333"
        readonly property color danger: "#ff7b72"
        readonly property color success: "#7ee787"
        readonly property color overlay: "#80000000"
    }

    function corTexto() { return tema.text }
    function corMeta() { return tema.meta }
    function corCard() { return tema.card }
    function corBorda() { return tema.border }
    function corAcento() { return tema.accent }

    Component.onCompleted: backend.iniciar()
    onVisibilityChanged: backend.sincronizar_tela_cheia(win.visibility === Window.FullScreen)
    onDialogoAbertoChanged: if (dialogoAberto === "") buscaCampo.focus = false
    onModoPlayerChanged: {
        if (modoPlayer) {
            win.salvarScroll();
            win.scrollAlvo = -1;
            win.scrollAlvoChave = "";
        } else {
            win._ultimaChaveScroll = "";
        }
    }
    onComentariosChanged: if (scrollAnterior >= 0) { tentativasComentario = 0; restaurarTimer.restart() }
    onItensChanged: if (!modoPlayer && scrollAlvo >= 0) aplicarScrollAlvo()

    Connections {
        target: backend
        function onFoco_busca_seqChanged() { buscaCampo.forceActiveFocus(); buscaCampo.selectAll() }
        function onHistorico_limpar_seqChanged() { filtroHistorico.text = "" }
        function onToast_seqChanged() { toastTimer.restart(); toastBox.visible = true }
        function onSugestoes_visiveisChanged() {
            if (backend.sugestoes_visiveis && sugestoes.length > 0 && !backend.tela_cheia) sugestoesPopup.open()
            else sugestoesPopup.close()
        }
        function onTela_cheiaChanged() { if (backend.tela_cheia && sugestoesPopup.opened) sugestoesPopup.close() }
    }

    Shortcut { sequence: "F11"; onActivated: backend.alternar_tela_cheia() }
    Shortcut { sequence: "Escape"; onActivated: { if (win.fecharPopups()) return; if (dialogoAberto !== "") backend.fechar_dialogo(); else if (backend.tela_cheia) backend.alternar_tela_cheia(); else backend.fechar_sugestoes() } }
    Shortcut { sequence: "Space"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.alternar_pausa() }
    Shortcut { sequence: "J"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.buscar_relativo(-10) }
    Shortcut { sequence: "L"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.buscar_relativo(10) }
    Shortcut { sequence: "M"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.alternar_mudo() }
    Shortcut { sequence: "Up"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.ajustar_volume(5) }
    Shortcut { sequence: "Down"; enabled: modoPlayer && dialogoAberto === "" && !buscaCampo.activeFocus && !filtroHistorico.activeFocus && !feedInput.activeFocus && !playerMenu.visible && !menuMais.visible && !filtrosPopup.visible && !sugestoesPopup.visible; onActivated: backend.ajustar_volume(-5) }

    header: ToolBar {
        visible: !backend.tela_cheia
        background: Rectangle { color: tema.surface; border.color: corBorda() }
        RowLayout {
            anchors.fill: parent
            anchors.margins: 8
            spacing: 8
            ToolButton {
                text: "☰"
                Accessible.name: "Mostrar ou ocultar barra lateral"
                onClicked: backend.alternar_barra_lateral()
                ToolTip.visible: hovered; ToolTip.text: "Mostrar/ocultar barra lateral"
            }
            Label { text: "RustTube"; color: corAcento(); font.pixelSize: 20; font.bold: true; MouseArea { anchors.fill: parent; onClicked: { win.salvarScroll(); backend.carregar_tendencias() } } }
            Item { Layout.fillWidth: true }
            TextField {
                id: buscaCampo
                Layout.preferredWidth: Math.min(560, win.width * 0.38)
                placeholderText: "Buscar vídeos, canais, playlists ou colar URL..."
                text: backend.texto_busca
                color: corTexto()
                leftPadding: 10
                rightPadding: limparBuscaBtn.visible ? 34 : 10
                background: Rectangle { radius: 8; color: tema.input; border.color: buscaCampo.activeFocus ? corAcento() : corBorda() }
                selectByMouse: true
                onTextEdited: backend.texto_busca_editado(text)
                onAccepted: { win.salvarScroll(); backend.buscar(text) }
                Keys.onDownPressed: { if (backend.sugestoes_visiveis && sugestoesList.count > 0) { sugestoesList.forceActiveFocus(); sugestoesList.currentIndex = 0 } }
                onActiveFocusChanged: if (activeFocus) backend.mostrar_sugestoes()
                ToolButton {
                    id: limparBuscaBtn
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.rightMargin: 2
                    visible: buscaCampo.text.length > 0
                    text: "✕"
                    Accessible.name: "Limpar busca"
                    onClicked: { buscaCampo.text = ""; backend.texto_busca_editado(""); buscaCampo.forceActiveFocus(); backend.mostrar_sugestoes() }
                    ToolTip.visible: hovered
                    ToolTip.text: "Limpar busca"
                }
            }
            Button {
                text: "Buscar"
                onClicked: { win.salvarScroll(); backend.buscar(buscaCampo.text) }
                background: Rectangle { radius: 8; color: corAcento() }
                contentItem: Text { text: parent.text; color: "white"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
            }
            ToolButton { text: "⚙"; Accessible.name: "Configurações"; onClicked: backend.abrir_configuracoes(); ToolTip.visible: hovered; ToolTip.text: "Configurações" }
            ToolButton {
                id: menuMaisBtn
                text: "⋮"
                Accessible.name: "Mais opções"
                onClicked: win.abrirMenu(menuMaisBtn, menuMais, false)
                ToolTip.visible: hovered
                ToolTip.text: "Mais"
            }
            Menu {
                id: menuMais
                onOpened: backend.definir_popup_aberto(true)
                onClosed: backend.definir_popup_aberto(false)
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
        modal: false
        focus: false
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        padding: 4
        onOpened: {
            backend.definir_popup_aberto(true)
            x = buscaCampo.mapToItem(win.contentItem, 0, 0).x
            y = buscaCampo.mapToItem(win.contentItem, 0, buscaCampo.height).y + 6
            width = buscaCampo.width
        }
        onClosed: {
            backend.definir_popup_aberto(false)
            if (backend.sugestoes_visiveis) backend.fechar_sugestoes()
        }
        background: Rectangle { color: tema.popup; border.color: corBorda(); radius: 8 }
        Connections { target: win; function onWidthChanged() { if (sugestoesPopup.opened) { sugestoesPopup.x = buscaCampo.mapToItem(win.contentItem, 0, 0).x; sugestoesPopup.y = buscaCampo.mapToItem(win.contentItem, 0, buscaCampo.height).y + 6; sugestoesPopup.width = buscaCampo.width } } }
        ListView {
            id: sugestoesList
            width: parent.width
            implicitHeight: Math.min(contentHeight, 320)
            model: sugestoes
            clip: true
            delegate: ItemDelegate {
                width: ListView.view.width
                highlighted: ListView.isCurrentItem
                background: Rectangle {
                    radius: 4
                    color: parent.highlighted ? tema.accentSoft : (parent.hovered ? tema.cardHover : "transparent")
                    border.color: parent.highlighted ? corAcento() : "transparent"
                }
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
            color: tema.surface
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
                            win.salvarScroll();
                            if (modelData.id === "inicio") backend.carregar_tendencias()
                            else if (modelData.id === "inscricoes") backend.mostrar_inscricoes()
                            else if (modelData.id === "fila") backend.mostrar_fila()
                            else if (modelData.id === "historico") backend.mostrar_historico()
                        }
                        background: Rectangle { radius: 8; color: backend.nav_ativo === modelData.id ? tema.accentSoft : (hovered ? tema.cardHover : "transparent"); border.color: backend.nav_ativo === modelData.id ? corAcento() : "transparent" }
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
                visible: !backend.tela_cheia && !modoPlayer
                color: tema.bg
                RowLayout {
                    id: filtrosRow
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 8
                    Label { text: backend.cabecalho; color: corTexto(); font.pixelSize: 20; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                    ComboBox {
                        id: comboFiltroCategoria
                        visible: (filtros.contexto === "busca" || filtros.contexto === "tendencias") && (filtros.categorias || []).length > 1
                        model: (filtros.categorias || ["Todas as categorias"])
                        currentIndex: filtros.categoria_indice || 0
                        implicitContentWidthPolicy: ComboBox.WidestText
                        Layout.maximumWidth: 320
                        onActivated: backend.definir_categoria_indice(currentIndex)
                    }
                    ComboBox {
                        visible: filtros.contexto === "busca"
                        model: filtros.ordens || ["Relevância","Data","Visualizações","Avaliação"]
                        currentIndex: filtros.ordem_indice || 0
                        implicitContentWidthPolicy: ComboBox.WidestText
                        onActivated: {
                            var vals=["relevance","date","viewCount","rating"]; backend.definir_filtro_ordem(vals[currentIndex] || "relevance")
                        }
                    }
                    ComboBox {
                        visible: filtros.contexto === "busca"
                        model: filtros.tipos || ["Vídeos","Canais","Playlists"]
                        currentIndex: filtros.tipo_indice || 0
                        implicitContentWidthPolicy: ComboBox.WidestText
                        onActivated: { var vals=["video","channel","playlist"]; backend.definir_filtro_tipo(vals[currentIndex]||"video") }
                    }
                    Button {
                        visible: filtros.contexto === "busca"
                        text: "Filtros" + ((filtros.ativos||0) > 0 ? " ("+filtros.ativos+")" : "")
                        onClicked: filtrosPopup.open()
                    }
                    Button {
                        visible: backend.nav_ativo === "inscricoes"
                        text: "Vídeos recentes"
                        onClicked: backend.mostrar_videos_inscricoes()
                        ToolTip.visible: hovered; ToolTip.text: "Vídeos recentes das inscrições"
                    }
                    Button {
                        visible: backend.nav_ativo === "inscricoes"
                        text: "Gerenciar inscrições"
                        onClicked: backend.abrir_gerenciar_inscricoes()
                    }
                }
            }

            // Channel header
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: canal.visivel ? canalCol.implicitHeight + 20 : 0
                visible: canal.visivel && !backend.tela_cheia
                color: tema.cardAlt
                border.color: corBorda()
                ColumnLayout {
                    id: canalCol
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 6
                    RowLayout {
                        spacing: 10
                        AvatarCircular { tamanho: 48; source: canal.avatar_caminho || ""; inicial: canal.avatar_inicial || "?" }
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
                Layout.preferredHeight: backend.historico_visivel ? 48 : 0
                visible: backend.historico_visivel && !backend.tela_cheia
                color: tema.bg
                RowLayout {
                    anchors.fill: parent; anchors.margins: 8
                    spacing: 8
                    TextField {
                        id: filtroHistorico
                        Layout.preferredWidth: 360
                        placeholderText: "Filtrar histórico por título ou canal..."
                        color: corTexto()
                        placeholderTextColor: corMeta()
                        selectionColor: corAcento()
                        selectedTextColor: "#ffffff"
                        background: Rectangle {
                            implicitHeight: 36
                            radius: 8
                            color: tema.input
                            border.width: filtroHistorico.activeFocus ? 2 : 1
                            border.color: filtroHistorico.activeFocus ? corAcento() : corBorda()
                        }
                        onTextChanged: backend.filtrar_historico(text)
                        onActiveFocusChanged: if (activeFocus && backend.sugestoes_visiveis) backend.fechar_sugestoes()
                    }
                    ToolButton {
                        visible: filtroHistorico.text.length > 0
                        text: "✕"
                        Accessible.name: "Limpar filtro do histórico"
                        onClicked: { filtroHistorico.text = ""; backend.filtrar_historico("") }
                        ToolTip.visible: hovered; ToolTip.text: "Limpar filtro"
                    }
                    Item { Layout.fillWidth: true }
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
                        Layout.preferredHeight: modoPlayer && !videoRecolhido ? Math.max(220, Math.min(width * 9 / 16, win.height * 0.5)) : 0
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
                        Layout.preferredHeight: modoPlayer && backend.barra_visivel ? controlsCol.implicitHeight + 16 : 0
                        visible: modoPlayer && backend.barra_visivel
                        color: tema.surface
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
                                    Accessible.name: "Posição do vídeo"
                                    Layout.fillWidth: true
                                    from: 0
                                    to: Math.max(1, player.duracao || 1)
                                    value: player.posicao || 0
                                    enabled: (player.duracao || 0) > 0
                                    onPressedChanged: { if (pressed) backend.iniciar_ajuste_barra(); else backend.finalizar_ajuste_barra(value) }
                                }
                                Label {
                                    visible: seekSlider.pressed
                                    color: corTexto()
                                    text: {
                                        var s = Math.max(0, Math.floor(seekSlider.value || 0));
                                        var h = Math.floor(s / 3600);
                                        var m = Math.floor((s % 3600) / 60);
                                        var ss = s % 60;
                                        return (h > 0 ? h + ":" + (m < 10 ? "0" : "") + m : "" + m) + ":" + (ss < 10 ? "0" : "") + ss;
                                    }
                                }
                                Label { text: player.tempo_tooltip || ""; color: corMeta(); visible: !!player.tempo_tooltip }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                Button { text: "⏮ -" + (player.pulo || 5) + "s"; Accessible.name: "Voltar " + (player.pulo || 5) + " segundos"; onClicked: backend.pular_atras() }
                                Button { text: player.pausado ? "▶" : "⏸"; Accessible.name: player.pausado ? "Reproduzir" : "Pausar"; onClicked: backend.alternar_pausa() }
                                Button { text: "+" + (player.pulo || 5) + "s ⏭"; Accessible.name: "Avançar " + (player.pulo || 5) + " segundos"; onClicked: backend.pular_frente() }
                                Button { text: "⏹"; Accessible.name: "Parar reprodução"; onClicked: backend.parar(); ToolTip.visible: hovered; ToolTip.text: "Parar reprodução" }
                                Label { text: "Vol"; color: corMeta() }
                                Slider { id: volumeSlider; Accessible.name: "Volume"; from: 0; to: 130; value: player.volume || 0; Layout.preferredWidth: 100; onMoved: backend.definir_volume(value) }
                                Label { text: Math.round(volumeSlider.value) + "%"; color: corMeta(); Layout.preferredWidth: 40 }
                                Button { text: (player.volume || 0) <= 0.5 ? "🔇" : "🔊"; Accessible.name: (player.volume || 0) <= 0.5 ? "Ativar som" : "Silenciar"; onClicked: backend.alternar_mudo() }
                                Item { Layout.fillWidth: true }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                CheckBox {
                                    id: chkAutoplayPlayer
                                    text: "Autoplay"
                                    checked: !!player.autoplay
                                    onToggled: backend.definir_autoplay(chkAutoplayPlayer.checked)
                                }
                                Item { Layout.fillWidth: true }
                                Button { text: player.video_recolhido ? "Mostrar vídeo" : "Ocultar vídeo"; onClicked: backend.alternar_video() }
                                Button { text: "Tela cheia"; onClicked: backend.alternar_tela_cheia() }
                                Button {
                                    id: playerMenuBtn
                                    text: "Opções"
                                    onClicked: win.abrirMenu(playerMenuBtn, playerMenu, true)
                                }
                            }
                        }
                        Menu {
                            id: playerMenu
                            onOpened: backend.definir_popup_aberto(true)
                            onClosed: backend.definir_popup_aberto(false)
                            Menu {
                                id: menuQualidade
                                title: "Qualidade"
                                MenuItem { text: ((player.qualidade_indice || 0) === 0 ? "✓ " : "") + "Auto"; onTriggered: backend.definir_qualidade("auto") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 1 ? "✓ " : "") + "720p"; onTriggered: backend.definir_qualidade("720") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 2 ? "✓ " : "") + "480p"; onTriggered: backend.definir_qualidade("480") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 3 ? "✓ " : "") + "360p"; onTriggered: backend.definir_qualidade("360") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 4 ? "✓ " : "") + "1080p"; onTriggered: backend.definir_qualidade("1080") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 5 ? "✓ " : "") + "1440p"; onTriggered: backend.definir_qualidade("1440") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 6 ? "✓ " : "") + "2160p"; onTriggered: backend.definir_qualidade("2160") }
                                MenuItem { text: ((player.qualidade_indice || 0) === 7 ? "✓ " : "") + "Melhor"; onTriggered: backend.definir_qualidade("best") }
                            }
                            Menu {
                                id: menuVelocidade
                                title: "Velocidade"
                                MenuItem { text: ((player.velocidade_indice || 0) === 0 ? "✓ " : "") + "0,25x"; onTriggered: backend.definir_velocidade(0.25) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 1 ? "✓ " : "") + "0,5x"; onTriggered: backend.definir_velocidade(0.5) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 2 ? "✓ " : "") + "0,75x"; onTriggered: backend.definir_velocidade(0.75) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 3 ? "✓ " : "") + "1x"; onTriggered: backend.definir_velocidade(1.0) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 4 ? "✓ " : "") + "1,25x"; onTriggered: backend.definir_velocidade(1.25) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 5 ? "✓ " : "") + "1,5x"; onTriggered: backend.definir_velocidade(1.5) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 6 ? "✓ " : "") + "1,75x"; onTriggered: backend.definir_velocidade(1.75) }
                                MenuItem { text: ((player.velocidade_indice || 0) === 7 ? "✓ " : "") + "2x"; onTriggered: backend.definir_velocidade(2.0) }
                            }
                            Menu {
                                id: menuPulo
                                title: "Pulo"
                                MenuItem { text: ((player.pulo || 5) === 5 ? "✓ " : "") + "5 s"; onTriggered: backend.definir_pulo_segundos(5) }
                                MenuItem { text: ((player.pulo || 5) === 10 ? "✓ " : "") + "10 s"; onTriggered: backend.definir_pulo_segundos(10) }
                                MenuItem { text: ((player.pulo || 5) === 15 ? "✓ " : "") + "15 s"; onTriggered: backend.definir_pulo_segundos(15) }
                                MenuItem { text: ((player.pulo || 5) === 30 ? "✓ " : "") + "30 s"; onTriggered: backend.definir_pulo_segundos(30) }
                            }
                            MenuItem { text: (player.repetir ? "✓ " : "") + "Repetir"; onTriggered: backend.alternar_repeticao(!player.repetir) }
                            MenuItem { text: (player.sponsorblock ? "✓ " : "") + "SponsorBlock"; onTriggered: backend.alternar_sponsorblock() }
                            MenuItem { text: (player.legendas ? "✓ " : "") + "Legendas/CC"; onTriggered: backend.definir_legendas(!player.legendas) }
                            MenuItem { text: "Escolher faixa de legenda..."; onTriggered: backend.abrir_dialogo_legendas() }
                            MenuSeparator {}
                            MenuItem { text: "Abrir canal"; onTriggered: backend.abrir_canal_atual() }
                            MenuItem { text: "Adicionar a Assistir depois"; onTriggered: backend.enfileirar_atual() }
                            MenuItem { text: "Tocar próximo da fila"; onTriggered: backend.tocar_fila() }
                            MenuItem { text: "Baixar vídeo…"; onTriggered: backend.abrir_download_atual() }
                            MenuItem { text: "Começar do início"; onTriggered: backend.recomecar_video() }
                            MenuItem { text: "Abrir log do mpv"; onTriggered: backend.abrir_log_mpv() }
                            MenuItem { text: "Parar reprodução"; onTriggered: backend.parar() }
                        }
                    }
                    // Content / details area
                    ScrollView {
                        id: mainScroll
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        background: Rectangle { color: tema.bg }
                        property real ultimoY: 0
                        property bool podeCarregarMais: false
                        Connections {
                            target: mainScroll.contentItem
                            function onContentYChanged() {
                                var f = mainScroll.contentItem;
                                if (!f) return;
                                var descendo = f.contentY > mainScroll.ultimoY;
                                mainScroll.ultimoY = f.contentY;
                                var pertoFim = (f.contentHeight - (f.contentY + f.height)) < 500;
                                if (!pertoFim) { mainScroll.podeCarregarMais = true; return; }
                                if (descendo && pertoFim && mainScroll.podeCarregarMais && backend.tem_mais && !backend.estado_erro) {
                                    mainScroll.podeCarregarMais = false;
                                    backend.carregar_mais();
                                }
                            }
                        }

                        ColumnLayout {
                            width: parent.width
                            spacing: 10

                            // Error banner inside the scroll so it never squeezes details
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                Layout.bottomMargin: 0
                                visible: modoPlayer && backend.estado_erro
                                color: "#3a1515"
                                border.color: tema.danger
                                radius: 8
                                implicitHeight: errRow.implicitHeight + 12
                                RowLayout {
                                    id: errRow
                                    anchors.fill: parent; anchors.margins: 8; spacing: 8
                                    Label { text: backend.estado || "Ocorreu um erro."; color: tema.danger; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                    Button { text: "Abrir log"; onClicked: backend.abrir_log_mpv() }
                                    Button { text: "Diagnóstico"; onClicked: backend.abrir_diagnostico() }
                                }
                            }

                            // Details panel (player mode)
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.margins: 8
                                visible: modoPlayer
                                color: tema.cardAlt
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
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Label { text: detalhes.curtidas || ""; color: corMeta(); visible: !!detalhes.curtidas; Layout.fillWidth: true }
                                        Button { text: "Abrir canal"; onClicked: backend.abrir_canal_atual() }
                                        Button { text: "Assistir depois"; onClicked: backend.enfileirar_atual() }
                                        Button { text: "Tocar próximo"; onClicked: backend.tocar_fila() }
                                        Button { text: "Baixar"; onClicked: backend.abrir_download_atual() }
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
                                color: tema.cardAlt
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
                                            implicitContentWidthPolicy: ComboBox.WidestText
                                            onActivated: { win.preservarScrollComentarios(); backend.definir_ordem_comentarios(currentIndex === 1 ? "time" : "relevance") }
                                        }
                                    }
                                    Label { text: comentarios.status || ""; color: corMeta(); visible: !!comentarios.status_visivel; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                    Repeater {
                                        model: comentarios.itens || []
                                        delegate: Rectangle {
                                            Layout.fillWidth: true
                                            implicitHeight: ccol.implicitHeight + 12
                                            color: tema.card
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
                                                    onClicked: { win.preservarScrollComentarios(); backend.carregar_respostas_comentario(modelData.id || "") }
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
                                    Button { text: "Carregar mais comentários"; visible: !!comentarios.mais_visivel; enabled: !!comentarios.mais_sensivel; onClicked: { win.preservarScrollComentarios(); backend.carregar_mais_comentarios() } }
                                }
                            }

                            // Main list/grid
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.margins: 24
                                spacing: 10
                                visible: !modoPlayer && itens.length === 0
                                property bool carregando: !backend.estado_erro && ((backend.estado || "").indexOf("Carregando") >= 0 || (backend.estado || "").indexOf("Buscando") >= 0)
                                Item { Layout.fillHeight: false; Layout.preferredHeight: 20 }
                                BusyIndicator {
                                    Layout.alignment: Qt.AlignHCenter
                                    running: parent.visible && parent.carregando
                                    visible: parent.carregando
                                }
                                Label {
                                    Layout.alignment: Qt.AlignHCenter
                                    text: backend.estado_erro ? "⚠" : "📺"
                                    font.pixelSize: 34
                                    color: corMeta()
                                    visible: !parent.carregando
                                }
                                Label {
                                    Layout.alignment: Qt.AlignHCenter
                                    Layout.fillWidth: true
                                    horizontalAlignment: Text.AlignHCenter
                                    text: backend.estado || "Nada para mostrar ainda."
                                    color: backend.estado_erro ? tema.danger : corMeta()
                                    wrapMode: Text.Wrap
                                }
                                RowLayout {
                                    Layout.alignment: Qt.AlignHCenter
                                    spacing: 8
                                    visible: !parent.carregando
                                    Button { text: "Tendências"; onClicked: { win.limparFiltroHistorico(); backend.carregar_tendencias() } }
                                    Button { text: "Inscrições"; onClicked: { win.limparFiltroHistorico(); backend.mostrar_inscricoes() } }
                                }
                                Item { Layout.fillHeight: false; Layout.preferredHeight: 20 }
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
                                        color: cardMouse.containsMouse ? tema.cardHover : corCard()
                                        border.color: corBorda()
                                        MouseArea {
                                            id: cardMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            acceptedButtons: Qt.LeftButton
                                            onClicked: { win.salvarScroll(); backend.abrir_video(modelData.url || "", modelData.titulo || "", modelData.canal || "") }
                                        }
                                        Column {
                                            id: col
                                            anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 8
                                            spacing: 6
                                            Rectangle {
                                                width: parent.width
                                                height: Math.round(width * 9 / 16)
                                                radius: 8
                                                color: tema.thumb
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
                                                Button { visible: backend.modo_conteudo === "historico" && !!(modelData.canal_id || ""); text: "Canal"; onClicked: backend.abrir_canal(modelData.canal_id || "") }
                                                Button { visible: backend.modo_conteudo === "historico"; text: "Remover"; onClicked: backend.remover_do_historico(modelData.id || "") }
                                                Item { Layout.fillWidth: true }
                                            }
                                        }
                                        Button {
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 10
                                            text: "+"
                                            Accessible.name: "Adicionar a Assistir depois"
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
                                        color: ma.containsMouse ? tema.cardHover : corCard()
                                        border.color: corBorda()
                                        MouseArea {
                                            id: ma; anchors.fill: parent; hoverEnabled: true
                                            onClicked: {
                                                if (modelData.tipo === "canal") backend.abrir_canal(modelData.id || "")
                                                else if (modelData.tipo === "playlist") backend.abrir_playlist(modelData.id || "")
                                                else if (modelData.tipo === "secao") backend.abrir_playlist(modelData.id || "")
                                                else if (modelData.tipo === "inscricao") backend.mostrar_feed_inscricao(modelData.nome||"", modelData.feed||"", modelData.id||"")
                                            }
                                        }
                                        RowLayout {
                                            id: row
                                            anchors.fill: parent; anchors.margins: 8; spacing: 10
                                            AvatarCircular {
                                                Layout.preferredWidth: 44
                                                Layout.preferredHeight: 44
                                                tamanho: 44
                                                visible: modelData.tipo === "canal" || modelData.tipo === "inscricao"
                                                source: modelData.avatar_caminho || ""
                                                inicial: modelData.inicial || "?"
                                            }
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                Label { text: modelData.titulo || modelData.nome || modelData.texto || ""; color: corTexto(); font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                                                Label { text: modelData.descricao || modelData.feed || modelData.canal || modelData.quantidade_texto || ""; color: corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true; visible: !!(modelData.descricao || modelData.feed || modelData.canal || modelData.quantidade_texto) }
                                            }
                                            Button { visible: modelData.tipo === "inscricao"; text: "Abrir feed"; onClicked: backend.mostrar_feed_inscricao(modelData.nome||"", modelData.feed||"", modelData.id||"") }
                                            Button { visible: modelData.tipo === "inscricao"; text: "Remover"; onClicked: backend.remover_inscricao_pagina(modelData.id||"") }
                                        }
                                    }
                                }
                            }

                            RowLayout {
                                Layout.margins: 8
                                visible: !modoPlayer && itens.length > 0
                                Button { text: "Carregar mais"; visible: backend.tem_mais; onClicked: backend.carregar_mais() }
                                Label { text: backend.estado || ""; color: backend.estado_erro ? tema.danger : corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
                            }
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        visible: !modoPlayer && !!(player.tem_video) && !(player.ocioso)
                        color: tema.surface
                        border.color: corBorda()
                        implicitHeight: miniRow.implicitHeight + 14
                        RowLayout {
                            id: miniRow
                            anchors.fill: parent; anchors.margins: 8; spacing: 8
                            Label { text: "Tocando agora"; color: corMeta(); font.pixelSize: 11 }
                            Label { text: (detalhes.titulo || "Vídeo em reprodução"); color: corTexto(); elide: Text.ElideRight; Layout.fillWidth: true; font.bold: true }
                            Button { text: player.pausado ? "▶" : "⏸"; Accessible.name: player.pausado ? "Reproduzir" : "Pausar"; onClicked: backend.alternar_pausa() }
                            Button { text: "Voltar ao vídeo"; onClicked: backend.voltar_ao_player() }
                            Button { text: "⏹"; Accessible.name: "Parar"; onClicked: backend.parar() }
                        }
                    }
                }

                // Right side panel (recommendations / lateral) in player mode
                Rectangle {
                    visible: modoPlayer && !backend.tela_cheia
                    Layout.preferredWidth: 360
                    Layout.minimumWidth: 260
                    Layout.fillHeight: true
                    color: tema.surface2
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
                                height: 92
                                radius: 8
                                color: lma.containsMouse ? tema.cardHover : tema.card
                                border.color: corBorda()
                                RowLayout {
                                    anchors.fill: parent; anchors.margins: 6; spacing: 8
                                    Rectangle {
                                        width: 120; height: 68; radius: 6; color: tema.thumb; clip: true
                                        Image { anchors.fill: parent; source: modelData.miniatura || ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                                        Rectangle {
                                            anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 4
                                            radius: 4; color: "#cc000000"; visible: !!modelData.duracao
                                            implicitWidth: durL.implicitWidth + 6; implicitHeight: durL.implicitHeight + 2
                                            Label { id: durL; anchors.centerIn: parent; text: modelData.duracao || ""; color: "white"; font.pixelSize: 10 }
                                        }
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        Label { text: modelData.titulo || ""; color: corTexto(); wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; Layout.fillWidth: true; font.pixelSize: 12 }
                                        Label { text: modelData.canal || ""; color: corMeta(); elide: Text.ElideRight; Layout.fillWidth: true; font.pixelSize: 11 }
                                        Label { text: modelData.retomar || ""; color: corAcento(); visible: !!modelData.retomar; font.pixelSize: 10 }
                                    }
                                    ToolButton {
                                        text: "+"
                                        Accessible.name: "Adicionar à fila"
                                        visible: lma.containsMouse || hovered
                                        onClicked: backend.adicionar_fila(modelData.id || "")
                                        ToolTip.visible: hovered; ToolTip.text: "Assistir depois"
                                    }
                                }
                                MouseArea { id: lma; anchors.fill: parent; hoverEnabled: true; z: -1; onClicked: { win.salvarScroll(); backend.abrir_video(modelData.url||"", modelData.titulo||"", modelData.canal||"") } }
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
        width: 460
        padding: 16
        onOpened: backend.definir_popup_aberto(true)
        onClosed: backend.definir_popup_aberto(false)
        background: Rectangle { color: tema.card; border.color: corBorda(); radius: 10 }
        ColumnLayout {
            anchors.fill: parent
            spacing: 10
            RowLayout {
                Layout.fillWidth: true
                Label { text: "Filtros de busca"; color: corTexto(); font.bold: true; font.pixelSize: 16; Layout.fillWidth: true }
                Label {
                    visible: (filtros.ativos || 0) > 0
                    text: (filtros.ativos || 0) + " ativo(s)"
                    color: corAcento()
                    font.pixelSize: 12
                }
            }
            GridLayout {
                columns: 2
                columnSpacing: 8; rowSpacing: 8
                Label { text: "Duração"; color: corMeta() }
                ComboBox { model: filtros.duracoes || []; currentIndex: filtros.duracao_indice || 0; implicitContentWidthPolicy: ComboBox.WidestText; onActivated: { var vals=["any","short","medium","long"]; backend.definir_filtro_duracao(vals[currentIndex]||"any") } }
                Label { text: "Data"; color: corMeta() }
                ComboBox { model: filtros.periodos || []; currentIndex: filtros.periodo_indice || 0; implicitContentWidthPolicy: ComboBox.WidestText; onActivated: { var vals=["any","hour","day","week","month"]; backend.definir_filtro_periodo(vals[currentIndex]||"any") } }
                Label { text: "Definição"; color: corMeta() }
                ComboBox { model: filtros.definicoes || []; currentIndex: filtros.definicao_indice || 0; implicitContentWidthPolicy: ComboBox.WidestText; onActivated: { var vals=["any","high","standard"]; backend.definir_filtro_definicao(vals[currentIndex]||"any") } }
            }
            CheckBox { id: chkAoVivo; text: "Ao vivo"; checked: !!filtros.ao_vivo; onToggled: backend.definir_filtro_ao_vivo(chkAoVivo.checked) }
            CheckBox { id: chkComLegendas; text: "Com legendas/CC"; checked: !!filtros.legenda; onToggled: backend.definir_filtro_legenda(chkComLegendas.checked) }
            CheckBox { id: chkIncorporavel; text: "Incorporável"; checked: !!filtros.incorporavel; onToggled: backend.definir_filtro_incorporavel(chkIncorporavel.checked) }
            RowLayout {
                Layout.fillWidth: true
                Button {
                    text: "Limpar filtros"
                    enabled: (filtros.ativos || 0) > 0
                    onClicked: {
                        backend.definir_filtro_ordem("relevance")
                        backend.definir_filtro_tipo("video")
                        backend.definir_filtro_duracao("any")
                        backend.definir_filtro_periodo("any")
                        backend.definir_filtro_definicao("any")
                        backend.definir_filtro_ao_vivo(false)
                        backend.definir_filtro_legenda(false)
                        backend.definir_filtro_incorporavel(false)
                    }
                }
                Item { Layout.fillWidth: true }
                Button { text: "Fechar"; onClicked: filtrosPopup.close() }
            }
        }
    }

    // Generic dialog overlay
    Rectangle {
        parent: Overlay.overlay
        anchors.fill: parent
        visible: dialogoAberto !== ""
        color: tema.overlay
        z: 100
        MouseArea { anchors.fill: parent; onClicked: backend.fechar_dialogo() }

        Rectangle {
            id: dialogCard
            width: Math.min(parent.width - 80, 760)
            height: Math.min(parent.height - 80, dialogContent.implicitHeight + 40)
            anchors.centerIn: parent
            radius: 10
            color: tema.card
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
                    ScrollView {
                        id: diagScroll
                        visible: dialogoAberto === "diagnostico"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 320
                        clip: true
                        ScrollBar.vertical.policy: ScrollBar.AsNeeded
                        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
                        background: Rectangle { color: tema.thumb; border.color: corBorda(); radius: 6 }
                        TextArea {
                            width: diagScroll.availableWidth
                            readOnly: true
                            text: dialogo.texto || ""
                            color: corTexto()
                            background: Rectangle { color: "transparent" }
                            padding: 8
                            wrapMode: TextArea.Wrap
                        }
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
                        CheckBox { id: chkAutoplayConfig; text: "Autoplay"; checked: !!player.autoplay; onToggled: backend.definir_autoplay(chkAutoplayConfig.checked) }
                        CheckBox { id: chkSponsorBlockConfig; text: "SponsorBlock"; checked: !!player.sponsorblock; onToggled: backend.alternar_sponsorblock() }
                    }
                    RowLayout {
                        visible: dialogoAberto === "config"
                        Button { text: "Salvar região/idioma"; onClicked: { var r=(dialogo.regioes||[])[comboRegiao.currentIndex]; var i=(dialogo.idiomas||[])[comboIdioma.currentIndex]; backend.salvar_regiao_idioma((r&&r.codigo)||dialogo.regiao_atual||"BR", (i&&i.codigo)||dialogo.idioma_atual||"pt_BR") } }
                        Button { text: "Gerenciar inscrições"; onClicked: backend.abrir_gerenciar_inscricoes() }
                        Button { text: "Abrir pasta de config"; onClicked: backend.abrir_pasta_config() }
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
                                color: tema.input
                                border.width: feedInput.activeFocus ? 2 : 1
                                border.color: feedInput.activeFocus ? corAcento() : corBorda()
                            }
                        }
                        Button { text: "Adicionar"; onClicked: { backend.adicionar_inscricao_dialogo(feedInput.text); } }
                    }
                    Label { visible: dialogoAberto === "inscricoes"; text: dialogo.status || ""; color: dialogo.status_erro ? tema.danger : corMeta(); wrapMode: Text.Wrap; Layout.fillWidth: true }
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
                            model: ["Vídeo (mp4)", "Áudio (mp3)"]
                            currentIndex: (dialogo.modo === "audio") ? 1 : 0
                            onActivated: backend.definir_download_modo(currentIndex === 1 ? "audio" : "video")
                        }
                    }
                    RowLayout {
                        visible: dialogoAberto === "download"
                        spacing: 8
                        Label { text: "Qualidade"; color: corTexto(); Layout.preferredWidth: 90 }
                        ComboBox {
                            id: comboDownloadQualidade
                            Layout.fillWidth: true
                            enabled: (dialogo.modo !== "audio")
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
                                backend.definir_download_qualidade(vals[currentIndex] || "720");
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
                            text: dialogo.destino || ""
                            color: corTexto()
                            placeholderTextColor: corMeta()
                            selectionColor: corAcento()
                            selectedTextColor: "#ffffff"
                            background: Rectangle { implicitHeight: 36; radius: 8; color: tema.input; border.width: campoDownloadDestino.activeFocus ? 2 : 1; border.color: campoDownloadDestino.activeFocus ? corAcento() : corBorda() }
                            onEditingFinished: backend.definir_download_destino(text)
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
                            text: dialogo.em_andamento ? "Baixando..." : "Iniciar download"
                            enabled: !(dialogo.em_andamento)
                            onClicked: {
                                backend.definir_download_destino(campoDownloadDestino.text);
                                backend.iniciar_download();
                            }
                        }
                        Button {
                            text: "Abrir pasta"
                            onClicked: {
                                backend.definir_download_destino(campoDownloadDestino.text);
                                backend.abrir_pasta_download();
                            }
                        }
                        Label { text: dialogo.em_andamento ? "O download continua em segundo plano." : ""; color: corMeta(); Layout.fillWidth: true; wrapMode: Text.Wrap }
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
        parent: Overlay.overlay
        visible: false
        z: 200
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 24
        anchors.bottomMargin: 24
        radius: 8
        color: tema.toast
        border.color: corBorda()
        implicitWidth: toastLabel.implicitWidth + 24
        implicitHeight: toastLabel.implicitHeight + 16
        Label { id: toastLabel; anchors.centerIn: parent; text: backend.toast_texto; color: corTexto() }
        Timer { id: toastTimer; interval: 3000; onTriggered: toastBox.visible = false }
    }
}
