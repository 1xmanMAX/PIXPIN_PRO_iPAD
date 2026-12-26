// **Lo que pasa ahora, en la isla y en la pantalla de bloqueo**: lo que se
// graba (con pausar y terminar), el temporizador en marcha, los recordatorios y
// las llamadas que vienen y la letra de lo que suena. Los datos los pone la app
// (`Sistema/ActividadesEnVivo.swift`); el reloj corre solo. Tocarla abre la app
// en la lista o en el karaoke; mantenerla, los ensena sin salir de donde se este.

import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit

private extension ActividadDePinDesk.Proximo {
    var icono: String { llamada ? "phone.fill" : "bell.fill" }
    var color: Color { llamada ? .green : .orange }
}

private extension ActividadDePinDesk {
    /// Cuenta hacia atras (y no lo que se lleva).
    var haciaAtras: Bool { clase == .temporizador || clase == .aviso }
}

private typealias Contexto = ActivityViewContext<ActividadDePinDesk>

private extension ActivityViewContext where Attributes == ActividadDePinDesk {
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
private struct Reloj: View {
    let c: Contexto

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
private struct Botones: View {
    let c: Contexto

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

/// Los que vienen despues del primero: nombre y hora, cada uno de su color.
private struct LosSiguientes: View {
    let c: Contexto
    let tope: Int

    var body: some View {
        VStack(spacing: 5) {
            ForEach(Array(c.vienen.dropFirst().prefix(tope).enumerated()), id: \.offset) { _, p in
                HStack(spacing: 8) {
                    Image(systemName: p.icono).font(.system(size: 11, weight: .bold)).foregroundStyle(.white)
                        .frame(width: 22, height: 22).background(p.color, in: Circle())
                    Text(p.titulo).font(.subheadline.weight(.medium)).lineLimit(1)
                    Spacer(minLength: 6)
                    Text(p.cuando, style: .time).font(.subheadline.weight(.semibold).monospacedDigit()).foregroundStyle(p.color)
                }
            }
        }
    }
}

/// La letra: la linea que se canta, con lo que lleva, y la que viene.
private struct LaLetra: View {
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

private struct PausaDeLaMusica: View {
    let sonando: Bool

    var body: some View {
        Button(intent: AlternarLaMusica()) {
            Image(systemName: sonando ? "pause.fill" : "play.fill").font(.title3).frame(width: 40, height: 40)
        }
        .buttonStyle(.plain)
    }
}

private struct EnElBloqueo: View {
    let c: Contexto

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
            if c.vienen.count > 1 { LosSiguientes(c: c, tope: 3) }
            Botones(c: c)
        }
        .padding(16)
    }
}

struct ActividadEnVivo: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: ActividadDePinDesk.self) { c in
            EnElBloqueo(c: c).widgetURL(c.enlace)
        } dynamicIsland: { c in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Image(systemName: c.icono).font(.title2)
                        .foregroundStyle(c.enPausa ? Color.secondary : c.color)
                        .padding(.leading, 4)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    if let l = c.state.letra {
                        PausaDeLaMusica(sonando: l.sonando)
                    } else {
                        Reloj(c: c).font(.title2.weight(.medium)).frame(maxWidth: 90, alignment: .trailing)
                    }
                }
                DynamicIslandExpandedRegion(.center) {
                    VStack(spacing: 0) {
                        Text(c.titulo).font(.headline).lineLimit(1)
                        Text(c.dicho).font(.caption).foregroundStyle(.secondary)
                    }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    if let l = c.state.letra {
                        LaLetra(l: l)
                    } else {
                        if c.vienen.count > 1 { LosSiguientes(c: c, tope: 3) }
                        Botones(c: c)
                    }
                }
            } compactLeading: {
                Image(systemName: c.icono).foregroundStyle(c.enPausa ? Color.secondary : c.color)
            } compactTrailing: {
                // El reloj del sistema pide todo el ancho: se le pone tope.
                if let l = c.state.letra {
                    Image(systemName: l.sonando ? "waveform" : "pause.fill").foregroundStyle(.pink)
                } else {
                    Reloj(c: c).font(.caption.weight(.semibold)).frame(maxWidth: 52)
                }
            } minimal: {
                Image(systemName: c.icono).foregroundStyle(c.enPausa ? Color.secondary : c.color)
            }
            .keylineTint(c.color)
            .widgetURL(c.enlace)
        }
    }
}
