// **El editor del lienzo del iPad**, a pantalla completa (el «pin sin
// bordes» de Windows): el lienzo llena el visor y encima flotan la barra
// comun de los visores (`BarraVisorIPad`), la barra de herramientas,
// centrada arriba, y el panel de estilo a la izquierda, como en Windows y
// en el Mac (`EditorLienzoView`).
//
// Que lienzo se abre:
// - `mensaje` es un `DIBUJO`: ese (`Nucleo.editarLienzo`);
// - `mensaje` es una `IMAGEN`, o `foto` es la foto de un mensaje del chat:
//   el lienzo de esa foto, como el movil y Windows (`asegurarLienzoDeFoto`:
//   el que ya tenga o uno nuevo con la foto dentro);
// - `foto` suelta (no es de ningun mensaje): un lienzo nuevo en el chat con
//   la foto puesta de imagen, para anotarla;
// - nada: un lienzo nuevo en el chat («Lienzo nuevo» del Mac).
//
// **El fondo fijo** (`FondoLienzo.swift`): el dibujo de una hoja-pagina del
// proyecto (la `PAGINA` del chat, que llega como el `DIBUJO` de su
// referencia con el id de la pagina) se abre encima de su pagina del PDF,
// como en Windows y el Mac; y quien lo abra puede dar otro (`fondo:`).
//
// Abrir el editor (leer el `.excalidraw`) va fuera del hilo principal. Se
// guarda solo, 1 s despues del ultimo cambio, al cerrar y al irse la app al
// fondo.

import PhotosUI
import PixPinCore
import SwiftUI
import UIKit

public struct EditorLienzoIPad: View {
    let almacen: Almacen
    let chat: String
    let mensaje: MensajeChat?
    let foto: URL?
    /// Un fondo fijo para el lienzo (una pagina de PDF, una foto) que no se
    /// mueve ni se guarda en el dibujo.
    let fondo: FuenteFondoLienzo?

    @StateObject private var carga = CargaLienzoIPad()
    @StateObject private var sinLienzo = QuietudDelVisor()
    /// La navegacion de ESTA ventana (con Stage Manager cada una lleva la suya).
    @EnvironmentObject private var nav: Navegacion
    @Environment(\.horizontalSizeClass) private var clase

    public init(almacen: Almacen, chat: String, mensaje: MensajeChat?, foto: URL?,
                fondo: FuenteFondoLienzo? = nil) {
        self.almacen = almacen; self.chat = chat; self.mensaje = mensaje; self.foto = foto
        self.fondo = fondo
    }

