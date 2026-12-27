// **Como se ve lo que pasa ahora**, en la isla y en la pantalla de bloqueo.
// Aqui, y no en la extension, para que la app lo ensene en las capturas
// (`GaleriaEnVivo`, `-PixPinSeccion envivo`).

import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit
#if PINDESK_APP
import PixPinKit
#endif

extension ActividadDePinDesk.Proximo {
    var icono: String { llamada ? "phone.fill" : "bell.fill" }
    var color: Color { llamada ? .green : .orange }
}

extension ActividadDePinDesk {
    /// Cuenta hacia atras (y no lo que se lleva).
    var haciaAtras: Bool { clase == .temporizador || clase == .aviso }
}

/// Lo que hay que pintar.
struct EnVivo {
    let attributes: ActividadDePinDesk
    let state: ActividadDePinDesk.ContentState
    var isStale = false

    var enPausa: Bool { state.pausa != nil }
    /// Los que aun no llegaron: pasado el primero, cuenta el siguiente.
    var vienen: [ActividadDePinDesk.Proximo] { (state.lista ?? []).filter { $0.cuando > Date() } }
    /// Hasta cuando cuenta el reloj.
    var hasta: Date { attributes.clase == .aviso ? vienen.first?.cuando ?? state.cuando : state.cuando }
    var acabado: Bool { attributes.haciaAtras && (hasta <= Date() || (isStale && attributes.clase == .temporizador)) }

    var icono: String {
        switch attributes.clase {
        case .clase: "graduationcap.fill"
        case .nota: "mic.fill"
        case .temporizador: "timer"
        case .aviso: (vienen.first ?? state.lista?.last)?.icono ?? "bell.fill"
        case .letra: "music.note"
        }
    }

    var color: Color {
        switch attributes.clase {
        case .temporizador: .orange
        case .aviso: (vienen.first ?? state.lista?.last)?.color ?? .orange
        case .clase, .nota: .red
        case .letra: .pink
        }
    }

    var titulo: String {
        switch attributes.clase {
        case .aviso: (vienen.first ?? state.lista?.last)?.titulo ?? attributes.titulo
        case .letra: state.letra?.cancion ?? attributes.titulo
        default: attributes.titulo
        }
    }

    /// A donde lleva tocarla.
    var enlace: URL? {
        switch attributes.clase {
        case .aviso: URL(string: "pindesk://recordatorios")
        case .letra: URL(string: "pindesk://letra")
        default: nil
        }
    }

    var dicho: String {
        switch attributes.clase {
        case .temporizador: acabado ? "Terminado" : "Temporizador"
        case .clase: enPausa ? "En pausa" : "Grabando la clase"
        case .nota: "Grabando"
        case .aviso: acabado ? "Es la hora"
            : (vienen.first?.llamada == true ? "Te llamará a las " : "A las ") + hasta.formatted(date: .omitted, time: .shortened)
        case .letra: state.letra?.sonando == true ? "Sonando" : "En pausa"
        }
    }
}

/// El reloj: lo llevado, lo que falta o, en pausa, quieto.
struct Reloj: View {
    let c: EnVivo

    var body: some View {
        Group {
            if let p = c.state.pausa {
                Text(Duration.seconds(p).formatted(.time(pattern: p >= 3600 ? .hourMinuteSecond : .minuteSecond)))
            } else if c.acabado {
                Text("0:00")
            } else if c.attributes.haciaAtras {
                Text(timerInterval: Date.now ... max(c.hasta, .now), countsDown: true)
            } else {
                Text(c.state.cuando, style: .timer)
            }
        }
        .monospacedDigit()
        .multilineTextAlignment(.trailing)
        .lineLimit(1)
        .minimumScaleFactor(0.7)
    }
}

/// Pausar (solo una clase) y terminar; de un aviso, hecho.
struct Botones: View {
    let c: EnVivo

    @ViewBuilder var body: some View {
        switch c.attributes.clase {
        case .temporizador: EmptyView()
        case .letra: EmptyView()
        case .aviso:
            // Con varios, el sitio es para la lista.
            if c.vienen.count < 2, let id = (c.vienen.first ?? c.state.lista?.last)?.marcar {
                Button(intent: MarcarDesdeFuera(id, hecho: true)) {
                    Label("Hecho", systemImage: "checkmark").frame(maxWidth: .infinity)
                }
                .tint(.green)
                .font(.subheadline.weight(.semibold))
                .buttonStyle(.bordered)
                .buttonBorderShape(.capsule)
            }
        case .clase, .nota: deGrabar
        }
    }

