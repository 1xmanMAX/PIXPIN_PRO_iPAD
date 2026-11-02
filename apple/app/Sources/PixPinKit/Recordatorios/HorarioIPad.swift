// **El horario de clases semanal** en el iPad (Windows `horario/ventana.rs`,
// Mac `Recordatorios/VentanaHorario.swift` y `HorarioClases.swift`).
//
// Desde el 25-oct-2026 (Windows 5139e5d) no es una pantalla aparte: es la
// vista «Horario» de Tareas (Tarjetas · Kanban · Horario), y «Horario de
// clases» abre Tareas en ella (la barra de arriba, con «Domingo», la nota
// de voz, el calendario del iPad y «Como texto», la pone Tareas). Tocar una
// asignatura ensena debajo sus tareas pendientes (y la deja elegida para
// ponerla en la semana); las tareas con hora (`⏰`) de la semana salen como
// chapitas en su dia y su hora (`chipsDeLaSemana` del nucleo), y tocar una
// la ensena en las tarjetas.
//
// - A la izquierda, las **asignaturas**: la caja «Nueva asignatura» (con el
//   aula detras si se quiere: `Geometría @A-12`), el circulo de color de
//   cada una (tocarlo pasa al siguiente color) y su aula. Mantenerla
//   pulsada: arrastrarla a la semana, o su menu («Nombre y aula…», Borrar).
//   Cada asignatura tiene su lista de tareas (Windows 71bf70f): nace con
//   ella y su linea con el enlace `lista:<id>`; renombrarla en su ficha
//   renombra sus clases y su lista, que sigue con sus tareas; «Abrir en
//   Tareas» va a esa lista. Debajo, las proximas llamadas (las clases y los
//   eventos de Google Calendar).
// - A la derecha, la **semana**: lunes a sabado (el domingo con su boton),
//   de 7:00 a 22:00 en franjas de 15 min, con hoy y la hora de ahora
//   marcados. **Con el dedo**: arrastrar una asignatura a la semana pone
//   una clase de 1 h; o tocar la asignatura y luego el hueco. Una clase se
//   mueve arrastrandola (mantener y mover) y se alarga o se acorta tirando
//   del asa de abajo, en saltos de 15 min. Su menu la borra (con Deshacer)
//   o le cambia el color.
// - Arriba (en la barra de Tareas): «Nota de voz para la próxima clase»
//   (la oye la llamada de esa clase) y «Como texto» (el mismo `horario.md`).
//
// Todo se guarda al momento en `horario.md` (`SemanaHorario` del nucleo) y
// se relee la agenda del vigia: las llamadas salen de lo mismo que se ve.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

// MARK: - Abrir

@MainActor
public enum HorarioIPad {
    /// Abre el calendario semanal (Windows, 18-oct): desde el 25-oct, la
    /// seccion Tareas en su vista Horario.
    public static func abrir(nucleo: Nucleo) {
        VistaTareas.abrir(vista: .horario)
    }

    /// **«Nota de voz para la próxima clase»**: graba para la clase en
    /// marcha (o la ultima de hoy, o la proxima).
    public static func grabarParaLaProxima(nucleo: Nucleo) {
        guard let nota = nucleo.notaDeVozDeClase(desfaseMs: desfaseLocalMs()) else {
            CentroAvisos.compartido.mostrarEnLaApp(
                Aviso(id: "horario", categoria: .mini, titulo: "Horario",
                      texto: "El horario no tiene clases: añade una asignatura y ponla en la semana"),
                sonar: false)
            return
        }
        let g = GrabadoraDeClase()
        let hoja = ArribaUIKit.presentar(estilo: .formSheet, tamano: CGSize(width: 380, height: 220)) { cerrar in
            VistaGrabadoraDeClase(g: g, cerrar: cerrar)
        }
        // En el movil la hoja seria de pantalla entera: a media altura.
        if ArribaUIKit.ventana()?.traitCollection.horizontalSizeClass == .compact,
           let s = hoja?.sheetPresentationController {
            s.animateChanges { s.detents = [.medium()] }
        }
        g.empezar(nota)
    }
}

// MARK: - Lo puro de la rejilla

/// Donde cae cada dia y cada franja de 15 min, y al reves (la `Rejilla` de
/// `horario/semana.rs`).
struct ReglasHorario: Equatable {
    /// De 7:00 a 22:00, en minutos del dia.
    static let desde = 7 * 60
    static let hasta = 22 * 60
    static let paso = 15
    static let dias = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"]

    /// Cuantos dias se ven (6, o 7 con el domingo).
    var cuantosDias: Int
    /// El ancho de un dia y el alto de una hora, en puntos.
    var anchoDia: Double
    var altoHora: Double

    var altoTotal: Double { Double(Self.hasta - Self.desde) / 60 * altoHora }

    /// La y de un minuto del dia.
    func y(_ minuto: Int) -> Double { Double(minuto - Self.desde) / 60 * altoHora }

    /// El minuto bajo una y, **redondeado abajo** a su franja de 15 min y
    /// dentro de la rejilla.
    func minuto(enY y: Double) -> Int {
        let m = Self.desde + Int((y / altoHora * 60).rounded(.down))
        let abajo = Int((Double(m) / Double(Self.paso)).rounded(.down)) * Self.paso
        return min(max(abajo, Self.desde), Self.hasta - Self.paso)
    }

    /// El minuto mas cercano a una y, en saltos de 15 min (el borde de abajo
    /// al alargar).
    func minutoCercano(enY y: Double) -> Int {
        let m = Double(Self.desde) + y / altoHora * 60
        let r = Int((m / Double(Self.paso)).rounded()) * Self.paso
        return min(max(r, Self.desde), Self.hasta)
    }

    /// El dia (0 el lunes) bajo una x.
    func dia(enX x: Double) -> Int {
        min(max(Int((x / anchoDia).rounded(.down)), 0), cuantosDias - 1)
    }

    /// «8:00», «10:15».
    static func hora(_ minuto: Int) -> String {
        String(format: "%d:%02d", minuto / 60, minuto % 60)
    }

    /// «8:00–10:15».
    static func tramo(_ inicio: Int, _ fin: Int) -> String { "\(hora(inicio))–\(hora(fin))" }

    /// El dia de la semana de hoy (0 el lunes), como los del horario.
    static func hoy(_ fecha: Date = Date(), calendario: Calendar = .current) -> Int {
        (calendario.component(.weekday, from: fecha) + 5) % 7
    }

