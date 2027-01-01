// La barra comun de todos los visores (la de los pines sin bordes de
// Windows y el Mac), **en cristal y sencilla** (Liquid Glass, como las
// barras flotantes de Android): cerrar, el tipo y el nombre, los botones
// propios del visor y «⋯» (modo noche, otra ventana).
// Va flotando arriba y se esconde con un toque en el contenido si el visor
// lo pide.
//
// Todos los visores del iPad la usan, para que se vean igual que en
// Windows: `BarraVisorIPad(tipo:titulo:) { botones propios }`.

import AVKit
import Metal
import PixPinCore
import QuickLook
import SwiftUI

/// El modo noche comun a todos los visores (como en Windows: uno para todos).
@MainActor
public final class ModoNoche: ObservableObject {
    public static let compartido = ModoNoche()
    @Published public var activo: Bool {
        didSet { UserDefaults.standard.set(activo, forKey: "pixpin.modoNoche") }
    }
    /// De noche, los fondos a negro del todo (`NegroPuro`).
    @Published public var negro: Bool {
        didSet {
            guard negro != oldValue else { return }
            NegroPuro.activo = negro
            UserDefaults.standard.set(negro, forKey: NegroPuro.clave)
            // Los que miran la noche (los lienzos) se repintan, y la app.
            if activo { activo = true }
            EstiloAurora.repintar()
        }
    }

    /// Para repintar al cambiar cualquiera de los dos: 0, de dia; 1, de
    /// noche; 2, en negro.
    var tono: Int { activo ? (negro ? 2 : 1) : 0 }

    private init() {
        activo = UserDefaults.standard.bool(forKey: "pixpin.modoNoche")
        negro = NegroPuro.activo
    }
}

/// **El tono de detras de lo que se ve**, el mismo en todos los visores: el
/// blanco del papel (o el gris claro de la mesa, alrededor de las hojas de
/// un PDF y detras de un modelo 3D, que en blanco no se distinguiria) y, de
/// noche, el papel oscuro de los lectores.
enum TonoDelVisor {
    static var oscuro: UIColor { UIColor(cgColor: TonoHojas.papelOscuro.cg) }
    static let papel = UIColor { $0.userInterfaceStyle == .dark ? oscuro : .white }
    static let mesaClara = UIColor(red: 0.949, green: 0.949, blue: 0.969, alpha: 1)
    /// De noche, un punto mas oscura que las hojas, que si no se juntan.
    static var mesaOscura: UIColor { NegroPuro.activo ? .black : UIColor(red: 0.09, green: 0.09, blue: 0.1, alpha: 1) }
    /// La mesa de alrededor de las hojas.
    static let mesa = UIColor { $0.userInterfaceStyle == .dark ? mesaOscura : mesaClara }
    /// El fondo del plano de los puntos: el gris suave del sistema, o negro.
    static let puntos = UIColor {
        $0.userInterfaceStyle == .dark && NegroPuro.activo ? .black : UIColor.secondarySystemBackground.resolvedColor(with: $0)
    }

    static func fondo(noche: Bool) -> Color { Color(uiColor: noche ? oscuro : papel) }

    /// Para borrar el lienzo de Metal (el plano y el 3D).
    static func metal(_ c: UIColor) -> MTLClearColor {
        var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        c.getRed(&r, green: &g, blue: &b, alpha: &a)
        return MTLClearColor(red: Double(r), green: Double(g), blue: Double(b), alpha: 1)
    }
}

/// **La barra de los visores**, igual en todos: los botones propios (dos o
/// tres en el iPhone), **compartir siempre el ultimo** y, en «⋯», lo demas
/// con el modo noche. Dos aspectos:
///
/// - **En el iPhone, una sola fila en todos los visores**: cerrar y una
///   pastilla de cristal con el icono del formato (o el de su clase, si no
///   es un fichero), el nombre (tocarlo lo cambia, si el visor deja), los
///   botones del visor (tres o cuatro `IconoDeBarra`, que quepa el nombre) y
///   «⋯» con todo lo demas.
/// - **En el iPad**, lo mismo repartido a lo ancho: cerrar, el nombre, los
///   botones en su pastilla y «⋯».
public struct BarraVisorIPad<Botones: View, Mas: View>: View {
    let tipo: String
    let icono: String
    let titulo: String
    /// El nombre del fichero (con su extension): pone la pastilla de los
    /// lectores con el icono del formato. Nil, la barra de siempre.
    var archivo: String?
    /// El fichero, solo para su icono (los planos y el 3D).
    var formato: String?
    var alCerrar: (() -> Void)?
    /// Tocar el nombre lo cambia (como en Android); nil, no se toca.
    var alRenombrar: (() -> Void)?
    /// El modo noche en «⋯» (el lienzo lleva ahi el tono de su papel).
    var nocheEnMas = true
    let botones: Botones
    /// Lo de vez en cuando del visor, arriba en «⋯».
    let mas: Mas
    /// Lo mismo sin generico (el plano y el 3D): va en «⋯» antes del modo
    /// noche.
    var masOpciones: AnyView?