    private var deGrabar: some View {
        HStack(spacing: 10) {
            if c.attributes.clase == .clase {
                Button(intent: PausarLaGrabacion()) {
                    Label(c.enPausa ? "Seguir" : "Pausar", systemImage: c.enPausa ? "record.circle" : "pause.fill")
                        .frame(maxWidth: .infinity)
                }
                .tint(.gray)
            }
            Button(intent: TerminarLaGrabacion()) {
                Label("Terminar", systemImage: "stop.fill").frame(maxWidth: .infinity)
            }
            .tint(.red)
        }
        .font(.subheadline.weight(.semibold))
        .buttonStyle(.bordered)
        .buttonBorderShape(.capsule)
    }
}

/// Los que vienen despues del primero: nombre y hora, cada uno de su color. De
/// tres en tres: la isla no se desplaza con el dedo, y se pasan con sus botones.
struct LosSiguientes: View {
    let c: EnVivo

    var body: some View {
        let todos = Array(c.vienen.dropFirst())
        let t = ActividadDePinDesk.ContentState.trozo(todos.count, pagina: c.state.pagina)
        HStack(spacing: 10) {
            VStack(spacing: 5) {
                ForEach(Array(t.cuales), id: \.self) { fila(todos[$0]) }
                // El mismo alto en la ultima, que los botones no se muevan.
                if t.de > 1, t.cuales.count < ActividadDePinDesk.ContentState.porPagina {
                    ForEach(t.cuales.count ..< ActividadDePinDesk.ContentState.porPagina, id: \.self) { _ in Color.clear.frame(height: 22) }
                }
            }
            if t.de > 1 {
                VStack(spacing: 3) {
                    pasar(-1, "chevron.up", "Avisos anteriores", se: t.pagina > 0)
                    Text("\(t.pagina + 1)/\(t.de)").font(.system(size: 10, weight: .semibold).monospacedDigit()).foregroundStyle(.secondary)
                    pasar(1, "chevron.down", "Más avisos", se: t.pagina < t.de - 1)
                }
            }
        }
    }

    private func pasar(_ n: Int, _ icono: String, _ nombre: String, se puede: Bool) -> some View {
        Button(intent: PasarLosAvisos(n)) {
            Image(systemName: icono).font(.system(size: 14, weight: .bold))
                .frame(width: 44, height: 30).background(.fill.tertiary, in: Capsule())
        }
        .buttonStyle(.plain)
        .disabled(!puede)
        .opacity(puede ? 1 : 0.35)
        .accessibilityLabel(nombre)
    }

    private func fila(_ p: ActividadDePinDesk.Proximo) -> some View {
        HStack(spacing: 8) {
            Image(systemName: p.icono).font(.system(size: 11, weight: .bold)).foregroundStyle(.white)
                .frame(width: 22, height: 22).background(p.color, in: Circle())
            Text(p.titulo).font(.subheadline.weight(.medium)).lineLimit(1)
            Spacer(minLength: 6)
            Text(cuando(p.cuando)).font(.subheadline.weight(.semibold).monospacedDigit()).foregroundStyle(p.color)
                .lineLimit(1).fixedSize()
        }
        .frame(height: 22)
    }

    /// La hora, y el dia si no es hoy.
    private func cuando(_ d: Date) -> String {
        let hora = d.formatted(date: .omitted, time: .shortened)
        return Calendar.current.isDateInToday(d) ? hora : d.formatted(.dateTime.weekday(.abbreviated)) + " " + hora
    }
}

/// La letra: la linea que se canta, con lo que lleva, y la que viene.
struct LaLetra: View {
    let l: ActividadDePinDesk.Letra
    var conAntes = false

    var body: some View {
        VStack(spacing: 4) {
            if conAntes, !l.antes.isEmpty { Text(l.antes).font(.subheadline).foregroundStyle(.secondary).lineLimit(1) }
            Text(l.ahora).font(.title3.weight(.bold)).lineLimit(2).minimumScaleFactor(0.7).multilineTextAlignment(.center)
                .contentTransition(.opacity).id(l.ahora)
            if l.sonando, l.hasta > l.desde {
                ProgressView(timerInterval: l.desde ... l.hasta, countsDown: false, label: { EmptyView() }, currentValueLabel: { EmptyView() })
                    .progressViewStyle(.linear).tint(.pink).padding(.horizontal, 24)
            }
            if !l.luego.isEmpty { Text(l.luego).font(.subheadline).foregroundStyle(.secondary).lineLimit(1) }
        }
        .frame(maxWidth: .infinity)
    }
}

struct PausaDeLaMusica: View {
    let sonando: Bool

    var body: some View {
        Button(intent: AlternarLaMusica()) {
            Image(systemName: sonando ? "pause.fill" : "play.fill").font(.title3).frame(width: 40, height: 40)
        }
        .buttonStyle(.plain)
    }
}

struct EnElBloqueo: View {
    let c: EnVivo

    var body: some View {
        if let l = c.state.letra {
            VStack(spacing: 8) {
                HStack {
                    Label(l.cancion, systemImage: "music.note").font(.subheadline.weight(.semibold)).foregroundStyle(.secondary).lineLimit(1)
                    Spacer()
                    PausaDeLaMusica(sonando: l.sonando)
                }
                LaLetra(l: l, conAntes: true)
            }
            .padding(14)
        } else {
            normal
        }
    }