    /// **En el movil** se ven 1 o 3 dias a la vez: el primero que se ve
    /// para que hoy salga (con 3, hoy en medio), dentro de la semana.
    static func primeroALaVista(hoy: Int, cuantos: Int, visibles: Int) -> Int {
        let v = min(max(visibles, 1), max(cuantos, 1))
        let deseado = v >= 3 ? hoy - 1 : hoy
        return min(max(deseado, 0), max(cuantos - v, 0))
    }

    /// El primero tras pasar `paso` dias (negativo, hacia atras), sin
    /// salirse de la semana.
    static func mover(primero: Int, paso: Int, cuantos: Int, visibles: Int) -> Int {
        let v = min(max(visibles, 1), max(cuantos, 1))
        return min(max(primero + paso, 0), max(cuantos - v, 0))
    }

    /// El minuto del dia de ahora.
    static func ahora(_ fecha: Date = Date(), calendario: Calendar = .current) -> Int {
        let c = calendario.dateComponents([.hour, .minute], from: fecha)
        return (c.hour ?? 0) * 60 + (c.minute ?? 0)
    }
}

// MARK: - El modelo

@MainActor
final class ModeloSemana: ObservableObject {
    let nucleo: Nucleo
    private var semana: SemanaHorario?
    @Published private(set) var asignaturas: [AsignaturaHorario] = []
    @Published private(set) var bloques: [BloqueHorario] = []
    @Published private(set) var proximas: [AvisoHorario] = []
    @Published var error: String?
    /// Lo que se puede deshacer (lo ultimo que se borro) y como estaba el
    /// horario antes.
    @Published private(set) var deshacer: String?
    private var antes: String?
    /// Lo que se le dice abajo un rato («Arrastra «X» a la semana», Windows
    /// `Accion::Anadir`; Mac 2bc4982).
    @Published private(set) var aviso: String?

    init(nucleo: Nucleo) {
        self.nucleo = nucleo
        abrir()
    }

    /// Lee `horario.md` (al crear el modelo y al volver a la vista: pudo
    /// cambiar como texto).
    func abrir() {
        do {
            semana = try SemanaHorario.abrir(nucleo: nucleo)
            error = nil
        } catch {
            semana = nil
            self.error = "No se pudo abrir el horario: \(error)"
        }
        releer()
    }

    func releer() {
        asignaturas = semana?.asignaturas() ?? []
        bloques = semana?.bloques() ?? []
        let nucleo = self.nucleo
        let d = desfaseLocalMs()
        let antelacion = antelacionDelHorario()
        Task {
            let v = await Task.detached(priority: .utility) { nucleo.avisosDelHorario(desfaseMs: d) }.value
            // Con los eventos del calendario del iPad, si esta encendido.
            let delIPad = CalendarioDelIPad.compartido.avisos(antelacion: antelacion, evitando: v)
            self.proximas = Array((v + delIPad).sorted { $0.cuandoUtcMs < $1.cuandoUtcMs }.prefix(8))
        }
    }

    /// «3 asignaturas · 5 clases», el subtitulo de la barra.
    var subtitulo: String { "\(asignaturas.count) asignaturas · \(bloques.count) clases" }

    /// Lo escrito en `horario.md` (para deshacer y para editarlo a mano).
    func texto() -> String? {
        guard let ruta = try? nucleo.ficheroDelHorario() else { return nil }
        return try? String(contentsOfFile: ruta, encoding: .utf8)
    }

    /// Escribe `horario.md` entero (Deshacer, «Editar como texto») y lo
    /// vuelve a abrir.
    func escribir(_ texto: String) {
        do {
            let ruta = try nucleo.ficheroDelHorario()
            try texto.write(toFile: ruta, atomically: true, encoding: .utf8)
        } catch {
            self.error = "No se pudo guardar el horario: \(error)"
        }
        abrir()
        Recordatorios.compartido.releer()
    }

    /// Hace un cambio, lo guarda y avisa al vigia. `deshacible`: lo que se
    /// dice en «Deshacer» (borrar).
    func cambiar(deshacible: String? = nil, _ hacer: (SemanaHorario) -> Void) {
        guard let semana else { return }
        let previo = deshacible == nil ? nil : texto()
        hacer(semana)
        do {
            try semana.guardar()
            Recordatorios.compartido.releer()
            if let deshacible, let previo {
                antes = previo
                deshacer = deshacible
            }
        } catch {
            self.error = "No se pudo guardar el horario: \(error)"
        }
        releer()
    }

    /// **El «+» de «Nueva asignatura»** (el `Accion::Anadir` de Windows,
    /// Mac 2bc4982): la guarda con su aula (`Geometría @A-12`), le crea su
    /// lista de tareas y lo dice; si ya estaba, no anade otra. Devuelve su
    /// nombre (`nil`: no habia nombre).
    @discardableResult
    func anadir(_ escrito: String) -> String? {
        guard let semana else {
            if error == nil { error = "No se pudo abrir el horario" }
            return nil
        }
        switch semana.anadirAsignaturaEscrita(escrito: escrito) {
        case let .nueva(indice, nombre):
            // Su grupo de tareas, a la vez (Windows 71bf70f, Mac 8885dcd):
            // asi sale en Tareas y en el chat, y su linea nace con el enlace
            // (`lista:<id>`) que la sigue al renombrarla. Sin lista se puede
            // seguir: la crea el vigia del horario.
            if let l = try? nucleo.asegurarListaDeAsignatura(asignatura: nombre, desfaseMs: desfaseLocalMs()) {
                semana.ponerListaDeAsignatura(i: indice, lista: l.mensaje)
            }
            cambiar { _ in }
            aviso = "Arrastra «\(nombre)» a la semana"
            return nombre
        case let .repetida(_, nombre):
            aviso = "«\(nombre)» ya está en la lista"
            return nombre
        case .nada:
            return nil
        }
    }

    /// **Renombra la asignatura `i`** (el «Nombre» de su ficha, Windows
    /// 71bf70f): sus clases y su lista de tareas, que sigue con sus tareas.
    /// Ya guardado.
    func renombrar(_ i: Int, a nuevo: String) -> AsignaturaRenombrada {
        guard let semana else { return .igual }
        do {
            let r = try semana.renombrarAsignatura(i: UInt32(i), nuevo: nuevo)
            if case let .repetida(nombre) = r {
                aviso = Lengua.t("horario-repetida", ["asignatura": nombre])
            }
            if case .hecho = r {
                Recordatorios.compartido.releer()
                // El nombre nuevo de la lista, a Tareas y a los otros aparatos.
                NotificationCenter.default.post(name: .pixpinCambioLocal, object: nil)
                NotificationCenter.default.post(name: .pixpinTareasCambiadas, object: nil)
            }
            releer()
            return r
        } catch {
            self.error = "No se pudo guardar el horario: \(error)"
            return .igual
        }
    }