    public var body: some View {
        ZStack(alignment: .top) {
            switch carga.estado {
            case .cargando:
                Color(uiColor: .secondarySystemBackground).ignoresSafeArea()
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            case let .fallo(texto):
                Color(uiColor: .secondarySystemBackground).ignoresSafeArea()
                VStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle").font(.largeTitle).foregroundStyle(.secondary)
                    Text("No se pudo abrir el lienzo").font(.headline)
                    Text(texto).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
                }
                .padding()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            case let .listo(modelo):
                EditorLienzoVistaIPad(modelo: modelo)
                    .onAppear {
                        if modelo.alCerrar == nil { modelo.alCerrar = { [nav] in nav.cerrarVisor() } }
                        // La zona vinculada: su sublienzo en este visor.
                        if modelo.alSeguirEnlace == nil {
                            modelo.alSeguirEnlace = { [nav, chat] m in nav.abrir(.lienzo(chat: chat, mensaje: m, foto: nil)) }
                        }
                    }
            }
            // El lienzo tiene su ☀/☾, y no sigue al modo noche comun.
            BarraVisorIPad(tipo: "Lienzo", icono: "scribble.variable", titulo: carga.titulo ?? tituloDePartida,
                           formato: formatoDeFoto,
                           nocheEnMas: false,
                           masOpciones: masCompacto) {
                if case let .listo(modelo) = carga.estado {
                    if let salto = SaltosDeLienzo.vuelta(a: modelo.referencia) {
                        // Del sublienzo de una zona, al lienzo de donde salio.
                        Button {
                            modelo.guardarAhora(terminarTexto: true)
                            SaltosDeLienzo.quitar(salto)
                            nav.abrir(.lienzo(chat: salto.chat, mensaje: salto.origen, foto: nil))
                        } label: {
                            if clase == .compact {
                                IconoDeBarra("arrow.uturn.backward")
                            } else {
                                Label("Volver a «\(salto.titulo)»", systemImage: "arrow.uturn.backward")
                            }
                        }
                        .help("Volver a «\(salto.titulo)»")
                    }
                    if clase == .compact {
                        // En el iPhone, tres (caben con el nombre); lo demas, en «⋯».
                        SoloEditando(modelo: modelo) {
                            Menu { MenuFigurasLienzo.opciones(modelo) } label: { IconoDeBarra("square.on.circle") }
                                .accessibilityLabel("Figuras")
                        }
                        Button { modelo.vista?.encajar() } label: { IconoDeBarra("viewfinder") }
                            .accessibilityLabel("Ver todo el dibujo")
                        Button { modelo.compartir() } label: { IconoDeBarra("square.and.arrow.up") }
                            .accessibilityLabel("Compartir")
                    } else {
                        // El cuaderno (Windows 1ba5eebe, Mac 6526b84).
                        MenuCuadernoLienzo(modelo: modelo)
                        // Las pegatinas de comentario (Mac 8a26e9d).
                        if let capa = modelo.vista?.capaPegatinas { BotonPegatinas(capa: capa) }
                        Button { modelo.vista?.encajar() } label: {
                            Image(systemName: "arrow.up.left.and.arrow.down.right")
                        }
                        .help("Ver todo el dibujo")
                        SoloEditando(modelo: modelo) { BotonDedoLienzo(modelo: modelo) }
                        Button { modelo.compartir() } label: { Image(systemName: "square.and.arrow.up") }
                            .help("Compartir…")
                    }
                }
            }
            .modifier(SeVaCon(quietud: quietudDelLienzo, conElReloj: true))
        }
        .task {
            LienzoDelIPad.activar()
            await carga.abrir(almacen: almacen, chat: chat, mensaje: mensaje, foto: foto, fondo: fondo)
        }
        .task {
            // Lo que llega de otro aparato con el lienzo delante.
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                if case let .listo(modelo) = carga.estado { modelo.traerDelDisco() }
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: UIApplication.didEnterBackgroundNotification)) { _ in
            if case let .listo(modelo) = carga.estado { modelo.guardarAhora(terminarTexto: false) }
        }
        .onReceive(NotificationCenter.default.publisher(for: .pindeskTrazosDeOtro)) { _ in
            if case let .listo(modelo) = carga.estado { modelo.traerDelDisco() }
        }
        .onReceive(NotificationCenter.default.publisher(for: .pindeskVisorSeEsconde)) { _ in
            if case let .listo(modelo) = carga.estado { modelo.guardarAhora(terminarTexto: true) }
        }
        .onDisappear { carga.cerrar() }
        .onAppear { if case let .listo(modelo) = carga.estado { modelo.editor.alFrente() } }
    }

    /// Lo de vez en cuando en el iPhone, en «⋯»: la tabla, el cuaderno, las
    /// pegatinas y el papel.
    private var masCompacto: AnyView? {
        guard case let .listo(modelo) = carga.estado else { return nil }
        if clase != .compact {
            // En el iPad lo demas va a la vista; el tono, en «⋯» como en todos.
            return modelo.fondo == nil ? AnyView(BotonPapelLienzo(modelo: modelo, enMenu: true)) : nil
        }
        return AnyView(Group {
            SoloEditando(modelo: modelo) {
                Button { modelo.pedirTablaEnBlanco() } label: { Label("Tabla", systemImage: "tablecells") }
            }
            MenuCuadernoLienzo(modelo: modelo, enMenu: true)
            if let capa = modelo.vista?.capaPegatinas { BotonPegatinas(capa: capa, enMenu: true) }
            // En el iPhone no hay Pencil: el dedo pinta siempre.
            if !DedoSinLapiz.esTelefono {
                SoloEditando(modelo: modelo) { BotonDedoLienzo(modelo: modelo, enMenu: true) }
            }
            if modelo.fondo == nil { BotonPapelLienzo(modelo: modelo, enMenu: true) }
        })
    }

    /// La quietud del lienzo abierto (antes de abrirse, una que no se mueve).
    private var quietudDelLienzo: QuietudDelVisor {
        if case let .listo(m) = carga.estado { return m.quietud }
        return sinLienzo
    }

    /// Anotando una foto, su formato (PNG, JPG…) en la barra; en un lienzo,
    /// nil: su icono de siempre.
    private var formatoDeFoto: String? {
        let nombre = foto?.lastPathComponent ?? carga.titulo ?? tituloDePartida
        let fotos: Set = ["png", "jpg", "jpeg", "heic", "heif", "gif", "webp", "tif", "tiff", "bmp"]
        return fotos.contains((nombre as NSString).pathExtension.lowercased()) ? nombre : nil
    }

    private var tituloDePartida: String {
        if let m = mensaje, !m.nombre.isEmpty { return m.nombre }
        if let foto { return foto.lastPathComponent }
        return "Lienzo nuevo"
    }
}