    @ObservedObject private var noche = ModoNoche.compartido
    @EnvironmentObject private var nav: Navegacion
    /// «Hablar con el documento», abierto.
    @State private var hablando: DocumentoParaHablar?
    /// Compacto (el iPhone): una fila (la pastilla) o dos (la de siempre).
    @Environment(\.horizontalSizeClass) private var clase
    @Environment(\.colorScheme) private var esquema

    public init(tipo: String, icono: String, titulo: String, archivo: String? = nil, formato: String? = nil,
                alCerrar: (() -> Void)? = nil,
                alRenombrar: (() -> Void)? = nil, nocheEnMas: Bool = true, masOpciones: AnyView? = nil,
                @ViewBuilder botones: () -> Botones, @ViewBuilder mas: () -> Mas) {
        self.tipo = tipo
        self.icono = icono
        self.titulo = titulo
        self.archivo = archivo
        self.formato = formato
        self.alCerrar = alCerrar
        self.alRenombrar = alRenombrar
        self.nocheEnMas = nocheEnMas
        self.masOpciones = masOpciones
        self.botones = botones()
        self.mas = mas()
    }

    public var body: some View {
        GrupoDeCristal(espacio: 8) {
            if clase == .compact {
                pastilla
            } else {
                entera
            }
        }
        .font(.body)
        // La barra va del tono de lo que se ve.
        .modifier(NocheDelVisor(activo: deNoche))
        // La ✕ no va aqui: esta abajo (`CerrarAbajo`).
        .preference(key: ClaveDelCierre.self,
                    value: CierreDelVisor(cerrar: { [nav, alCerrar] in if let alCerrar { alCerrar() } else { nav.cerrarVisor() } },
                                          tono: deNoche ? .dark : esquema))
        .sheet(item: $hablando) { HojaHablarConElDocumento(doc: $0, almacen: EntornoApp.almacenAbierto) }
    }

    private var deNoche: Bool { noche.activo && nocheEnMas && (archivo ?? formato) != nil }

    private var hayBotones: Bool { Botones.self != EmptyView.self }

    /// Si del documento abierto se puede hablar (barato: sin leerlo).
    private var seHabla: Bool {
        guard Disponible.puede(Disponible.asistente) else { return false }
        switch nav.visor {
        case let .documento(url, _, _, _), let .vistaRapida(url): return TextoDelDocumento.seLee(url)
        case let .nota(_, m): return !m.texto.isEmpty
        default: return false
        }
    }

    /// **En el iPad**: una fila de piezas de cristal flotando: dejarlo abierto, el
    /// nombre, los botones propios del visor y «⋯».
    private var entera: some View {
        HStack(spacing: 8) {
            alSalir
            nombre
            Spacer(minLength: 8)
            if hayBotones {
                HStack(spacing: 2) { botones }
                    .menuStyle(.button)
                    .buttonStyle(EstiloDeBarra())
                    .foregroundStyle(Color.primary)
                    .padding(.horizontal, 4)
                    .frame(height: 44)
                    .cristal()
            }
            menuMas
        }
        .padding(.horizontal, 12)
        .padding(.top, 6)
    }

    /// **En el iPhone** (la pastilla de Android): dejarlo abierto
    /// y, en una pastilla, el formato, el nombre, los botones y «⋯».
    private var pastilla: some View {
        HStack(spacing: 8) {
            alSalir
            HStack(spacing: 0) {
                if let f = archivo ?? formato {
                    IconoDeFormato(archivo: f, lado: 28).padding(.trailing, 8)
                } else {
                    Image(systemName: icono).foregroundStyle(Paleta.v2.acento)
                        .frame(width: 28).padding(.trailing, 6)
                }
                textoDelNombre
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .layoutPriority(-1)
                HStack(spacing: 0) { botones }
                    .buttonStyle(.borderless)
                    .labelStyle(.iconOnly)
                    .foregroundStyle(Color.primary)
                    .fixedSize()
                Menu { contenidoMas } label: {
                    IconoDeBarra("ellipsis")
                }
                .accessibilityLabel("Más")
            }
            .padding(.leading, 8)
            .padding(.trailing, 2)
            .frame(height: 44)
            .cristal()
        }
        .padding(.horizontal, 10)
        .padding(.top, 4)
    }