    func olvidarAviso() { aviso = nil }

    func hacerDeshacer() {
        guard let antes else { return }
        self.antes = nil
        deshacer = nil
        escribir(antes)
    }

    func olvidarDeshacer() {
        antes = nil
        deshacer = nil
    }

    /// El indice de la asignatura de un bloque (para su color).
    func asignatura(de b: BloqueHorario) -> Int? {
        asignaturas.firstIndex { $0.nombre == b.nombre }
    }

    /// La ficha de la clase `i` (aula, nota y aviso).
    func ficha(de i: Int) -> FichaDeClase? {
        semana?.fichaDeClase(i: UInt32(i))
    }

    /// Lo que avisa una clase sin aviso propio.
    func antelacionDelHorario() -> UInt32 {
        semana?.antelacionDelHorario() ?? 10
    }
}

/// Lo que se edita en la ficha (Windows `Edicion`): una clase entera o el
/// aula de una asignatura.
enum EdicionHorario: Identifiable, Equatable {
    case clase(Int)
    case asignatura(Int)

    var id: String {
        switch self {
        case let .clase(i): "c\(i)"
        case let .asignatura(i): "a\(i)"
        }
    }
}

/// Lo escrito en la ficha, como lo lee Windows al guardarla (puro: se
/// prueba solo).
enum TextoFichaClase {
    /// El aviso: los minutos del principio («15», «15 min»); vacio o sin
    /// numero, el del horario; como mucho un dia.
    static func minutos(_ escrito: String) -> UInt32? {
        let t = escrito.trimmingCharacters(in: .whitespacesAndNewlines)
        let numero = String(t.prefix { $0.isASCII && $0.isNumber })
        guard !numero.isEmpty, let n = UInt32(numero.prefix(6)) else { return nil }
        return min(n, 24 * 60)
    }

    /// Las notas: una por linea, sin las vacias.
    static func notas(_ escrito: String) -> [String] {
        escrito.split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
    }

    /// El aula: vacia es ninguna.
    static func aula(_ escrito: String) -> String? {
        let t = escrito.trimmingCharacters(in: .whitespacesAndNewlines)
        return t.isEmpty ? nil : t
    }
}

// MARK: - La vista

/// **El panel Horario** dentro de Tareas (la barra de arriba la pone ella).
struct VistaHorarioIPad: View {
    @ObservedObject var modelo: ModeloSemana
    @ObservedObject var tareas: ModeloTareas
    /// 6 (lunes a sabado) o 7 con el domingo (el boton de la barra).
    var dias: Int = 6
    /// Una chapita tocada: esa tarea en las tarjetas.
    var alPulsarTarea: (TareaConLista) -> Void = { _ in }
    /// «Abrir en Tareas» de una asignatura: sus tarjetas.
    var abrirEnTareas: (String) -> Void = { _ in }
    @State private var nueva = ""
    /// La asignatura tocada: ensena sus tareas y el siguiente toque en la
    /// semana pone ahi una clase (lo de arrastrar, con un dedo y sin
    /// arrastrar).
    @State private var elegida: Int?
    /// El bloque que se esta alargando y donde va su borde.
    @State private var alargando: (Int, Int)?
    /// La ficha abierta (aula, nota y aviso de una clase; aula de una
    /// asignatura).
    @State private var editando: EdicionHorario?
    @ObservedObject private var calendario = CalendarioDelIPad.compartido
    @Environment(\.horizontalSizeClass) private var clase
    /// En el movil: cuantos dias se ven a la vez (1 o 3), el primero que se
    /// ve (`nil`: el de hoy) y si la lista de asignaturas esta abierta.
    @AppStorage("PixPinHorarioDiasMovil") private var diasMovil = 3
    @State private var primeroMovil: Int?
    @State private var verAsignaturas = false
    /// El alto de la chapita de una tarea y lo que junta dos en una hora.
    static let altoChip: Float = 18
    static let pasoChip: UInt32 = 30
    /// Cuantas tareas pendientes se ensenan de la asignatura elegida.
    static let tareasALaVista = 8

    var body: some View {
        Group {
            if clase == .compact {
                VStack(spacing: 0) {
                    barraMovil
                    if verAsignaturas {
                        lista.frame(maxHeight: 260)
                    } else {
                        asignaturasEnFila
                    }
                    Paleta.v2.linea.frame(height: 1)
                    rejilla
                }
            } else {
                HStack(spacing: 0) {
                    lista.frame(width: 270)
                    Paleta.v2.linea.frame(width: 1)
                    rejilla
                }
            }
        }
        .background(Paleta.v2.fondo.ignoresSafeArea())
        .overlay(alignment: .bottom) {
            if let e = modelo.error {
                AvisoAbajo(texto: e, esError: true)
            } else if calendario.sinPermiso {
                AvisoAbajo(texto: "Sin permiso para el calendario: dalo en Ajustes › PinDesk › Calendarios", esError: true)
            } else if let d = modelo.deshacer {
                AvisoAbajo(texto: d) { modelo.hacerDeshacer() }
                    .task(id: d) {
                        try? await Task.sleep(for: .seconds(6))
                        modelo.olvidarDeshacer()
                    }
            } else if let a = modelo.aviso {
                AvisoAbajo(texto: a)
                    .task(id: a) {
                        try? await Task.sleep(for: .seconds(4))
                        modelo.olvidarAviso()
                    }
            } else if let i = elegida, i < modelo.asignaturas.count {
                AvisoAbajo(texto: "Toca un hueco de la semana para poner \(modelo.asignaturas[i].nombre)")
            }
        }
        .sheet(item: $editando) { ed in
            fichaDe(ed)
        }
        .onReceive(NotificationCenter.default.publisher(for: .pixpinTrajoCambios)) { _ in modelo.releer() }
    }

    // MARK: El movil

    /// Cuantos dias se ven a la vez en el movil y desde cual.
    private var visiblesMovil: Int { min(diasMovil == 1 ? 1 : 3, dias) }
    private var primeroVisible: Int {
        let v = visiblesMovil
        let p = primeroMovil ?? ReglasHorario.primeroALaVista(hoy: ReglasHorario.hoy(), cuantos: dias, visibles: v)
        return ReglasHorario.mover(primero: p, paso: 0, cuantos: dias, visibles: v)
    }

    /// Los dias que se ven (todos en el iPad).
    private var ventanaDias: Range<Int> {
        clase == .compact ? primeroVisible ..< primeroVisible + visiblesMovil : 0 ..< dias
    }