/// Abre (o crea) el lienzo fuera del hilo principal y lo tiene mientras el
/// visor vive.
@MainActor
final class CargaLienzoIPad: ObservableObject {
    enum Estado {
        case cargando
        case listo(ModeloEditorLienzo)
        case fallo(String)
    }

    @Published private(set) var estado: Estado = .cargando
    @Published private(set) var titulo: String?
    /// Ya se pidio abrir: volver a aparecer no crea otro lienzo nuevo.
    private var pedido = false

    func abrir(almacen: Almacen, chat: String, mensaje: MensajeChat?, foto: URL?,
               fondo fondoPedido: FuenteFondoLienzo? = nil) async {
        guard !pedido else { return }
        pedido = true
        let nucleo = almacen.nucleo
        // 1. Que dibujo: el del mensaje, el de su foto o uno nuevo.
        var referencia: String?
        var nombre = mensaje?.nombre ?? ""
        var fotoSuelta: URL?
        var fuenteFondo = fondoPedido
        if let m = mensaje, m.clase == "DIBUJO", let r = m.referencia, !r.isEmpty {
            referencia = r
            if fuenteFondo == nil {
                // El dibujo de una hoja-pagina: se abre sobre su pagina.
                let id = m.id
                let hoja = await Task.detached(priority: .userInitiated) {
                    try? nucleo.hojaDePagina(chat: chat, id: id)
                }.value ?? nil
                if let hoja, CargaLienzoIPad.esSuDibujo(hoja.dibujo, r) {
                    fuenteFondo = FuenteFondoLienzo.de(hoja)
                }
            }
        } else if let m = mensaje ?? fotoDelChat(foto, almacen: almacen, chat: chat), m.clase == "IMAGEN" {
            let id = m.id
            var fichero = foto
            if fichero == nil, let r = m.ruta { fichero = await almacen.url(deRuta: r, en: chat) }
            let medir = fichero
            referencia = await Task.detached(priority: .userInitiated) {
                Self.asegurarLienzo(nucleo: nucleo, chat: chat, id: id, foto: medir)
            }.value
            if nombre.isEmpty { nombre = m.nombre }
            if referencia == nil { fotoSuelta = foto }
        } else {
            fotoSuelta = foto
        }
        if referencia == nil {
            guard let nuevo = await almacen.crearLienzo(en: chat), let r = nuevo.referencia else {
                estado = .fallo(almacen.error ?? "No se pudo crear el lienzo en este chat.")
                return
            }
            referencia = r
            if nombre.isEmpty { nombre = nuevo.nombre }
        }
        guard let referencia else { return }
        // 2. Abrirlo para editar, con sus fotos (y la suelta dentro).
        let hecho = await Task.detached(priority: .userInitiated) { () -> Result<(EditorLienzo, [UInt64: URL]), Error> in
            do {
                let editor = try nucleo.editarLienzo(chat: chat, dibujo: referencia)
                var fotos: [UInt64: URL] = [:]
                // `imagenes()` es lo que habia al abrir: la recien puesta se
                // apunta aqui (si no, sale como un cuadro gris).
                if let fotoSuelta, let f = try CargaLienzoIPad.ponerFoto(fotoSuelta, en: editor) {
                    fotos[f.idObjeto] = URL(fileURLWithPath: f.ruta)
                }
                for f in editor.imagenes() { fotos[f.idObjeto] = URL(fileURLWithPath: f.ruta) }
                return .success((editor, fotos))
            } catch {
                return .failure(error)
            }
        }.value
        switch hecho {
        case let .success((editor, fotos)):
            let t = nombre.isEmpty ? (fotoSuelta?.lastPathComponent ?? "Lienzo") : nombre
            titulo = t
            let modelo = ModeloEditorLienzo(editor: editor, referencia: referencia, fotos: fotos,
                                            nucleo: nucleo, titulo: t,
                                            fondo: fuenteFondo.flatMap { FondoLienzo($0) }, chat: chat)
            if fotoSuelta != nil {
                // Con la foto puesta, a anotarla con el lapiz; y la foto se
                // guarda ya (el editor sabe que tiene cambios sin guardar).
                modelo.elegir("lapiz")
                modelo.guardarAhora(terminarTexto: false)
            }
            editor.alFrente()
            // Se abre para mirarlo: las herramientas las saca el lapiz del riel
            // (las capturas de la CI lo piden ya editando).
            modelo.editando = UserDefaults.standard.bool(forKey: "PixPinEditar")
            if modelo.editando, let modo = UserDefaults.standard.string(forKey: "PixPinModo") {
                // El punto del estilo solo sale con algo que dibuje.
                if ["letra", "grosor", "numeros"].contains(modo) { modelo.elegir("lapiz") }
                if modo == "piezas" {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { modelo.panelDePiezas = true }
                }
            }
            estado = .listo(modelo)
        case let .failure(e):
            estado = .fallo("\(e)")
        }
    }