    /// El nombre del documento en negrita; tocarlo lo cambia.
    @ViewBuilder private var textoDelNombre: some View {
        let texto = Text(titulo).font(.subheadline.weight(.semibold)).foregroundStyle(.primary).lineLimit(1)
        if let alRenombrar {
            Button(action: alRenombrar) { texto.contentShape(Rectangle()) }
                .buttonStyle(.plain)
                .accessibilityLabel("\(titulo). Cambiar el nombre")
        } else {
            texto
        }
    }

    /// El tipo y el nombre, en su pastilla (en los lectores, con el icono del
    /// formato y el nombre que se toca para cambiarlo).
    private var nombre: some View {
        HStack(spacing: 8) {
            if let f = archivo ?? formato {
                IconoDeFormato(archivo: f, lado: 28)
            } else {
                Image(systemName: icono).foregroundStyle(Paleta.v2.acento)
            }
            VStack(alignment: .leading, spacing: 0) {
                Text(tipo).font(.caption2).foregroundStyle(.secondary)
                textoDelNombre
            }
            .lineLimit(1)
        }
        .padding(.horizontal, archivo ?? formato == nil ? 14 : 8)
        .padding(.trailing, archivo ?? formato == nil ? 0 : 6)
        .frame(height: 44)
        .cristal()
        .accessibilityElement(children: .combine)
    }

    /// Volver a la app dejandolo abierto, si se puede. (Cerrar, abajo.)
    @ViewBuilder private var alSalir: some View {
        if alCerrar == nil, BotonDejarAbierto<EmptyView>.hace(falta: nav) {
            BotonDejarAbierto(nav: nav) { n in
                Image(systemName: "square.on.square")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Color.primary)
                    .frame(width: 44, height: 44)
                    .contentShape(Circle())
                    .overlay(alignment: .topTrailing) {
                        if n > 1 {
                            Text("\(n)").font(.system(size: 10, weight: .bold).monospacedDigit()).foregroundStyle(.white)
                                .frame(minWidth: 15, minHeight: 15).background(Paleta.v2.acento, in: Circle())
                                .offset(x: -4, y: 6)
                        }
                    }
            }
            .cristal(Circle())
        }
    }

    /// «⋯»: lo del visor, el modo noche y otra ventana.
    @ViewBuilder private var contenidoMas: some View {
        if Disponible.puede(Disponible.asistente) {
            // Hablando, sin dejar de ver el documento.
            Button { AgenteGlobal.compartido.conversar(grande: false) } label: {
                Label("Conversar sobre lo que veo", systemImage: "waveform")
            }
            if seHabla {
                Button { hablando = DocumentoParaHablar.de(nav.visor) } label: {
                    Label("Preguntar al documento", systemImage: "bubble.left.and.text.bubble.right")
                }
            }
            Divider()
        }
        BotonDibujarJuntos(visor: nav.visor)
        mas
        if let masOpciones { masOpciones }
        if Mas.self != EmptyView.self || masOpciones != nil { Divider() }
        if nocheEnMas {
            Button { noche.activo.toggle() } label: {
                Label(noche.activo ? "Modo día" : "Modo noche", systemImage: noche.activo ? "sun.max" : "moon")
            }
            if noche.activo {
                Toggle(isOn: $noche.negro) { Label("Negro puro", systemImage: "moon.stars") }
            }
        }
        // «Abrir en otra ventana» (solo en la principal, con Stage Manager).
        BotonOtraVentana()
    }

    private var menuMas: some View {
        Menu { contenidoMas } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(Color.primary)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
                .cristal(Circle(), interactivo: true)
        }
        .accessibilityLabel("Más")
    }
}

public extension BarraVisorIPad where Mas == EmptyView {
    init(tipo: String, icono: String, titulo: String, archivo: String? = nil, formato: String? = nil,
         alCerrar: (() -> Void)? = nil,
         alRenombrar: (() -> Void)? = nil, nocheEnMas: Bool = true, masOpciones: AnyView? = nil,
         @ViewBuilder botones: () -> Botones) {
        self.init(tipo: tipo, icono: icono, titulo: titulo, archivo: archivo, formato: formato,
                  alCerrar: alCerrar, alRenombrar: alRenombrar, nocheEnMas: nocheEnMas,
                  masOpciones: masOpciones, botones: botones, mas: { EmptyView() })
    }
}