    private func pasar(_ paso: Int) {
        withAnimation(.easeOut(duration: 0.2)) {
            primeroMovil = ReglasHorario.mover(primero: primeroVisible, paso: paso, cuantos: dias, visibles: visiblesMovil)
        }
    }

    /// La barra del movil: pasar de dias, 1 o 3 dias, y abrir la lista de
    /// asignaturas.
    private var barraMovil: some View {
        let lunes = lunesALaVistaHoy()
        let v = ventanaDias
        let nombre = { (d: Int) in "\(ReglasHorario.dias[d]) \(Self.numeroDelDia(lunes + Int64(d)))" }
        let rotulo = v.count == 1 ? nombre(v.lowerBound) : "\(nombre(v.lowerBound))–\(nombre(v.upperBound - 1))"
        return HStack(spacing: 6) {
            Button { pasar(-1) } label: {
                Image(systemName: "chevron.left").frame(width: 34, height: 34).contentShape(Rectangle())
            }
            .disabled(v.lowerBound == 0)
            .accessibilityLabel("Día anterior")
            Text(rotulo)
                .font(.system(size: 13.5, weight: .medium).monospacedDigit())
                .foregroundStyle(Paleta.v2.texto)
                .lineLimit(1).minimumScaleFactor(0.8)
                .onTapGesture { primeroMovil = nil }
                .accessibilityHint("Toca para volver a hoy")
            Button { pasar(1) } label: {
                Image(systemName: "chevron.right").frame(width: 34, height: 34).contentShape(Rectangle())
            }
            .disabled(v.upperBound >= dias)
            .accessibilityLabel("Día siguiente")
            Spacer(minLength: 4)
            SegmentosCabecera([(1, "1 día"), (3, "3 días")], eleccion: Binding(
                get: { diasMovil == 1 ? 1 : 3 },
                set: { diasMovil = $0; primeroMovil = nil }))
            BotonCabecera(icono: "list.bullet", ayuda: verAsignaturas ? "Cerrar las asignaturas" : "Asignaturas",
                          activo: verAsignaturas) { verAsignaturas.toggle() }
        }
        .foregroundStyle(Paleta.v2.texto)
        .padding(.horizontal, 10).padding(.vertical, 6)
    }