    /// Si `dibujo` (el de la hoja-pagina: su id o su fichero) es el lienzo
    /// `referencia`, o la hoja aun no tenia ninguno apuntado.
    nonisolated static func esSuDibujo(_ dibujo: String?, _ referencia: String) -> Bool {
        guard let dibujo, !dibujo.isEmpty else { return true }
        let fichero = (dibujo as NSString).lastPathComponent
        return fichero == referencia || (fichero as NSString).deletingPathExtension == referencia
    }

    /// El lienzo de la foto `id`, con su medida leida por ImageIO: un GIF,
    /// un TIFF o un HEIC no los mide el nucleo, y sin su lienzo cada
    /// apertura dejaba otro dibujo en el chat. `nil` si no se pudo.
    nonisolated static func asegurarLienzo(nucleo: Nucleo, chat: String, id: String, foto: URL?) -> String? {
        guard let foto, let m = Miniaturas.medidaDeCabecera(foto) else {
            return try? nucleo.asegurarLienzoDeFoto(chat: chat, id: id)
        }
        return try? nucleo.asegurarLienzoDeFotoMedida(chat: chat, id: id,
                                                      ancho: UInt32(m.width), alto: UInt32(m.height))
    }

    /// El mensaje `IMAGEN` del chat (de lo cargado) cuyo fichero es `foto`.
    private func fotoDelChat(_ foto: URL?, almacen: Almacen, chat: String) -> MensajeChat? {
        guard let foto else { return nil }
        let buscada = foto.standardizedFileURL.path
        return almacen.mensajes[chat]?.last { m in
            guard m.clase == "IMAGEN", let r = m.ruta,
                  let u = almacen.urlResuelta(deRuta: r, en: chat) else { return false }
            return u.standardizedFileURL.path == buscada
        }
    }