public extension BarraVisorIPad where Botones == EmptyView, Mas == EmptyView {
    init(tipo: String, icono: String, titulo: String, archivo: String? = nil,
         alCerrar: (() -> Void)? = nil,
         alRenombrar: (() -> Void)? = nil) {
        self.init(tipo: tipo, icono: icono, titulo: titulo, archivo: archivo,
                  alCerrar: alCerrar, alRenombrar: alRenombrar,
                  botones: { EmptyView() }, mas: { EmptyView() })
    }
}

/// **Lo que ocupa arriba la pastilla de los lectores** (con `archivo`): una
/// sola fila tambien en el iPhone (como `AltoBarraVisor`).
enum AltoPastillaLector {
    static func bajo(_ clase: UserInterfaceSizeClass?) -> CGFloat {
        clase == .compact ? 52 : 58
    }
}

/// Los botones de la barra del iPad: todos del mismo tamano y del mismo
/// color, los traiga su `IconoDeBarra` o un icono suelto.
struct EstiloDeBarra: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Pieza(etiqueta: configuration.label, pulsado: configuration.isPressed)
    }

    private struct Pieza<E: View>: View {
        let etiqueta: E
        let pulsado: Bool
        @Environment(\.isEnabled) private var vale

        var body: some View {
            etiqueta
                .font(.system(size: 17, weight: .medium))
                .frame(minWidth: 38, minHeight: 38)
                .contentShape(Rectangle())
                .opacity(!vale ? 0.35 : pulsado ? 0.5 : 1)
        }
    }
}

/// **Un boton de la pastilla de los lectores**: el icono, 38 x 38 como los
/// de Android (`IconButton` de 38 dp con el icono de 19), y si hace falta
/// el numerito encima (los comentarios abiertos de una nota). `puesto`, en
/// el acento (lo que esta encendido).
public struct IconoDeBarra: View {
    let simbolo: String
    var puesto = false
    var insignia = 0

    public init(_ simbolo: String, puesto: Bool = false, insignia: Int = 0) {
        self.simbolo = simbolo
        self.puesto = puesto
        self.insignia = insignia
    }

    public var body: some View {
        Image(systemName: simbolo)
            .font(.system(size: 17, weight: .medium))
            .foregroundStyle(puesto ? Paleta.v2.acento : Color.primary)
            .frame(width: 38, height: 38)
            .overlay(alignment: .topTrailing) {
                if insignia > 0 {
                    Text("\(insignia)")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 4)
                        .frame(minWidth: 16, minHeight: 16)
                        .background(Capsule().fill(Paleta.v2.rojo))
                        .offset(x: -2, y: 2)
                }
            }
            .contentShape(Rectangle())
    }
}

/// El rotulo de un menu que va suelto en la barra (su icono) o dentro de
/// «⋯» (con su nombre).
struct RotuloDeMenu: View {
    let texto: String
    let simbolo: String
    var entero = false

    var body: some View {
        if entero { Label(texto, systemImage: simbolo) } else { Image(systemName: simbolo).accessibilityLabel(texto) }
    }
}

/// **El icono del formato**, el mismo en toda la app (el `IconoDeArchivo` de
/// Android y los `.ico` de Windows): una hoja del color de su familia con la
/// esquina doblada y la extension escrita dentro (amarillo y «DWG», rojo y
/// «PDF»...).
struct IconoDeFormato: View {
    /// El nombre del fichero (o su ruta), con la extension.
    let archivo: String
    var lado: CGFloat = 30

    var body: some View {
        let l = logoDeArchivo(nombre: archivo)
        let rotulo = Self.rotulo(archivo, logo: l.rotulo)
        ZStack {
            HojaDoblada().fill(Color(hex: l.color))
            DoblezDeLaHoja().fill(Color.white.opacity(0.38))
            if rotulo.isEmpty {
                Image(systemName: "doc").font(.system(size: lado * 0.36, weight: .semibold))
                    .foregroundStyle(l.textoOscuro ? Color(hex: 0x3A2B00) : Color.white)
                    .padding(.top, lado * 0.14)
            } else {
                Text(rotulo)
                    .font(.system(size: lado * (rotulo.count <= 3 ? 0.33 : 0.27), weight: .bold))
                    .foregroundStyle(l.textoOscuro ? Color(hex: 0x3A2B00) : Color.white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                    .padding(.horizontal, lado * 0.06)
                    .padding(.top, lado * 0.16)
            }
        }
        .frame(width: lado, height: lado)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Formato \(rotulo.isEmpty ? FormatoDeArchivo.familia(de: archivo).nombre : rotulo)")
    }

    /// Lo escrito: la extension en mayusculas, cortada a cuatro letras.
    static func rotulo(_ archivo: String, logo: String = "") -> String {
        let r = FormatoDeArchivo.rotulo(de: archivo)
        return (r.isEmpty ? String(logo.prefix(4)) : r).uppercased()
    }
}

/// La hoja: redondeada, con la esquina de arriba a la derecha cortada.
struct HojaDoblada: Shape {
    static let radio: CGFloat = 0.14
    static let pliegue: CGFloat = 0.3

