// **La barra de apuntar tareas, abajo como la del chat** (el usuario, 24-dic,
// y Android 8/9-dic: `CampoDeApuntar`, `BotonDeEnviar`):
//
// - el clip (camara, fotos, archivos), el texto, el microfono y enviar;
// - **un toque en enviar la apunta; mantenerlo pulsado** abre la hoja de la
//   hora y la forma: una notificacion, una llamada o una llamada con mi voz;
// - el microfono dicta y ademas graba: la grabacion espera encima de la
//   caja (se oye, se quita) y va con la tarea; en «con mi voz» es lo que
//   suena al contestar.
//
// Adonde va lo dice la propia caja («Añadir a «Casa»…»): la lista que se ve.

import AVFoundation
import PhotosUI
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Como avisa una tarea a su hora (los niveles del nucleo; el escalonado, el
/// 3, se elige en Ajustes: aqui, lo justo).
enum ComoAvisa: UInt8, CaseIterable, Identifiable {
    case notificacion = 1, llamada = 2, voz = 4

    var id: UInt8 { rawValue }

    init(nivel: UInt8) { self = nivel == 4 ? .voz : nivel >= 2 ? .llamada : .notificacion }

    var titulo: String {
        switch self {
        case .notificacion: "Notificación"
        case .llamada: "Llamada"
        case .voz: "Con mi voz"
        }
    }

    var icono: String {
        switch self {
        case .notificacion: "bell.fill"
        case .llamada: "phone.fill"
        case .voz: "waveform"
        }
    }

    var color: Color {
        switch self {
        case .notificacion: .orange
        case .llamada: .green
        case .voz: .purple
        }
    }

    var explica: String {
        switch self {
        case .notificacion: "Un aviso en la pantalla."
        case .llamada: "Suena como una llamada y, al contestar, te lo lee."
        case .voz: "Suena como una llamada y, al contestar, oyes tu grabación."
        }
    }
}

/// Lo elegido en la hoja.
struct AvisoElegido: Equatable {
    var cuando: Date
    var forma: ComoAvisa

    /// «hoy a las 7:31», «mañana a las 9:00», «el jue 31 dic a las 9:00».
    static func momento(_ d: Date, ahora: Date = Date(), calendario c: Calendar = .current) -> String {
        let hora = d.formatted(date: .omitted, time: .shortened)
        if c.isDate(d, inSameDayAs: ahora) { return "hoy a las \(hora)" }
        if let m = c.date(byAdding: .day, value: 1, to: ahora), c.isDate(d, inSameDayAs: m) { return "mañana a las \(hora)" }
        return "el \(d.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))) a las \(hora)"
    }

    /// Lo que va a pasar: «Te llamará hoy a las 7:31».
    func frase(ahora: Date = Date()) -> String {
        (forma == .notificacion ? "Te avisará " : "Te llamará ") + Self.momento(cuando, ahora: ahora)
    }

    /// Lo que dice el boton: «Llamarme hoy a las 7:31».
    func boton(ahora: Date = Date()) -> String {
        (forma == .notificacion ? "Recordarme " : "Llamarme ") + Self.momento(cuando, ahora: ahora)
    }
}

// MARK: - La hoja de la hora y la forma

/// **Cuando y como** (el `SelectorDeFechaHora` de Android): los atajos, las
/// ruedas, la forma en tres botones y uno grande que dice lo que va a pasar.
struct HojaDeAviso: View {
    let tarea: String
    let inicial: Date?
    /// Si la tarea lleva una grabacion que pueda sonar.
    let conVoz: Bool
    let formaInicial: ComoAvisa?
    /// En el chat no hay grabacion que valga: solo avisar o llamar.
    var sinVoz = false
    let hecho: (AvisoElegido) -> Void

    @State private var cuando = Date()
    @State private var forma = ComoAvisa.notificacion
    @State private var alto: CGFloat = 470
    /// La ultima elegida: suele ser la misma.
    @AppStorage("PixPinFormaDeAviso") private var ultima = 1
    @Environment(\.dismiss) private var cerrar

    private struct Atajo: Identifiable {
        let nombre: String
        let cuando: Date
        var id: String { nombre }
    }

    private var atajos: [Atajo] {
        let ahora = Date()
        var v = [Atajo(nombre: "En 10 min", cuando: ahora.addingTimeInterval(600)),
                 Atajo(nombre: "En 1 hora", cuando: ahora.addingTimeInterval(3600))]
        let tarde = AtajosDeHora.aLas(18, dias: 0, ahora: ahora)
        if Calendar.current.isDate(tarde, inSameDayAs: ahora) { v.append(Atajo(nombre: "Esta tarde", cuando: tarde)) }
        v.append(Atajo(nombre: "Mañana 9:00", cuando: AtajosDeHora.aLas(9, dias: 1, ahora: ahora)))
        return v
    }

    var body: some View {
        let elegido = AvisoElegido(cuando: cuando, forma: forma)
        VStack(spacing: 14) {
            HStack(spacing: 10) {
                Image(systemName: forma.icono).font(.system(size: 18, weight: .semibold)).foregroundStyle(.white)
                    .frame(width: 38, height: 38).background(forma.color.gradient, in: Circle())
                VStack(alignment: .leading, spacing: 1) {
                    Text("¿Cuándo y cómo?").font(.headline)
                    Text(tarea).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
                Button { cerrar() } label: {
                    Image(systemName: "xmark").font(.system(size: 14, weight: .semibold)).foregroundStyle(.secondary)
                        .frame(width: 34, height: 34).background(Color.secondary.opacity(0.14), in: Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Cerrar")
            }
            ScrollView(.horizontal) {
                HStack(spacing: 8) {
                    ForEach(atajos) { a in
                        Button(a.nombre) { withAnimation { cuando = a.cuando } }
                            .font(.subheadline.weight(.medium))
                            .buttonStyle(.bordered).buttonBorderShape(.capsule)
                    }
                }
            }
            .scrollIndicators(.hidden)
            DatePicker("Cuándo", selection: $cuando, in: Date()..., displayedComponents: [.date, .hourAndMinute])
                .datePickerStyle(.wheel)
                .labelsHidden()
                .frame(height: 150)
                .clipped()
            HStack(spacing: 8) { ForEach(ComoAvisa.allCases.filter { !sinVoz || $0 != .voz }) { boton($0) } }
            Text(conVoz || sinVoz || forma != .notificacion ? forma.explica
                : "Para que suene tu voz, graba antes la tarea con el micrófono.")
                .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
                .fixedSize(horizontal: false, vertical: true)
            Button {
                ultima = Int(forma.rawValue)
                hecho(elegido)
                cerrar()
            } label: {
                Text(elegido.boton()).font(.system(size: 17, weight: .semibold))
                    .lineLimit(1).minimumScaleFactor(0.7)
                    .frame(maxWidth: .infinity, minHeight: 32)
            }
            .buttonStyle(.borderedProminent)
            .buttonBorderShape(.capsule)
            .controlSize(.large)
            .tint(forma.color)
        }
        .padding(.horizontal, 18)
        .padding(.top, 20)
        .padding(.bottom, 8)
        .frame(maxWidth: 460)
        .fixedSize(horizontal: false, vertical: true)
        // Del alto justo: queda abajo, al alcance del dedo.
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { alto = $0 }
        .presentationDetents([.height(alto)])
        .presentationDragIndicator(.visible)
        .sensoryFeedback(.selection, trigger: forma)
        .onAppear {
            cuando = max(inicial ?? Date().addingTimeInterval(3600), Date().addingTimeInterval(60))
            let suya = formaInicial ?? (conVoz ? .voz : ComoAvisa(rawValue: UInt8(clamping: ultima)) ?? .notificacion)
            forma = suya == .voz && !conVoz ? .llamada : suya
        }
    }

    private func boton(_ f: ComoAvisa) -> some View {
        let si = forma == f, puede = f != .voz || conVoz
        return Button { forma = f } label: {
            VStack(spacing: 6) {
                Image(systemName: f.icono).font(.system(size: 20))
                Text(f.titulo).font(.footnote.weight(.medium)).lineLimit(1).minimumScaleFactor(0.8)
            }
            .foregroundStyle(si ? Color.white : f.color)
            .frame(maxWidth: .infinity, minHeight: 64)
            .background(si ? AnyShapeStyle(f.color.gradient) : AnyShapeStyle(f.color.opacity(0.13)),
                        in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 16))
        }
        .buttonStyle(.plain)
        .disabled(!puede)
        .opacity(puede ? 1 : 0.4)
        .accessibilityAddTraits(si ? .isSelected : [])
    }
}

// MARK: - Oir lo grabado

/// Suena la grabacion que espera en la barra, para comprobarla.
@MainActor
final class EscuchaPrevia: NSObject, ObservableObject, AVAudioPlayerDelegate {
    @Published private(set) var suena: URL?
    private var reproductor: AVAudioPlayer?

    func alternar(_ url: URL) {
        if suena == url { return parar() }
        parar()
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio)
        try? AVAudioSession.sharedInstance().setActive(true)
        guard let r = try? AVAudioPlayer(contentsOf: url) else { return }
        r.delegate = self
        r.play()
        reproductor = r
        suena = url
    }

    func parar() {
        reproductor?.stop()
        reproductor = nil
        suena = nil
    }

    nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully flag: Bool) {
        DispatchQueue.main.async { MainActor.assumeIsolated { self.parar() } }
    }

    static func esAudio(_ u: URL) -> Bool { UTType(filenameExtension: u.pathExtension)?.conforms(to: .audio) == true }

    static func esFoto(_ u: URL) -> Bool { UTType(filenameExtension: u.pathExtension)?.conforms(to: .image) == true }
}

// MARK: - La barra

struct BarraDeApuntar<Delante: View>: View {
    /// Lo que dice la caja vacia: adonde ira.
    let pista: String
    var foco: FocusState<Bool>.Binding
    /// Apunta; con aviso, a esa hora y de esa forma.
    let apuntar: (String, [URL], AvisoElegido?) -> Void
    /// Lo que va antes del clip (el libro, en el iPad).
    @ViewBuilder let delante: () -> Delante

    @State private var texto = ""
    @State private var adjuntos: [URL] = []
    @StateObject private var dictado = DictadoAsistente()
    @StateObject private var escucha = EscuchaPrevia()
    @State private var eligiendoFotos = false
    @State private var elegidas: [PhotosPickerItem] = []
    @State private var eligiendoArchivos = false
    @State private var camara = false
    @State private var poniendoHora = false
    /// Lo que se pidio con el microfono abierto: se hace al cerrarlo.
    @State private var alCerrarMicro: (() -> Void)?
    /// Ya se sabe lo de mantener pulsado: la pista sobra.
    @AppStorage("PixPinSabeMantenerEnviar") private var sabeMantener = false

    private var hayAlgo: Bool { !texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !adjuntos.isEmpty || dictado.escuchando }
    private var hayVoz: Bool { adjuntos.contains(where: EscuchaPrevia.esAudio) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if !adjuntos.isEmpty { pendientes }
            if let bajo = lineaDeAyuda {
                Text(bajo).font(.system(size: 12.5)).foregroundStyle(Paleta.v2.gris).lineLimit(1)
                    .padding(.horizontal, 14)
                    .transition(.opacity)
            }
            HStack(alignment: .bottom, spacing: 2) {
                delante()
                clip
                TextField("", text: $texto, prompt: Text(dictado.escuchando ? "Te escucho…" : pista).foregroundStyle(Paleta.v2.gris),
                          axis: .vertical)
                    .lineLimit(1 ... 4)
                    .textFieldStyle(.plain)
                    .font(.system(size: 17))
                    .foregroundStyle(Paleta.v2.texto)
                    .focused(foco)
                    .submitLabel(.send)
                    // Intro apunta (la caja crece, pero una tarea es una linea).
                    .onChange(of: texto) { _, t in
                        guard t.contains("\n") else { return }
                        texto = t.replacingOccurrences(of: "\n", with: "")
                        mandar(nil)
                    }
                    .padding(.vertical, 11)
                    .frame(maxWidth: .infinity)
                microfono
                enviar
            }
            .padding(.horizontal, 5)
            .cristal(RoundedRectangle(cornerRadius: 24, style: .continuous))
        }
        .padding(.horizontal, 12)
        .padding(.top, 6)
        .padding(.bottom, 8)
        .animation(.easeOut(duration: 0.18), value: adjuntos)
        .photosPicker(isPresented: $eligiendoFotos, selection: $elegidas, matching: .images)
        .onChange(of: elegidas) { _, items in
            guard !items.isEmpty else { return }
            elegidas = []
            Task { await traer(items) }
        }
        .fileImporter(isPresented: $eligiendoArchivos, allowedContentTypes: [.item], allowsMultipleSelection: true) { r in
            if case let .success(urls) = r { traerArchivos(urls) }
        }
        .fullScreenCover(isPresented: $camara) {
            CamaraChat(alHacer: { foto in
                if let d = foto.jpegData(compressionQuality: 0.85) { guardarFoto(d, "jpg") }
            }, alAcabar: { camara = false })
            .ignoresSafeArea()
        }
        .sheet(isPresented: $poniendoHora) {
            HojaDeAviso(tarea: tituloDeAhora, inicial: horaEscrita, conVoz: hayVoz, formaInicial: nil) { mandar($0) }
        }
        .onDisappear {
            dictado.parar()
            escucha.parar()
        }
        .task {
            // Las capturas (`-PixPinModo aviso`).
            if UserDefaults.standard.string(forKey: "PixPinModo") == "aviso" {
                try? await Task.sleep(for: .seconds(1))
                texto = "Hacer la tesis"
                poniendoHora = true
            }
        }
    }

    // MARK: Lo que espera encima

    private var pendientes: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                ForEach(adjuntos, id: \.self) { u in
                    HStack(spacing: 6) {
                        if EscuchaPrevia.esAudio(u) {
                            Button { escucha.alternar(u) } label: {
                                Label("Tu voz", systemImage: escucha.suena == u ? "stop.fill" : "play.fill")
                                    .font(.subheadline.weight(.medium)).foregroundStyle(.purple)
                            }
                            .buttonStyle(.plain)
                        } else if EscuchaPrevia.esFoto(u), let img = UIImage(contentsOfFile: u.path)?.preparingThumbnail(of: CGSize(width: 96, height: 96)) {
                            Image(uiImage: img).resizable().scaledToFill().frame(width: 34, height: 34)
                                .clipShape(RoundedRectangle(cornerRadius: 7))
                        } else {
                            Label(u.lastPathComponent, systemImage: "doc").font(.subheadline).lineLimit(1).frame(maxWidth: 160)
                        }
                        Button {
                            if escucha.suena == u { escucha.parar() }
                            adjuntos.removeAll { $0 == u }
                        } label: {
                            Image(systemName: "xmark.circle.fill").font(.system(size: 17)).foregroundStyle(Paleta.v2.gris)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Quitar")
                    }
                    .padding(.horizontal, 10)
                    .frame(height: 44)
                    .background(Paleta.v2.tarjeta, in: Capsule())
                }
            }
            .padding(.horizontal, 4)
        }
        .scrollIndicators(.hidden)
    }

    /// Como quedara lo escrito o, sin nada que decir, el truco de enviar.
    private var lineaDeAyuda: String? {
        if dictado.escuchando { return nil }
        if let q = ComoQuedaraTarea.vista(texto) { return q }
        return hayAlgo && !sabeMantener ? "Mantén pulsado enviar para ponerle hora o que te llame" : nil
    }

    // MARK: Los botones

    private var clip: some View {
        Menu {
            Button { camara = true } label: { Label("Cámara", systemImage: "camera") }
                .disabled(!UIImagePickerController.isSourceTypeAvailable(.camera))
            Button { eligiendoFotos = true } label: { Label(Lengua.t("tareas-adjuntar-galeria"), systemImage: "photo") }
            Button { eligiendoArchivos = true } label: { Label(Lengua.t("tareas-adjuntar-archivo"), systemImage: "folder") }
        } label: {
            Image(systemName: "paperclip").font(.system(size: 19, weight: .medium)).foregroundStyle(Paleta.v2.gris)
                .frame(width: 40, height: 44).contentShape(Rectangle())
        }
        .accessibilityLabel(Lengua.t("tareas-adjuntar"))
    }

    private var microfono: some View {
        Button(action: alternarMicro) {
            HStack(spacing: 5) {
                Image(systemName: dictado.escuchando ? "stop.fill" : "mic").font(.system(size: 19, weight: .medium))
                if dictado.escuchando, let d = dictado.desde {
                    Text(d, style: .timer).font(.footnote.monospacedDigit()).frame(width: 38)
                }
            }
            .foregroundStyle(dictado.escuchando ? Color.red : Paleta.v2.gris)
            .frame(minWidth: 40, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(dictado.escuchando ? "Dejar de grabar" : "Decir la tarea")
    }

    /// Un toque apunta; mantenerlo, la hora y la forma.
    private var enviar: some View {
        Image(systemName: "paperplane.fill")
            .font(.system(size: 17, weight: .semibold))
            .foregroundStyle(hayAlgo ? Color.white : Paleta.v2.gris.opacity(0.6))
            .frame(width: 38, height: 38)
            .background(hayAlgo ? AnyShapeStyle(Paleta.v2.acento) : AnyShapeStyle(Color.primary.opacity(0.08)), in: Circle())
            .frame(width: 44, height: 44)
            .contentShape(Circle())
            .onTapGesture { mandar(nil) }
            .onLongPressGesture(minimumDuration: 0.35) { conHora() }
            .allowsHitTesting(hayAlgo)
            .accessibilityElement()
            .accessibilityLabel("Enviar. Mantén pulsado para ponerle hora")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { mandar(nil) }
            .accessibilityAction(named: "Enviar con hora") { conHora() }
    }

    // MARK: Lo que hacen

    private var tituloDeAhora: String {
        let t = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        return t.isEmpty ? (hayVoz ? "Nota de voz" : "Tarea nueva") : t
    }

    /// La hora que ya dice lo escrito («a las 5»), para empezar por ella.
    private var horaEscrita: Date? {
        let d = desfaseLocalMs()
        return marcasDeTarea(texto: tareaEntendida(texto: texto, desfaseMs: d), desfaseMs: d).horaMs.map(fechaDeLocales)
    }

    private func conHora() {
        guard hayAlgo else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        sabeMantener = true
        if dictado.escuchando {
            alCerrarMicro = { poniendoHora = true }
            return dictado.parar()
        }
        poniendoHora = true
    }

    private func mandar(_ aviso: AvisoElegido?) {
        guard hayAlgo else { return }
        if dictado.escuchando {
            alCerrarMicro = { mandar(aviso) }
            return dictado.parar()
        }
        let t = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty || !adjuntos.isEmpty else { return }
        let suyos = adjuntos
        escucha.parar()
        texto = ""
        adjuntos = []
        apuntar(t.isEmpty && hayVozEn(suyos) ? "Nota de voz" : t, suyos, aviso)
    }

    private func hayVozEn(_ v: [URL]) -> Bool { v.contains(where: EscuchaPrevia.esAudio) }

    /// Dicta y graba; otra vez, lo suelta.
    private func alternarMicro() {
        if dictado.escuchando { return dictado.parar() }
        escucha.parar()
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("grabacion-\(UUID().uuidString).m4a")
        Task {
            await dictado.empezar(caja: texto, grabarEn: url, alTexto: { texto = $0 }, alAcabar: { t in
                texto = t
                if let g = dictado.grabacion {
                    // Una grabacion por tarea: la nueva sustituye a la de antes.
                    adjuntos.removeAll(where: EscuchaPrevia.esAudio)
                    adjuntos.append(g)
                }
                let luego = alCerrarMicro
                alCerrarMicro = nil
                luego?()
            })
            if let a = dictado.aviso { CuadrosIPad.avisar(a) }
        }
    }

    private func guardarFoto(_ d: Data, _ ext: String) {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("pixpin-tarea-\(UUID().uuidString).\(ext)")
        if (try? d.write(to: url)) != nil { adjuntos.append(url) }
    }

    /// Las fotos elegidas, a temporales que el nucleo se lleva al apuntar.
    private func traer(_ items: [PhotosPickerItem]) async {
        for item in items {
            guard let d = try? await item.loadTransferable(type: Data.self) else { continue }
            guardarFoto(d, item.supportedContentTypes.first?.preferredFilenameExtension ?? "jpg")
        }
    }

    /// Los archivos elegidos, copiados con su nombre: el permiso de Archivos
    /// se acaba al soltarlos.
    private func traerArchivos(_ urls: [URL]) {
        for url in urls {
            let accedido = url.startAccessingSecurityScopedResource()
            defer { if accedido { url.stopAccessingSecurityScopedResource() } }
            let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("tarea-\(UUID().uuidString)")
            let copia = carpeta.appendingPathComponent(url.lastPathComponent)
            do {
                try FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
                try FileManager.default.copyItem(at: url, to: copia)
                adjuntos.append(copia)
            } catch {
                CuadrosIPad.avisar(Lengua.t("tareas-adjunto-no-se-pudo"))
            }
        }
    }
}