    /// **La foto como imagen del lienzo**, a su tamano (un pixel, una
    /// unidad del mundo) desde (0, 0), como al abrir una foto en Windows.
    @discardableResult
    nonisolated static func ponerFoto(_ url: URL, en editor: EditorLienzo) throws -> ImagenDelLienzo? {
        guard let png = ImagenPegadaLienzo.png(de: .fichero(url)),
              let tam = ImagenPegadaLienzo.tamano(de: png) else { return nil }
        // `pegarImagen` reduce lo que no cabe en el 80 % de lo visible: se le
        // da una vista donde cabe entera.
        return try editor.pegarImagen(png: png, centroX: Float(tam.width / 2), centroY: Float(tam.height / 2),
                                      anchoVista: Float(tam.width / 0.8) + 1, altoVista: Float(tam.height / 0.8) + 1)
    }

    func cerrar() {
        if case let .listo(modelo) = estado { modelo.cerrar() }
    }
}

/// La vista de UIKit dentro de SwiftUI.
struct LienzoEditableIPad: UIViewRepresentable {
    let modelo: ModeloEditorLienzo

    func makeUIView(context: Context) -> VistaEditorLienzoIPad {
        VistaEditorLienzoIPad(modelo: modelo)
    }

    func updateUIView(_ vista: VistaEditorLienzoIPad, context: Context) {}
}