    func path(in r: CGRect) -> Path {
        let q = r.width * Self.radio, d = r.width * Self.pliegue
        var p = Path()
        p.move(to: CGPoint(x: r.minX + q, y: r.minY))
        p.addLine(to: CGPoint(x: r.maxX - d, y: r.minY))
        p.addLine(to: CGPoint(x: r.maxX, y: r.minY + d))
        p.addLine(to: CGPoint(x: r.maxX, y: r.maxY - q))
        p.addQuadCurve(to: CGPoint(x: r.maxX - q, y: r.maxY), control: CGPoint(x: r.maxX, y: r.maxY))
        p.addLine(to: CGPoint(x: r.minX + q, y: r.maxY))
        p.addQuadCurve(to: CGPoint(x: r.minX, y: r.maxY - q), control: CGPoint(x: r.minX, y: r.maxY))
        p.addLine(to: CGPoint(x: r.minX, y: r.minY + q))
        p.addQuadCurve(to: CGPoint(x: r.minX + q, y: r.minY), control: CGPoint(x: r.minX, y: r.minY))
        p.closeSubpath()
        return p
    }
}

/// El doblez de la esquina.
struct DoblezDeLaHoja: Shape {
    func path(in r: CGRect) -> Path {
        let q = r.width * HojaDoblada.radio * 0.6, d = r.width * HojaDoblada.pliegue
        let x = r.maxX - d, y = r.minY + d
        var p = Path()
        p.move(to: CGPoint(x: x, y: r.minY))
        p.addLine(to: CGPoint(x: x, y: y - q))
        p.addQuadCurve(to: CGPoint(x: x + q, y: y), control: CGPoint(x: x, y: y))
        p.addLine(to: CGPoint(x: r.maxX, y: y))
        p.closeSubpath()
        return p
    }
}

/// **Un color por tipo de archivo** (`ColorDeExtension` de Android): cada
/// familia el suyo, los parecidos (docx, doc, odt...) comparten color.
enum FormatoDeArchivo {
    struct Familia: Equatable {
        let nombre: String
        let color: UInt32
        var textoOscuro = false
    }

    static let pdf = Familia(nombre: "PDF", color: 0xE5484D)
    static let word = Familia(nombre: "Documento", color: 0x2F7BF5)
    static let hoja = Familia(nombre: "Hoja de cálculo", color: 0x2E9E4F)
    static let presentacion = Familia(nombre: "Presentación", color: 0xF2711C)
    static let plano = Familia(nombre: "Plano", color: 0xF5B800, textoOscuro: true)
    static let modelo = Familia(nombre: "Modelo 3D", color: 0x0FA3A3)
    static let imagen = Familia(nombre: "Imagen", color: 0xD6336C)
    static let audio = Familia(nombre: "Audio", color: 0x8E44AD)
    static let video = Familia(nombre: "Vídeo", color: 0x5B3CC4)
    static let comprimido = Familia(nombre: "Comprimido", color: 0x8D6E63)
    static let codigo = Familia(nombre: "Código y web", color: 0x1098AD)
    static let texto = Familia(nombre: "Texto", color: 0x607D8B)
    static let libro = Familia(nombre: "Libro", color: 0x3B5BDB)
    static let aplicacion = Familia(nombre: "Aplicación", color: 0x6CBF5B)
    static let pixpin = Familia(nombre: "PinDesk", color: 0x7048E8)
    /// Los modelos de calculo de estructuras (Windows 0.24.5, Android 0.240).
    static let estructura = Familia(nombre: "Estructura", color: 0x2F9E44)

