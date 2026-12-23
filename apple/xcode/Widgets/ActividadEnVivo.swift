// **Lo que pasa ahora, en la isla y en la pantalla de bloqueo**: lo que se
// graba (con pausar y terminar), el temporizador en marcha y el recordatorio
// o la llamada que llega en menos de una hora (con «Hecho»). Los datos los
// pone la app (`Sistema/ActividadesEnVivo.swift`); el reloj corre solo.

import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit

private extension ActividadDePinDesk {
    var icono: String {
        switch clase {
        case .clase: "graduationcap.fill"
        case .nota: "mic.fill"
        case .temporizador: "timer"
        case .aviso: llamada == true ? "phone.fill" : "bell.fill"
        }
    }

    var color: Color {
        switch clase {
        case .temporizador: .orange
        case .aviso: llamada == true ? .green : .orange
        case .clase, .nota: .red
        }
    }

    /// Cuenta hacia atras (y no lo que se lleva).
    var haciaAtras: Bool { clase == .temporizador || clase == .aviso }
}

private typealias Contexto = ActivityViewContext<ActividadDePinDesk>

private extension ActivityViewContext where Attributes == ActividadDePinDesk {
    var enPausa: Bool { state.pausa != nil }
    var acabado: Bool { attributes.haciaAtras && (isStale || state.cuando <= Date()) }

    var dicho: String {
        switch attributes.clase {
        case .temporizador: acabado ? "Terminado" : "Temporizador"
        case .clase: enPausa ? "En pausa" : "Grabando la clase"
        case .nota: "Grabando"
        case .aviso: acabado ? "Es la hora"
            : (attributes.llamada == true ? "Te llamará a las " : "A las ") + state.cuando.formatted(date: .omitted, time: .shortened)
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
                Text(timerInterval: Date.now ... max(c.state.cuando, .now), countsDown: true)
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
        case .aviso:
            if let id = c.attributes.marcar {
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

private struct EnElBloqueo: View {
    let c: Contexto

    var body: some View {
        VStack(spacing: 12) {
            HStack(spacing: 12) {
                Image(systemName: c.attributes.icono).font(.title2)
                    .foregroundStyle(c.enPausa ? Color.secondary : c.attributes.color)
                    .frame(width: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(c.attributes.titulo).font(.headline).lineLimit(1)
                    Text(c.dicho).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                Reloj(c: c).font(.title.weight(.medium)).frame(maxWidth: 120, alignment: .trailing)
            }
            Botones(c: c)
        }
        .padding(16)
    }
}

struct ActividadEnVivo: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: ActividadDePinDesk.self) { c in
            EnElBloqueo(c: c)
        } dynamicIsland: { c in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    Image(systemName: c.attributes.icono).font(.title2)
                        .foregroundStyle(c.enPausa ? Color.secondary : c.attributes.color)
                        .padding(.leading, 4)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Reloj(c: c).font(.title2.weight(.medium)).frame(maxWidth: 90, alignment: .trailing)
                }
                DynamicIslandExpandedRegion(.center) {
                    VStack(spacing: 0) {
                        Text(c.attributes.titulo).font(.headline).lineLimit(1)
                        Text(c.dicho).font(.caption).foregroundStyle(.secondary)
                    }
                }
                DynamicIslandExpandedRegion(.bottom) {
                    Botones(c: c)
                }
            } compactLeading: {
                Image(systemName: c.attributes.icono).foregroundStyle(c.enPausa ? Color.secondary : c.attributes.color)
            } compactTrailing: {
                // El reloj del sistema pide todo el ancho: se le pone tope.
                Reloj(c: c).font(.caption.weight(.semibold)).frame(maxWidth: 48)
            } minimal: {
                Image(systemName: c.attributes.icono).foregroundStyle(c.enPausa ? Color.secondary : c.attributes.color)
            }
            .keylineTint(c.attributes.color)
        }
    }
}