/// **El editor**: el lienzo llena el visor y encima flotan la barra de
/// herramientas, centrada arriba bajo la barra del visor, y el panel de
/// estilo a la izquierda.
struct EditorLienzoVistaIPad: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    /// El boton de pantalla completa (anotando un pin no: tiene sus mandos).
    var conLimpio = true
    /// La foto elegida con el boton de imagen (el selector de Fotos).
    @State private var fotoElegida: PhotosPickerItem?
    /// Lo que ocupa arriba la barra comun del visor.
    static let bajoLaBarraDelVisor: CGFloat = 58
    @Environment(\.horizontalSizeClass) private var clase

    var body: some View {
        GeometryReader { geo in
            // En el iPhone la barra va mas pegada al borde (cabe mas).
            let borde = clase == .compact ? 8 : MedidasBarraLienzo.distanciaBorde
            // En el iPhone las figuras van arriba, en la barra del visor (Android).
            let botones = clase == .compact ? BotonBarraLienzo.barraIPad.filter { $0 != .figuras } : BotonBarraLienzo.barraIPad
            let corte = BotonBarraLienzo.cortePara(ancho: geo.size.width - 2 * MedidasBarraLienzo.distanciaBorde,
                                                   en: botones)
            let filas: CGFloat = corte < botones.count ? 2 : 1
            let arriba = AltoBarraVisor.bajo(clase)
            ZStack(alignment: .top) {
                LienzoEditableIPad(modelo: modelo)
                    .ignoresSafeArea()
                if modelo.desplegado != nil {
                    // Un toque fuera del desplegable lo cierra.
                    Color.black.opacity(0.001)
                        .onTapGesture { modelo.desplegado = nil }
                }
                if !modelo.editando {
                    // Mirando no hay barra: la saca el lapiz del riel.
                    EmptyView()
                } else if clase == .compact {
                    // En el iPhone, abajo, al alcance del pulgar (Android).
                    BarraHerramientasLienzo(modelo: modelo, botones: botones, corte: corte,
                                            ancho: geo.size.width - 2 * borde)
                        .padding(.horizontal, borde)
                        .padding(.bottom, 6)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                        .modifier(SeVaCon(quietud: modelo.quietud))
                } else {
                    BarraHerramientasLienzo(modelo: modelo, botones: botones, corte: corte,
                                            ancho: geo.size.width - 2 * borde)
                        .padding(.top, arriba)
                        .padding(.horizontal, borde)
                        .modifier(SeVaCon(quietud: modelo.quietud))
                }
                let altoDeBarra: CGFloat = modelo.editando
                    ? filas * (MedidasBarraLienzo.lado + 2 * MedidasBarraLienzo.relleno) : 0
                let juntoALaBarra: CGFloat = (clase == .compact ? 14 : arriba + 14) + altoDeBarra
                PistaDeHerramienta(modelo: modelo)
                    .padding(.horizontal, 16)
                    .padding(clase == .compact ? .bottom : .top, juntoALaBarra)
                    .frame(maxHeight: .infinity, alignment: clase == .compact ? .bottom : .top)
                // Vinculando: que toca y la modalidad, en el sitio de la pista.
                if modelo.editando {
                    BarraDeVinculosSiToca(modelo: modelo, vinculos: modelo.vinculos)
                        .padding(clase == .compact ? .bottom : .top, juntoALaBarra)
                        .frame(maxHeight: .infinity, alignment: clase == .compact ? .bottom : .top)
                        .zIndex(2)
                }
                // **El punto del estilo**, a la izquierda: su color y su
                // grosor, y desplegado sus propiedades.
                if modelo.editando, modelo.hayElegidos || !HerramientaLienzo.sinEstilo.contains(modelo.herramienta) {
                    EstiloEnSuPunto(modelo: modelo, alto: geo.size.height, arriba: clase == .compact ? arriba : arriba + altoDeBarra,
                                    abajo: clase == .compact ? BarrasDeTinta.abajo(compacto: true, anotando: true) : 24)
                        .modifier(SeVaCon(quietud: modelo.quietud))
                        .zIndex(2)
                }
                if let error = modelo.error {
                    Text(error).font(.caption).foregroundStyle(.red).lineLimit(2)
                        .padding(8)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                        .allowsHitTesting(false)
                }
                AtajosLienzo(modelo: modelo)
                // El cuaderno: «Hoja n de m» abajo en el centro (en el
                // iPhone, encima de la barra de herramientas).
                if let h = modelo.hojaDelCuaderno {
                    PastillaDelCuaderno(modelo: modelo, hoja: h)
                        .padding(.bottom, clase == .compact && modelo.editando
                                 ? 16 + filas * (MedidasBarraLienzo.lado + 2 * MedidasBarraLienzo.relleno) : 18)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                        .modifier(SeVaCon(quietud: modelo.quietud))
                }
                // El riel (marcador, lapiz y marco), a media altura del canto
                // derecho, como en todos los visores.
                RielMarcasLienzo(modelo: modelo)
                    .rielCentrado(margen: 60)
                    .modifier(SeVaCon(quietud: modelo.quietud))
            }
        }
        // Mirando, el boton de verlo entero y limpio.
        .overlay {
            if conLimpio {
                BotonDeLimpio(quietud: modelo.quietud, puede: !modelo.editando && modelo.poniendoMarca == nil, opciones: rapidas)
            }
        }
        .overlayPreferenceValue(AnclasGruposLienzo.self) { anclas in
            MenuGrupoLienzo(modelo: modelo, anclas: anclas)
        }
        .photosPicker(isPresented: $modelo.pidiendoImagen, selection: $fotoElegida, matching: .images)
        .onChange(of: fotoElegida) { _, item in
            guard let item else { return }
            fotoElegida = nil
            Task {
                if let datos = try? await item.loadTransferable(type: Data.self) {
                    modelo.vista?.meterImagen(datos)
                }
            }
        }
    }
}

/// **Lo que ocupa arriba la barra comun de los visores** (`BarraVisorIPad`):
/// una fila en los dos.
enum AltoBarraVisor {
    static let entera: CGFloat = 58
    static let compacta: CGFloat = 52

    static func bajo(_ clase: UserInterfaceSizeClass?) -> CGFloat {
        clase == .compact ? compacta : entera
    }