    private static let porExtension: [String: Familia] = {
        var t: [String: Familia] = [:]
        func poner(_ f: Familia, _ ext: [String]) { for e in ext { t[e] = f } }
        poner(pdf, ["pdf"])
        poner(word, ["doc", "docx", "docm", "dot", "dotx", "odt", "rtf", "pages", "wps"])
        poner(hoja, ["xls", "xlsx", "xlsm", "xlsb", "csv", "tsv", "ods", "numbers"])
        poner(presentacion, ["ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx", "odp", "key"])
        poner(plano, ["dwg", "dxf", "dwf", "dwfx", "dgn", "dwt", "plt", "rvt", "rfa", "ifc", "nwd", "nwc"])
        poner(modelo, ["obj", "stl", "fbx", "3ds", "blend", "skp", "gltf", "glb", "dae", "ply", "step", "stp",
                       "iges", "igs", "3dm", "usdz"])
        poner(imagen, ["jpg", "jpeg", "png", "webp", "gif", "heic", "heif", "bmp", "tif", "tiff", "svg", "psd",
                       "ai", "raw", "dng", "avif", "ico"])
        poner(audio, ["mp3", "m4a", "aac", "wav", "ogg", "oga", "opus", "flac", "amr", "wma", "mid", "midi"])
        poner(video, ["mp4", "mov", "avi", "mkv", "webm", "3gp", "m4v", "wmv", "flv"])
        poner(comprimido, ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"])
        poner(codigo, ["html", "htm", "css", "js", "ts", "json", "xml", "kt", "kts", "java", "py", "c", "h", "cpp",
                       "hpp", "cs", "rs", "go", "sh", "sql", "yml", "yaml", "tex", "m", "ipynb"])
        poner(texto, ["txt", "md", "markdown", "log", "ini", "cfg", "srt", "vtt"])
        poner(libro, ["epub", "mobi", "azw", "azw3", "fb2", "djvu", "cbz", "cbr"])
        poner(aplicacion, ["apk", "aab", "xapk", "apks", "exe", "msi", "dmg", "deb", "appimage"])
        poner(pixpin, ["pindesk", "pixpin", "excalidraw"])
        poner(estructura, ["s2k", "$2k", "e2k", "$et", "f2k", "b2k", "$br", "std", "sdb", "edb", "fdb", "bdb", "rtd"])
        return t
    }()

    /// Para lo que no esta en la tabla: colores que se distinguen de los de
    /// las familias (siempre el mismo para la misma extension).
    private static let resto: [UInt32] = [0x5C7CFA, 0x20C997, 0xFF6B6B, 0xFAB005, 0x845EF7, 0x15AABF, 0xE64980, 0x82C91E]

    /// La extension de `nombre`, en minusculas, o nil si no tiene.
    static func extensionDe(_ nombre: String) -> String? {
        let ultimo = nombre.split(separator: "/").last.map(String.init) ?? nombre
        guard let punto = ultimo.lastIndex(of: ".") else { return nil }
        let ext = ultimo[ultimo.index(after: punto)...].lowercased()
        return ext.isEmpty || ext.count > 10 ? nil : ext
    }

    static func familia(de nombre: String) -> Familia {
        guard let ext = extensionDe(nombre) else { return Familia(nombre: "Archivo", color: 0x868E96) }
        if let f = porExtension[ext] { return f }
        let suma = ext.unicodeScalars.reduce(0) { $0 + Int($1.value) }
        let color = resto[suma % resto.count]
        return Familia(nombre: ext.uppercased(), color: color, textoOscuro: color == 0xFAB005)
    }

    /// Lo que se escribe en el icono: la extension, cortada a 4 letras.
    static func rotulo(de nombre: String) -> String {
        extensionDe(nombre).map { String($0.prefix(4)) } ?? ""
    }
}

// MARK: - Video y audio

/// **Un video o un audio a pantalla completa.**
///
/// El video va **sin la barra de arriba** (el usuario, 24-dic-2026): solo el
/// video. Un toque ensena los mandos del sistema con dos botones sueltos,
/// compartir y cerrar (abajo, como en todos), que se van solos; deslizar hacia abajo tambien cierra.
/// El audio, con los gestos de Android (`PantallaDeAudio`).
public struct VisorMedio: View {
    let url: URL
    let titulo: String
    @State private var reproductor: AVPlayer?
    /// Los dos botones del video, un momento tras tocarlo.
    @State private var conBotones = false
    @State private var turno = 0
    @Environment(\.horizontalSizeClass) private var clase

    private var esAudio: Bool { FormatoDeArchivo.familia(de: url.lastPathComponent) == FormatoDeArchivo.audio }

    public init(url: URL, titulo: String) {
        self.url = url
        self.titulo = titulo
    }