    /// Con la lista cerrada, las asignaturas en una fila (tocar una la
    /// elige para la semana; tambien se arrastran).
    private var asignaturasEnFila: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                ForEach(Array(modelo.asignaturas.enumerated()), id: \.element.nombre) { i, a in
                    fichaAsignatura(i, a)
                }
                Button { verAsignaturas = true } label: {
                    Label(modelo.asignaturas.isEmpty ? "Nueva asignatura" : "Añadir", systemImage: "plus")
                        .font(.system(size: 13))
                        .padding(.horizontal, 10).frame(height: 30)
                        .background(Paleta.v2.caja, in: Capsule())
                }
                .buttonStyle(.plain)
                .foregroundStyle(Paleta.v2.acento)
            }
            .padding(.horizontal, 10)
        }
        .scrollIndicators(.hidden)
        .padding(.bottom, 8)
    }

    /// Una asignatura de la fila: tocarla la elige; tambien se arrastra.
    private func fichaAsignatura(_ i: Int, _ a: AsignaturaHorario) -> some View {
        let color = Color(hex: a.color)
        let marcada = elegida == i
        let fondo: Color = marcada ? color.opacity(0.4) : color.opacity(0.16)
        return Text(a.nombre)
            .font(.system(size: 13))
            .foregroundStyle(Paleta.v2.texto)
            .lineLimit(1)
            .padding(.horizontal, 10).frame(height: 30)
            .background(fondo, in: Capsule())
            .overlay { if marcada { Capsule().strokeBorder(color, lineWidth: 2) } }
            .contentShape(Capsule())
            .onTapGesture { elegida = marcada ? nil : i }
            .draggable("asignatura:\(i)") {
                Text(a.nombre).padding(8).background(color.opacity(0.8), in: RoundedRectangle(cornerRadius: 8))
            }
            .accessibilityAddTraits(.isButton)
    }

    // MARK: Las asignaturas

    private var lista: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Asignaturas").font(.system(size: 15, weight: .semibold)).foregroundStyle(Paleta.v2.texto)
            HStack(spacing: 8) {
                TextField("", text: $nueva, prompt: Text("Nueva asignatura (Geometría @A-12)").foregroundStyle(Paleta.v2.gris))
                    .textFieldStyle(.plain)
                    .foregroundStyle(Paleta.v2.texto)
                    .padding(.horizontal, 10).frame(height: 38)
                    .background(Paleta.v2.caja, in: RoundedRectangle(cornerRadius: 9))
                    .submitLabel(.done)
                    .onSubmit(anadir)
                BotonCabecera(icono: "plus", ayuda: "Añadir la asignatura", activo: true, accion: anadir)
                    .disabled(nueva.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(Array(modelo.asignaturas.enumerated()), id: \.element.nombre) { i, a in
                        filaAsignatura(i, a)
                    }
                    if modelo.asignaturas.isEmpty {
                        Text("Escribe tus asignaturas arriba y arrástralas a la semana.")
                            .font(.caption).foregroundStyle(Paleta.v2.gris)
                    }
                    if let i = elegida, i < modelo.asignaturas.count {
                        Paleta.v2.linea.frame(height: 1).padding(.vertical, 6)
                        tareasDe(modelo.asignaturas[i].nombre)
                    }
                    if !modelo.proximas.isEmpty, clase != .compact {
                        Text("Próximas llamadas").font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(Paleta.v2.gris).padding(.top, 14)
                        ForEach(modelo.proximas, id: \.id) { p in
                            VStack(alignment: .leading, spacing: 1) {
                                Text(p.nombre).font(.system(size: 13)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                                Text("\(AtajosDeHora.legible(fechaDe(ms: p.cuandoUtcMs), ahora: Date())) · \(p.detalle)")
                                    .font(.caption).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                            }
                        }
                    }
                }
            }
        }
        .padding(14)
    }

    private func filaAsignatura(_ i: Int, _ a: AsignaturaHorario) -> some View {
        let color = Color(hex: a.color)
        return HStack(spacing: 10) {
            Button { modelo.cambiar { $0.cambiarColor(i: UInt32(i)) } } label: {
                Circle().fill(color).frame(width: 18, height: 18)
                    .frame(width: 32, height: 32).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Otro color para \(a.nombre)")
            VStack(alignment: .leading, spacing: 1) {
                Text(a.nombre).font(.system(size: 14.5)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                if let aula = a.aula, !aula.isEmpty {
                    Text(aula).font(.caption).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 6).padding(.vertical, 4)
        .background(elegida == i ? color.opacity(0.35) : color.opacity(0.14), in: RoundedRectangle(cornerRadius: 8))
        .overlay {
            if elegida == i { RoundedRectangle(cornerRadius: 8).strokeBorder(color, lineWidth: 2) }
        }
        .contentShape(RoundedRectangle(cornerRadius: 8))
        .onTapGesture { elegida = elegida == i ? nil : i }
        .draggable("asignatura:\(i)") {
            Text(a.nombre).padding(8).background(color.opacity(0.8), in: RoundedRectangle(cornerRadius: 8))
        }
        .contextMenu {
            Button("Ponerla en la semana") { elegida = i }
            Button(Lengua.t("horario-abrir-tareas")) { abrirEnTareas(a.nombre) }
            // Windows 71bf70f: la ficha de una asignatura tambien la renombra.
            Button("Nombre y aula…") { editando = .asignatura(i) }
            Button("Otro color") { modelo.cambiar { $0.cambiarColor(i: UInt32(i)) } }
            Button(Lengua.t("chat-borrar"), role: .destructive) {
                if elegida == i { elegida = nil }
                modelo.cambiar(deshacible: "Borrada: \(a.nombre)") { $0.borrarAsignatura(i: UInt32(i)) }
            }
        }
    }

    /// Las tareas pendientes de la asignatura elegida (su lista del chat
    /// «Asignaturas»), con su casilla, y «Abrir en Tareas».
    private func tareasDe(_ nombre: String) -> some View {
        let lista = tareas.listaDeAsignatura(nombre)
        let pendientes = lista?.tareas.filter { !$0.hecha } ?? []
        return VStack(alignment: .leading, spacing: 6) {
            Text("Tareas de \(nombre)").font(.system(size: 13, weight: .semibold)).foregroundStyle(Paleta.v2.texto)
            if pendientes.isEmpty {
                Text("Sin tareas pendientes. En Tareas, elige la asignatura al apuntar.")
                    .font(.caption).foregroundStyle(Paleta.v2.gris)
            }
            ForEach(Array(pendientes.prefix(Self.tareasALaVista)), id: \.indice) { t in
                Button {
                    guard let lista else { return }
                    _ = Task<Void, Never> { await tareas.marcar(TareaConLista(lista: lista, tarea: t), hecha: true) }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "circle").foregroundStyle(Paleta.v2.gris)
                        Text(marcasDeTarea(texto: t.texto, desfaseMs: desfaseLocalMs()).vista)
                            .font(.system(size: 13)).foregroundStyle(Paleta.v2.texto).lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .frame(minHeight: 30)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Marcar como hecha: \(t.texto)")
            }
            Button(Lengua.t("horario-abrir-tareas")) { abrirEnTareas(nombre) }
                .font(.system(size: 13))
                .foregroundStyle(Paleta.v2.acento)
        }
    }

    private func anadir() {
        let t = nueva.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return }
        nueva = ""
        modelo.anadir(t)
    }

    // MARK: La semana

    private var rejilla: some View {
        GeometryReader { geo in
            let movil = clase == .compact
            let horas: CGFloat = movil ? 42 : 50, cabecera: CGFloat = 30
            let v = ventanaDias
            let ancho = max(40, (geo.size.width - horas - 8) / CGFloat(movil ? v.count : dias))
            let r = ReglasHorario(cuantosDias: dias, anchoDia: Double(ancho), altoHora: 60)
            VStack(spacing: 0) {
                cabeceraDias(r, horas: horas).frame(height: cabecera)
                ScrollView(.vertical) {
                    HStack(alignment: .top, spacing: 0) {
                        columnaHoras(r).frame(width: horas)
                        if movil {
                            // Solo los dias de la ventana: la semana entera
                            // corrida a su primero y recortada.
                            semana(r)
                                .offset(x: -ancho * CGFloat(v.lowerBound))
                                .frame(width: ancho * CGFloat(v.count), height: CGFloat(r.altoTotal), alignment: .leading)
                                .clipped()
                        } else {
                            semana(r).frame(width: ancho * CGFloat(dias), height: CGFloat(r.altoTotal))
                        }
                    }
                    .padding(.vertical, 10)
                    .padding(.trailing, 8)
                }
                .scrollIndicators(.visible)
            }
        }
    }

    /// El lunes de la semana que se ve (dias desde 1970, del nucleo).
    private func lunesALaVistaHoy(_ ahora: Date = Date()) -> Int64 {
        lunesALaVista(hoyMsLocales: milisegundosLocales(ahora), dias: UInt8(dias))
    }

    /// El numero del dia del mes de un dia (dias desde 1970).
    static func numeroDelDia(_ dia: Int64) -> Int {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC") ?? .current
        return cal.component(.day, from: Date(timeIntervalSince1970: TimeInterval(dia) * 86_400))
    }

    /// Los dias, con su numero; hoy en una pastilla azul (Windows 5139e5d).
    private func cabeceraDias(_ r: ReglasHorario, horas: CGFloat) -> some View {
        let hoy = ReglasHorario.hoy()
        let lunes = lunesALaVistaHoy()
        let v = ventanaDias
        return HStack(spacing: 0) {
            Color.clear.frame(width: horas)
            ForEach(Array(v), id: \.self) { d in
                Text("\(ReglasHorario.dias[d]) \(Self.numeroDelDia(lunes + Int64(d)))")
                    .font(.system(size: 13, weight: d == hoy ? .semibold : .medium))
                    .foregroundStyle(d == hoy ? Color.white : Paleta.v2.cuerpo)
                    .lineLimit(1)
                    .padding(.horizontal, 8).padding(.vertical, 3)
                    .background(d == hoy ? Paleta.v2.azulLleno : .clear, in: Capsule())
                    .frame(width: CGFloat(r.anchoDia))
            }
            Spacer(minLength: 0)
        }
        .contentShape(Rectangle())
        .gesture(
            // En el movil, pasar el dedo por los dias cambia de dias.
            DragGesture(minimumDistance: 24)
                .onEnded { g in
                    guard clase == .compact, abs(g.translation.width) > abs(g.translation.height) else { return }
                    pasar(g.translation.width < 0 ? visiblesMovil : -visiblesMovil)
                },
            including: clase == .compact ? .all : .subviews
        )
    }

    private func columnaHoras(_ r: ReglasHorario) -> some View {
        ZStack(alignment: .topTrailing) {
            ForEach(Array(stride(from: ReglasHorario.desde, through: ReglasHorario.hasta, by: 60)), id: \.self) { m in
                Text(ReglasHorario.hora(m)).font(.system(size: 11).monospacedDigit()).foregroundStyle(Paleta.v2.gris)
                    .padding(.trailing, 6)
                    .offset(y: CGFloat(r.y(m)) - 7)
            }
        }
        .frame(height: CGFloat(r.altoTotal), alignment: .topTrailing)
    }

    private func semana(_ r: ReglasHorario) -> some View {
        let hoy = ReglasHorario.hoy()
        let ahora = ReglasHorario.ahora()
        let ancho = CGFloat(r.anchoDia)
        return ZStack(alignment: .topLeading) {
            // Hoy, un poco mas claro.
            if hoy < r.cuantosDias {
                Paleta.v2.acento.opacity(0.06)
                    .frame(width: ancho, height: CGFloat(r.altoTotal))
                    .offset(x: ancho * CGFloat(hoy))
            }
            // Las lineas de las horas, las medias y los dias.
            Canvas { c, tam in
                for m in stride(from: ReglasHorario.desde, through: ReglasHorario.hasta, by: 30) {
                    let y = CGFloat(r.y(m))
                    var p = Path()
                    p.move(to: CGPoint(x: 0, y: y))
                    p.addLine(to: CGPoint(x: tam.width, y: y))
                    c.stroke(p, with: .color(Paleta.v2.texto.opacity(m % 60 == 0 ? 0.10 : 0.04)), lineWidth: 1)
                }
                for d in 0 ... r.cuantosDias {
                    let x = CGFloat(d) * ancho
                    var p = Path()
                    p.move(to: CGPoint(x: x, y: 0))
                    p.addLine(to: CGPoint(x: x, y: tam.height))
                    c.stroke(p, with: .color(Paleta.v2.texto.opacity(0.10)), lineWidth: 1)
                }
            }
            // Tocar un hueco con una asignatura elegida pone ahi la clase.
            Color.clear
                .contentShape(Rectangle())
                .onTapGesture(coordinateSpace: .local) { punto in
                    guard let i = elegida else { return }
                    let dia = r.dia(enX: Double(punto.x))
                    // (En el movil, lo que asoma de un dia que no se ve.)
                    guard ventanaDias.contains(dia) else { return }
                    let minuto = r.minuto(enY: Double(punto.y))
                    modelo.cambiar { $0.soltar(asignatura: UInt32(i), dia: UInt8(dia), minuto: UInt32(minuto)) }
                    elegida = nil
                }
            // Los bloques.
            // (las del domingo, solo si se ve).
            ForEach(Array(modelo.bloques.enumerated()), id: \.offset) { i, b in
                if Int(b.dia) < r.cuantosDias, ventanaDias.contains(Int(b.dia)) { bloque(i, b, r) }
            }
            // Las tareas con hora de la semana, encima de las clases.
            chips(r)
            // La hora de ahora en el dia de hoy.
            if hoy < r.cuantosDias, ahora >= ReglasHorario.desde, ahora <= ReglasHorario.hasta {
                Paleta.v2.rojo.frame(width: ancho, height: 2)
                    .offset(x: ancho * CGFloat(hoy), y: CGFloat(r.y(ahora)) - 1)
                    .allowsHitTesting(false)
            }
        }
        .frame(width: ancho * CGFloat(r.cuantosDias), height: CGFloat(r.altoTotal), alignment: .topLeading)
        .dropDestination(for: String.self) { cosas, punto in
            guard let cosa = cosas.first, ventanaDias.contains(r.dia(enX: Double(punto.x))) else { return false }
            let dia = UInt8(r.dia(enX: Double(punto.x)))
            let minuto = r.minuto(enY: Double(punto.y))
            if cosa.hasPrefix("asignatura:"), let i = UInt32(cosa.dropFirst(11)) {
                modelo.cambiar { $0.soltar(asignatura: i, dia: dia, minuto: UInt32(minuto)) }
            } else if cosa.hasPrefix("bloque:"), let i = Int(cosa.dropFirst(7)), i < modelo.bloques.count {
                // Se suelta donde va su borde de arriba (el dedo coge la
                // clase por arriba, como la etiqueta que se arrastra).
                modelo.cambiar { $0.mover(i: UInt32(i), dia: dia, inicio: Int64(minuto)) }
            } else {
                return false
            }
            elegida = nil
            return true
        }
    }

    private func bloque(_ i: Int, _ b: BloqueHorario, _ r: ReglasHorario) -> some View {
        let ancho = CGFloat(r.anchoDia)
        let inicio = Int(b.inicio)
        let fin = alargando?.0 == i ? alargando!.1 : Int(b.fin)
        let y0 = CGFloat(r.y(inicio))
        let alto = max(18, CGFloat(r.y(fin)) - y0)
        let color = Color(hex: b.color)
        return VStack(alignment: .leading, spacing: 1) {
            Text(b.nombre).font(.system(size: 12.5, weight: .semibold)).lineLimit(alto > 40 ? 2 : 1)
            if alto > 34 {
                Text(ReglasHorario.tramo(inicio, fin)).font(.system(size: 11).monospacedDigit())
            }
            if alto > 50, let a = b.aula, !a.isEmpty {
                Text(a).font(.system(size: 11)).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 5).padding(.top, 3)
        .frame(width: ancho - 4, height: alto, alignment: .topLeading)
        .background(color.opacity(0.85), in: RoundedRectangle(cornerRadius: 6))
        .overlay(alignment: .bottom) { asa(i, b, r, color: color) }
        .contentShape(RoundedRectangle(cornerRadius: 6))
        .draggable("bloque:\(i)") {
            Text(b.nombre).font(.caption.bold()).foregroundStyle(.white)
                .padding(6).background(color, in: RoundedRectangle(cornerRadius: 6))
        }
        .onTapGesture {
            // Con una asignatura elegida el toque es para la semana.
            if elegida == nil { editando = .clase(i) }
        }
        .contextMenu {
            Text("\(ReglasHorario.dias[Int(b.dia) % 7]) \(ReglasHorario.tramo(inicio, Int(b.fin)))")
            Button("Aula, nota y aviso…") { editando = .clase(i) }
            if let a = modelo.asignatura(de: b) {
                Button("Otro color") { modelo.cambiar { $0.cambiarColor(i: UInt32(a)) } }
            }
            Button("Borrar esta clase", role: .destructive) {
                modelo.cambiar(deshacible: "Clase borrada: \(b.nombre)") { $0.borrar(i: UInt32(i)) }
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(b.nombre), \(ReglasHorario.dias[Int(b.dia) % 7]) de \(ReglasHorario.tramo(inicio, Int(b.fin)))")
        .offset(x: ancho * CGFloat(b.dia) + 2, y: y0)
    }

    /// **Las tareas con hora de la semana**, como chapitas pegadas a la
    /// derecha de su dia, encima de las clases (Windows 25-oct): donde va
    /// cada una (y el «+2» de las que no caben) lo dice el nucleo.
    private func chips(_ r: ReglasHorario) -> some View {
        let conHora = tareas.conHora
        let ancho = CGFloat(r.anchoDia)
        let chips = chipsDeLaSemana(horas: conHora.map { $0.tarea.recuerda ?? 0 }, lunes: lunesALaVistaHoy(), dias: UInt8(dias),
                                    desde: UInt32(ReglasHorario.desde), hasta: UInt32(ReglasHorario.hasta),
                                    paso: Self.pasoChip)
        let v = ventanaDias
        return ForEach(chips, id: \.indice) { c in
            if Int(c.indice) < conHora.count, v.contains(Int(c.dia)) {
                let t = conHora[Int(c.indice)]
                let k = cajaDeChip(xDia: Float(CGFloat(c.dia) * ancho), anchoDia: Float(ancho),
                                   y: Float(r.y(Int(c.minuto))), carril: c.carril, alto: Self.altoChip, escala: 1)
                ChipDeTareaHorario(texto: marcasDeTarea(texto: t.tarea.texto, desfaseMs: desfaseLocalMs()).vista,
                                   mas: Int(c.mas))
                    .frame(width: CGFloat(k.ancho), height: CGFloat(k.alto))
                    .offset(x: CGFloat(k.x), y: CGFloat(k.y))
                    .onTapGesture { alPulsarTarea(t) }
                    .accessibilityLabel("Tarea: \(t.tarea.texto)")
                    .accessibilityAddTraits(.isButton)
            }
        }
    }

    /// La hoja de la ficha de `ed`, con lo que tiene.
    @ViewBuilder private func fichaDe(_ ed: EdicionHorario) -> some View {
        switch ed {
        case let .clase(i):
            if i < modelo.bloques.count {
                let b = modelo.bloques[i]
                let f = modelo.ficha(de: i)
                FichaClaseIPad(titulo: b.nombre,
                               subtitulo: "\(ReglasHorario.dias[Int(b.dia) % 7]) \(ReglasHorario.tramo(Int(b.inicio), Int(b.fin)))",
                               soloAula: false, aula: f?.aula ?? b.aula ?? "", nota: (f?.notas ?? []).joined(separator: "\n"),
                               avisar: f?.antelacion.map { String($0) } ?? "",
                               antelacionDelHorario: modelo.antelacionDelHorario()) { aula, nota, avisar in
                    let nueva = FichaDeClase(aula: TextoFichaClase.aula(aula), notas: TextoFichaClase.notas(nota),
                                             antelacion: TextoFichaClase.minutos(avisar))
                    modelo.cambiar { $0.ponerFichaDeClase(i: UInt32(i), ficha: nueva) }
                }
            }
        case let .asignatura(i):
            if i < modelo.asignaturas.count {
                let a = modelo.asignaturas[i]
                FichaClaseIPad(titulo: a.nombre, subtitulo: "", soloAula: true, aula: a.aula ?? "", nota: "",
                               avisar: "", antelacionDelHorario: modelo.antelacionDelHorario(),
                               nombre: a.nombre,
                               renombrar: { nuevo in
                                   // Renombrarla renombra sus clases y su
                                   // lista de tareas (la de su enlace); si ya
                                   // hay otra que se llama asi, la ficha sigue
                                   // abierta y no se cambia nada.
                                   if case .repetida = modelo.renombrar(i, a: nuevo) { return false }
                                   return true
                               }) { aula, _, _ in
                    modelo.cambiar { $0.ponerAulaDeAsignatura(i: UInt32(i), aula: TextoFichaClase.aula(aula)) }
                }
            }
        }
    }

    /// El asa de abajo de una clase: tirar de ella la alarga o la acorta en
    /// saltos de 15 min (se ve mientras se tira).
    private func asa(_ i: Int, _ b: BloqueHorario, _ r: ReglasHorario, color: Color) -> some View {
        Capsule().fill(Color.white.opacity(0.7)).frame(width: 26, height: 4)
            .frame(maxWidth: .infinity).frame(height: 16)
            .contentShape(Rectangle())
            .highPriorityGesture(
                DragGesture(minimumDistance: 2, coordinateSpace: .local)
                    .onChanged { g in
                        let y = r.y(Int(b.fin)) + Double(g.translation.height)
                        alargando = (i, max(Int(b.inicio) + ReglasHorario.paso, r.minutoCercano(enY: y)))
                    }
                    .onEnded { g in
                        let y = r.y(Int(b.fin)) + Double(g.translation.height)
                        let fin = max(Int(b.inicio) + ReglasHorario.paso, r.minutoCercano(enY: y))
                        alargando = nil
                        modelo.cambiar { $0.alargar(i: UInt32(i), fin: UInt32(fin)) }
                    }
            )
            .accessibilityLabel("Alargar o acortar")
    }
}

// MARK: - La chapita de una tarea

/// La chapita de una tarea con hora en la semana: un punto, su texto y,
/// si no caben todas las de su hora, «+2».
struct ChipDeTareaHorario: View {
    let texto: String
    let mas: Int

    var body: some View {
        HStack(spacing: 4) {
            Circle().fill(Paleta.v2.acento).frame(width: 6, height: 6)
            Text(mas > 0 ? "\(texto) +\(mas)" : texto)
                .font(.system(size: 11))
                .foregroundStyle(Paleta.v2.texto)
                .lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 6)
        .background {
            ZStack {
                Capsule().fill(Paleta.v2.fondo.opacity(0.55))
                Capsule().fill(Paleta.v2.acento.opacity(0.35))
            }
        }
        .contentShape(Capsule())
        .hoverEffect(.highlight)
    }
}

// MARK: - La ficha de una clase

/// **La ficha de una clase** (Windows: la tarjeta de la clase elegida):
/// aula, la nota que lee la voz al contestar la llamada y los minutos de
/// antes del aviso (vacio: los de todo el horario). De una asignatura, solo
/// el aula.
struct FichaClaseIPad: View {
    let titulo: String
    let subtitulo: String
    let soloAula: Bool
    let antelacionDelHorario: UInt32
    /// De una asignatura: renombrarla (`false`: ya hay otra con ese nombre y
    /// la ficha sigue abierta). Sin el, no se ve el «Nombre».
    let renombrar: ((String) -> Bool)?
    let guardar: (String, String, String) -> Void
    @State private var nombre: String
    @State private var aula: String
    @State private var nota: String
    @State private var avisar: String
    @Environment(\.dismiss) private var cerrar

    init(titulo: String, subtitulo: String, soloAula: Bool, aula: String, nota: String, avisar: String,
         antelacionDelHorario: UInt32, nombre: String = "", renombrar: ((String) -> Bool)? = nil,
         guardar: @escaping (String, String, String) -> Void) {
        self.titulo = titulo
        self.subtitulo = subtitulo
        self.soloAula = soloAula
        self.antelacionDelHorario = antelacionDelHorario
        self.renombrar = renombrar
        self.guardar = guardar
        _nombre = State(initialValue: nombre)
        _aula = State(initialValue: aula)
        _nota = State(initialValue: nota)
        _avisar = State(initialValue: avisar)
    }

    var body: some View {
        NavigationStack {
            Form {
                if renombrar != nil {
                    Section(Lengua.t("horario-nombre")) {
                        TextField(Lengua.t("horario-nombre"), text: $nombre)
                            .textInputAutocapitalization(.words)
                    }
                }
                Section("Aula") {
                    TextField("Aula", text: $aula)
                        .textInputAutocapitalization(.characters)
                }
                if !soloAula {
                    Section("Nota para la voz (lo que lee la llamada)") {
                        TextField(Lengua.t("chat-adj-nota-md"), text: $nota, axis: .vertical)
                            .lineLimit(3 ... 6)
                    }
                    Section("Avisar (minutos antes)") {
                        TextField("\(antelacionDelHorario) (el de todo el horario)", text: $avisar)
                            .keyboardType(.numberPad)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Paleta.v2.fondo)
            .navigationTitle(subtitulo.isEmpty ? titulo : "\(titulo) · \(subtitulo)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("chat-cancelar-caja")) { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Lengua.t("chat-letra-guardar")) {
                        if let renombrar, !renombrar(nombre) { return }
                        guardar(aula, nota, avisar)
                        cerrar()
                    }
                    .keyboardShortcut(.defaultAction)
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}

// MARK: - Editar como texto

/// `horario.md` a mano (una linea por clase: `Lun 8:00-10:00 Geometría
/// @A-12`), como en Windows con el editor de notas.
struct HojaTextoHorario: View {
    let inicial: String
    let guardar: (String) -> Void
    @State private var texto = ""
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        NavigationStack {
            TextEditor(text: $texto)
                .font(.system(size: 15, design: .monospaced))
                .scrollContentBackground(.hidden)
                .background(Paleta.v2.fondo)
                .padding(8)
                .navigationTitle("Horario como texto")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("chat-cancelar-caja")) { cerrar() } }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(Lengua.t("chat-letra-guardar")) {
                            guardar(texto)
                            cerrar()
                        }
                        .keyboardShortcut("s")
                    }
                }
        }
        .onAppear { texto = inicial }
    }
}

// MARK: - La nota de voz de la proxima clase

/// La grabadora de la nota de una clase: graba aparte y, al guardar, la
/// deja donde la busca la llamada de esa clase.
@MainActor
final class GrabadoraDeClase: ObservableObject {
    @Published private(set) var clase = ""
    @Published private(set) var grabando = false
    @Published private(set) var dicho: String?
    private var grabadora: AVAudioRecorder?

    func empezar(_ nota: NotaDeClase) {
        clase = nota.clase
        dicho = nil
        Task {
            guard await GrabadoraVoz.permisoMicrofono() else {
                dicho = "Sin permiso para el micrófono"
                return
            }
            let sesion = AVAudioSession.sharedInstance()
            try? sesion.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetooth])
            try? sesion.setActive(true)
            let ajustes: [String: Any] = [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 44_100,
                                          AVNumberOfChannelsKey: 1,
                                          AVEncoderAudioQualityKey: AVAudioQuality.high.rawValue]
            // Primero aparte: si se descarta, la nota de antes sigue.
            let destino = URL(fileURLWithPath: nota.ruta)
            try? FileManager.default.createDirectory(at: destino.deletingLastPathComponent(), withIntermediateDirectories: true)
            let tmp = destino.deletingPathExtension().appendingPathExtension("parte.m4a")
            guard let g = try? AVAudioRecorder(url: tmp, settings: ajustes), g.record() else {
                dicho = "No se pudo grabar"
                return
            }
            grabadora = g
            grabando = true
        }
    }

    /// Para. `true` si ya se puede cerrar.
    func parar(guardar: Bool) {
        guard let g = grabadora else { return }
        g.stop()
        grabadora = nil
        grabando = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        let tmp = g.url
        let destino = tmp.deletingPathExtension().deletingPathExtension().appendingPathExtension("m4a")
        if guardar {
            try? FileManager.default.removeItem(at: destino)
            if (try? FileManager.default.moveItem(at: tmp, to: destino)) != nil {
                dicho = "Guardada para la próxima clase de \(clase)"
            } else {
                dicho = "No se pudo guardar"
            }
        } else {
            try? FileManager.default.removeItem(at: tmp)
            dicho = "Descartada"
        }
    }
}

struct VistaGrabadoraDeClase: View {
    @ObservedObject var g: GrabadoraDeClase
    let cerrar: () -> Void

    var body: some View {
        VStack(spacing: 14) {
            Text("Nota de voz para la próxima clase").font(.subheadline).foregroundStyle(Paleta.v2.gris)
            Text(g.clase).font(.title3.bold()).foregroundStyle(Paleta.v2.texto)
            if let d = g.dicho {
                Text(d).font(.callout).foregroundStyle(Paleta.v2.texto)
                    .task {
                        try? await Task.sleep(for: .seconds(1.6))
                        cerrar()
                    }
            } else {
                HStack(spacing: 8) {
                    Image(systemName: "mic.fill").foregroundStyle(g.grabando ? Paleta.v2.rojo : Paleta.v2.gris)
                    Text(g.grabando ? "Grabando…" : "Preparando…").foregroundStyle(Paleta.v2.texto)
                }
                HStack(spacing: 12) {
                    BotonCabecera(rotulo: "Descartar") {
                        if g.grabando { g.parar(guardar: false) } else { cerrar() }
                    }
                    .keyboardShortcut(.cancelAction)
                    BotonCabecera(icono: "checkmark", rotulo: "Guardar", activo: true) { g.parar(guardar: true) }
                        .keyboardShortcut(.defaultAction)
                        .disabled(!g.grabando)
                }
            }
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Paleta.v2.fondo.ignoresSafeArea())
        .interactiveDismissDisabled(g.grabando)
    }
}