    /// Lo que crece en el iPhone (para sumarlo a los margenes de siempre).
    static func extra(_ clase: UserInterfaceSizeClass?) -> CGFloat {
        bajo(clase) - entera
    }
}

extension EditorLienzoVistaIPad {
    /// Lo del boton de pantalla completa, al tirar de el.
    private var rapidas: [OpcionRapida] {
        var v = [
            OpcionRapida(icono: "pencil.tip", nombre: "Dibujar") { modelo.alternarEdicion() },
            OpcionRapida(icono: "viewfinder", nombre: "Entero") { modelo.vista?.encajar() },
            OpcionRapida(icono: "square.and.arrow.up", nombre: "Compartir") { modelo.compartir() },
        ]
        if modelo.fondo == nil {
            v.append(OpcionRapida(icono: modelo.verOscuro ? "sun.max" : "moon", nombre: modelo.verOscuro ? "Día" : "Noche") {
                modelo.alternarDiaNoche()
            })
        }
        return v
    }
}

/// **Como se usa la herramienta recien elegida**, unos segundos junto a la
/// barra (el globo de Windows, que aqui no hay raton que lo saque).
struct PistaDeHerramienta: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    @State private var texto: String?

    var body: some View {
        ZStack {
            if let texto {
                Text(texto)
                    .font(.footnote)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .cristal()
                    .transition(.opacity)
            }
        }
        .allowsHitTesting(false)
        .task(id: modelo.sePinta ? modelo.herramienta : "") {
            let suya = modelo.sePinta ? HerramientaLienzo.pistas[modelo.herramienta] : nil
            withAnimation(.easeOut(duration: 0.2)) { texto = suya }
            guard suya != nil else { return }
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: 0.3)) { texto = nil }
        }
    }
}

/// Lo de la barra del visor que solo sirve editando.
struct SoloEditando<Contenido: View>: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    @ViewBuilder let contenido: () -> Contenido

    var body: some View {
        if modelo.editando { contenido() }
    }
}

/// **«Dibujar con el dedo»** en la barra del visor (el de Notas): la mano
/// llena, el dedo pinta aunque se use el Apple Pencil.
struct BotonDedoLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    var enMenu = false

    var body: some View {
        Button { modelo.dedoPintaSiempre.toggle() } label: {
            RotuloDeMenu(texto: "Dibujar con el dedo", simbolo: modelo.dedoPintaSiempre ? "hand.draw.fill" : "hand.draw",
                         entero: enMenu)
        }
        .help(modelo.dedoPintaSiempre ? "El dedo pinta (tócalo para que mueva la vista)"
              : "Dibujar con el dedo")
        .accessibilityLabel("Dibujar con el dedo")
    }
}