    public var body: some View {
        ZStack(alignment: .top) {
            Color(uiColor: TonoDelVisor.oscuro).ignoresSafeArea()
            if esAudio {
                if let reproductor {
                    ReproductorConPiP(reproductor: reproductor, bajo: AltoPastillaLector.bajo(clase)).ignoresSafeArea()
                } else {
                    PantallaDeAudio(archivo: url.lastPathComponent)
                }
                BarraVisorIPad(tipo: "Audio", icono: "waveform", titulo: titulo,
                               archivo: url.lastPathComponent, nocheEnMas: false) {
                    BotonCompartirArchivo(url: url)
                }
            } else {
                if let reproductor {
                    ReproductorConPiP(reproductor: reproductor, bajo: AltoPastillaLector.bajo(clase),
                                      alTocar: { ensenarBotones() },
                                      alBajar: { Navegacion.compartida.cerrarVisor() })
                        .ignoresSafeArea()
                }
                if conBotones {
                    botones.transition(.opacity)
                    CerrarAbajo { Navegacion.compartida.cerrarVisor() }.transition(.opacity)
                }
            }
        }
        .animation(.easeOut(duration: 0.2), value: conBotones)
        .pantallaCompleta(!esAudio)
        // Siempre en oscuro: los botones, en claro encima.
        .environment(\.colorScheme, .dark)
        .onAppear(perform: empezar)
        .onDisappear {
            turno += 1
            reproductor?.pause()
        }
    }

    private var botones: some View {
        HStack {
            Spacer()
            BotonCompartirArchivo(url: url)
                .buttonStyle(.plain)
                .foregroundStyle(Color.primary)
                .frame(width: 44, height: 44)
                .cristal(Circle())
        }
        .padding(.horizontal, 12)
        .padding(.top, 4)
    }

    private func empezar() {
        if esAudio {
            let r = ReproductorVoz.compartido
            // Si ya sonaba (se abrio desde su burbuja), sigue por donde iba.
            if r.url != url {
                r.alternar(url.path, url: url, titulo: titulo)
            } else if !r.sonando {
                r.seguir()
            }
            // Un formato que el reproductor de la app no conoce.
            if !r.hayAlgo { ponerElDelSistema() }
        } else {
            ReproductorVoz.compartido.pausar()
            ponerElDelSistema()
        }
    }

    private func ponerElDelSistema() {
        guard reproductor == nil else { return }
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        let r = AVPlayer(url: url)
        reproductor = r
        r.play()
    }

    private func ensenarBotones() {
        // Otro toque los esconde, como los mandos del sistema.
        turno += 1
        conBotones.toggle()
        guard conBotones else { return }
        let este = turno
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            MainActor.assumeIsolated { if turno == este { conBotones = false } }
        }
    }
}

/// `AVPlayerViewController` con Picture in Picture encendido.
struct ReproductorConPiP: UIViewControllerRepresentable {
    let reproductor: AVPlayer
    /// Lo que ocupan arriba los botones.
    var bajo: CGFloat = 0
    var alTocar: () -> Void = {}
    /// Deslizar hacia abajo.
    var alBajar: (() -> Void)?

    @MainActor
    final class Manos: NSObject, UIGestureRecognizerDelegate {
        let toque = ToqueQueEnsena()
        var alBajar: (() -> Void)?
        private let bajar = UIPanGestureRecognizer()

        func poner(en v: UIView) {
            toque.poner(en: v)
            bajar.maximumNumberOfTouches = 1
            bajar.cancelsTouchesInView = false
            bajar.addTarget(self, action: #selector(baja(_:)))
            bajar.delegate = self
            v.addGestureRecognizer(bajar)
        }

        /// Hacia abajo y desde el video (abajo esta la barra del tiempo).
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard g === bajar, alBajar != nil, let v = g.view else { return false }
            let p = bajar.velocity(in: v)
            return p.y > 0 && p.y > abs(p.x) * 1.5 && bajar.location(in: v).y < v.bounds.height - 140
        }

        func gestureRecognizer(_ g: UIGestureRecognizer,
                               shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool { true }

        @objc private func baja(_ g: UIPanGestureRecognizer) {
            guard g.state == .ended, let v = g.view else { return }
            if g.translation(in: v).y > 110 || g.velocity(in: v).y > 1100 { alBajar?() }
        }
    }

    func makeCoordinator() -> Manos { Manos() }

    func makeUIViewController(context: Context) -> AVPlayerViewController {
        let c = AVPlayerViewController()
        c.additionalSafeAreaInsets.top = bajo
        context.coordinator.toque.alTocar = alTocar
        context.coordinator.alBajar = alBajar
        context.coordinator.poner(en: c.view)
        c.player = reproductor
        c.allowsPictureInPicturePlayback = true
        c.canStartPictureInPictureAutomaticallyFromInline = true
        c.view.backgroundColor = TonoDelVisor.oscuro
        return c
    }

    func updateUIViewController(_ c: AVPlayerViewController, context: Context) {
        context.coordinator.toque.alTocar = alTocar
        context.coordinator.alBajar = alBajar
        c.player = reproductor
    }
}

// MARK: - Vista Rapida

/// Lo que no tiene visor propio, con Vista Rapida (`QLPreviewController`).
public struct VistaRapida: View {
    let url: URL
    @ObservedObject private var noche = ModoNoche.compartido
    @StateObject private var quietud = QuietudDelVisor()
    @Environment(\.horizontalSizeClass) private var clase