    private var normal: some View {
        VStack(spacing: 12) {
            HStack(spacing: 12) {
                Image(systemName: c.icono).font(.title2)
                    .foregroundStyle(c.enPausa ? Color.secondary : c.color)
                    .frame(width: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.titulo).font(.headline).lineLimit(1)
                    Text(c.dicho).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                Reloj(c: c).font(.title.weight(.medium)).frame(maxWidth: 120, alignment: .trailing)
            }
            if c.vienen.count > 1 { LosSiguientes(c: c) }
            Botones(c: c)
        }
        .padding(16)
    }
}

/// La isla abierta: arriba, que es y el reloj; debajo, la lista o la letra.
struct AbajoEnLaIsla: View {
    let c: EnVivo

    var body: some View {
        if let l = c.state.letra {
            // La de antes, si caben las tres.
            LaLetra(l: l, conAntes: l.ahora.count <= 28)
        } else {
            if c.vienen.count > 1 { LosSiguientes(c: c) }
            Botones(c: c)
        }
    }
}

#if PINDESK_APP
/// Las tres formas de lo que esta en vivo, para las capturas.
struct GaleriaEnVivo: View {
    private static let ahora = Date()

    private static func aviso(_ t: String, _ min: Double, _ llamada: Bool) -> ActividadDePinDesk.Proximo {
        .init(titulo: t, cuando: ahora.addingTimeInterval(min * 60), llamada: llamada, marcar: "x")
    }

    private static let avisos = EnVivo(
        attributes: ActividadDePinDesk(id: "a", clase: .aviso, titulo: "Próximos avisos"),
        state: .init(cuando: ahora.addingTimeInterval(1500),
                     lista: [aviso("Llamar al ingeniero Ramos", 25, true), aviso("Revisar el encofrado", 80, false),
                             aviso("Enviar el presupuesto", 200, false), aviso("Recoger los planos", 260, false),
                             aviso("Llamar al proveedor", 1500, true), aviso("Pagar el concreto", 2900, false)]))
    private static let musica = EnVivo(
        attributes: ActividadDePinDesk(id: "l", clase: .letra, titulo: "Música"),
        state: .init(cuando: ahora, letra: .init(cancion: "Mi canción", antes: "La línea que ya se cantó", ahora: "La línea que se canta ahora",
                                                 luego: "Y la que viene después", desde: ahora.addingTimeInterval(-2),
                                                 hasta: ahora.addingTimeInterval(30), sonando: true)))

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            rotulo("Isla, cerrada")
            HStack(spacing: 14) { cerrada(Self.avisos); cerrada(Self.musica) }
            rotulo("Isla, manteniéndola pulsada")
            abierta(Self.avisos)
            abierta(Self.musica)
            rotulo("Pantalla de bloqueo")
            bloqueo(Self.avisos)
            bloqueo(Self.musica)
            Spacer(minLength: 0)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(uiColor: .systemGroupedBackground))
    }

    private func rotulo(_ t: String) -> some View { Text(t).font(.footnote.weight(.semibold)).foregroundStyle(.secondary) }

    private func cerrada(_ c: EnVivo) -> some View {
        HStack {
            Image(systemName: c.icono).foregroundStyle(c.color)
            Spacer()
            if c.state.letra != nil {
                Image(systemName: "waveform").foregroundStyle(.pink)
            } else {
                Reloj(c: c).font(.caption.weight(.semibold)).frame(maxWidth: 52)
            }
        }
        .padding(.horizontal, 12)
        .frame(width: 166, height: 37)
        .foregroundStyle(.white)
        .background(.black, in: Capsule())
        .environment(\.colorScheme, .dark)
    }

    private func abierta(_ c: EnVivo) -> some View {
        VStack(spacing: 10) {
            HStack {
                Image(systemName: c.icono).font(.title2).foregroundStyle(c.color)
                Spacer(minLength: 6)
                VStack(spacing: 0) {
                    Text(c.titulo).font(.headline).lineLimit(1)
                    Text(c.dicho).font(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength: 6)
                if let l = c.state.letra { PausaDeLaMusica(sonando: l.sonando) } else {
                    Reloj(c: c).font(.title2.weight(.medium)).frame(maxWidth: 80, alignment: .trailing)
                }
            }
            AbajoEnLaIsla(c: c)
        }
        .padding(18)
        .foregroundStyle(.white)
        .background(.black, in: RoundedRectangle(cornerRadius: 40, style: .continuous))
        .environment(\.colorScheme, .dark)
    }

    private func bloqueo(_ c: EnVivo) -> some View {
        EnElBloqueo(c: c).background(.background, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
    }
}
#endif