/// **El menu del cuaderno** (Windows 1ba5eebe, Android 0.209–0.214, Mac
/// 6526b84): «Añadir hoja» y, sobre la hoja que se ve en el centro, subirla,
/// bajarla, su papel (las pautas) y quitarla. Todo con deshacer. Las hojas
/// se pintan debajo de todo con su pauta y su folio (lo hace el nucleo, y
/// tambien al exportar: una pagina por hoja). En el Mac va en el clic
/// derecho; aqui, en la barra (mantener el dedo pinta).
struct MenuCuadernoLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    var enMenu = false

    var body: some View {
        Menu {
            let p = modelo.vista?.centroEnMundo() ?? .zero
            let editor = modelo.editor
            Button {
                _ = editor.anadirHoja(x: Float(p.x), y: Float(p.y))
                hecho()
            } label: { Label(Lengua.t("lienzo-hoja-anadir"), systemImage: "doc.badge.plus") }
            if let h = editor.hojaEn(x: Float(p.x), y: Float(p.y)) {
                Divider()
                Button {
                    _ = editor.moverHoja(id: h.id, delta: -1)
                    hecho()
                } label: { Label(Lengua.t("lienzo-hoja-subir"), systemImage: "arrow.up") }
                    .disabled(h.numero <= 1)
                Button {
                    _ = editor.moverHoja(id: h.id, delta: 1)
                    hecho()
                } label: { Label(Lengua.t("lienzo-hoja-bajar"), systemImage: "arrow.down") }
                    .disabled(h.numero >= h.total)
                Menu {
                    ForEach(pautasDeHoja(), id: \.clave) { pauta in
                        Button {
                            _ = editor.ponerPauta(id: h.id, clave: pauta.clave)
                            hecho()
                        } label: {
                            if pauta.clave == h.pauta {
                                Label(Lengua.t(pauta.nombre), systemImage: "checkmark")
                            } else {
                                Text(Lengua.t(pauta.nombre))
                            }
                        }
                    }
                } label: { Label(Lengua.t("lienzo-hoja-papel"), systemImage: "doc.text") }
                Button(role: .destructive) {
                    _ = editor.quitarHoja(id: h.id)
                    hecho()
                } label: { Label(Lengua.t("lienzo-hoja-quitar"), systemImage: "trash") }
                    .disabled(h.total <= 1)
            }
        } label: {
            RotuloDeMenu(texto: Lengua.t("lienzo-hoja-anadir"), simbolo: "book.pages", entero: enMenu)
        }
        .help(Lengua.t("lienzo-hoja-anadir"))
        .accessibilityLabel(Lengua.t("lienzo-hoja-anadir"))
    }

    private func hecho() {
        modelo.vista?.trasCambio()
        modelo.vista?.cuadernoCambio()
        modelo.refrescarBarra()
    }
}

/// **La pastilla «Hoja n de m»** del cuaderno (Windows 7e14a5c6, el Mac
/// 321c3009): abajo en el centro, con su menu para ir de hoja en hoja e
/// insertar una debajo. Anadir, subir, bajar, el papel y quitar siguen en
/// el menu de las hojas de la barra (sin repetirse aqui).
struct PastillaDelCuaderno: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let hoja: HojaALaVista

    private var vista: VistaEditorLienzoIPad? { modelo.vista }

    var body: some View {
        Menu {
            Button(Lengua.t("cuaderno-primera-hoja")) { vista?.irAHoja(0) }
                .disabled(hoja.indice == 0)
            Button(Lengua.t("cuaderno-ultima-hoja")) { vista?.irAHoja(Int(hoja.total) - 1) }
                .disabled(hoja.indice + 1 >= hoja.total)
            Button(Lengua.t("cuaderno-encajar-hoja")) { vista?.irAHoja(Int(hoja.indice), como: "entera") }
            Divider()
            Button(Lengua.t("cuaderno-insertar-hoja")) {
                if modelo.editor.insertarHojaDebajo(id: hoja.id) != nil {
                    vista?.trasCambio()
                    vista?.cuadernoCambio()
                    vista?.irAHoja(Int(hoja.indice) + 1)
                }
            }
        } label: {
            Text(Lengua.t("cuaderno-hoja-de", ["hoja": Int(hoja.indice) + 1, "total": Int(hoja.total)]))
                .font(.callout.monospacedDigit())
                .foregroundStyle(.primary)
                .padding(.horizontal, 12).padding(.vertical, 6)
                .background(.regularMaterial, in: Capsule())
                .overlay(Capsule().stroke(Color.primary.opacity(0.12)))
        }
        .menuIndicator(.hidden)
        .fixedSize()
        .help("Re Pág / Av Pág, Inicio / Fin")
    }
}

/// **De dia o de noche**, solo este lienzo y solo la vista: el sol si se ve de
/// noche; la luna si no.
struct BotonPapelLienzo: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    let enMenu: Bool

    var body: some View {
        let texto = modelo.verOscuro ? "Modo día" : "Modo noche"
        let icono = modelo.verOscuro ? "sun.max" : "moon"
        Button { modelo.alternarDiaNoche() } label: {
            if enMenu { Label(texto, systemImage: icono) } else { Image(systemName: icono) }
        }
        .help(texto)
        .accessibilityLabel(texto)
    }
}