    public init(url: URL) { self.url = url }

    public var body: some View {
        ZStack(alignment: .top) {
            TonoDelVisor.fondo(noche: noche.activo).ignoresSafeArea()
            VistaRapidaUIKit(url: url, bajo: AltoPastillaLector.bajo(clase), quietud: quietud).ignoresSafeArea()
            BarraVisorIPad(tipo: "Vista rápida", icono: "eye", titulo: url.lastPathComponent,
                           archivo: url.lastPathComponent) {
                BotonCompartirArchivo(url: url)
            }
            .seVaAlMoverse(quietud.moviendo)
        }
        .overlay { BotonDeLimpio(quietud: quietud) }
        .pantallaCompleta(quietud.moviendo)
    }
}

struct VistaRapidaUIKit: UIViewControllerRepresentable {
    let url: URL
    /// Lo que ocupa arriba la barra (el documento empieza debajo).
    var bajo: CGFloat = 0
    var quietud: QuietudDelVisor?

    func makeCoordinator() -> Fuente { Fuente(url: url) }

    func makeUIViewController(context: Context) -> QLPreviewController {
        let c = QLPreviewController()
        c.dataSource = context.coordinator
        c.additionalSafeAreaInsets.top = bajo
        if let quietud { context.coordinator.dedos.poner(en: c.view, quietud) }
        return c
    }

    func updateUIViewController(_ c: QLPreviewController, context: Context) {
        if context.coordinator.url != url {
            context.coordinator.url = url
            c.reloadData()
        }
    }

    final class Fuente: NSObject, QLPreviewControllerDataSource {
        var url: URL
        /// Vista Rapida no dice cuando se desplaza: se miran los dedos.
        @MainActor private(set) lazy var dedos = DedosQueMueven()
        init(url: URL) { self.url = url }

        func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }
        func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem {
            url as NSURL
        }
    }
}

// MARK: - Abrir desde fuera

/// Lo que llega de otras apps: un `pindesk://` (o los de antes, `pixpinmax://`
/// y `pixpin://`) o un fichero abierto con
/// PixPin (Archivos, «Abrir en...»). Un fichero se copia a «Mensajes
/// guardados» y se abre con su visor.
@MainActor
public enum AbrirDesdeFuera {
    /// Lo que hace un enlace `pindesk://` (los pedidos de Windows: nueva
    /// nota, abrir proyecto...). Lo pone quien sabe hacer los pedidos.
    public static var alEnlace: ((URL, Almacen) -> Void)?

    public static func abrir(_ url: URL, entorno: EntornoApp) {
        guard let almacen = entorno.almacen else { return }
        // La extension de Compartir, sin App Group: esta en el portapapeles.
        if url.absoluteString == BuzonCompartido.enlaceDeRecoger.absoluteString {
            Task { await RecogedorCompartido.compartido.recoger() }
            return
        }
        // La isla del iPhone: lo que viene y la letra de lo que suena.
        if url.host() == "recordatorios" { return ProximosAvisos.abrir() }
        if url.host() == "letra" { return VentanitaDeLetra.compartida.abrir(desdeLaIsla: true) }
        // El QR de «Enviar a un aparato cercano», leido con la Camara.
        if let texto = EnviarConQR.textoDelEnlace(url) {
            EnviarConQR.recibir(texto)
            return
        }
        if Enlaces.esEnlace(url.absoluteString) {
            alEnlace?(url, almacen)
            return
        }
        guard url.isFileURL else { return }
        let accedido = url.startAccessingSecurityScopedResource()
        Task {
            defer { if accedido { url.stopAccessingSecurityScopedResource() } }
            // «Abrir con» desde Archivos da el original, que puede estar en iCloud
            // sin bajar: se trabaja con una copia y no se toca.
            let suyo = await AbrirFicheroDeFuera.copia(de: url)
            defer { if suyo != url { try? FileManager.default.removeItem(at: suyo.deletingLastPathComponent()) } }
            await almacen.cargarChats()
            guard let guardados = almacen.chats.first(where: \.esGuardados)?.id else { return }
            // Cada tipo a su sitio (`.excalidraw` como lienzo, LandXML al
            // 3D, `.pindesk`/`.pixpin`...): `Sistema/AbrirFicheroDeFuera.swift`.
            await AbrirFicheroDeFuera.abrir(suyo, en: guardados, almacen: almacen)
        }
    }
}
