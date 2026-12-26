// **Lo que pasa ahora, en la isla y en la pantalla de bloqueo**: lo que se
// graba (con pausar y terminar), el temporizador en marcha, los recordatorios y
// las llamadas que vienen y la letra de lo que suena. Los datos los pone la app
// (`Sistema/ActividadesEnVivo.swift`); el reloj corre solo. Tocarla abre la app
// en la lista o en el karaoke; mantenerla, los ensena sin salir de donde se este.

import ActivityKit
import SwiftUI
import WidgetKit

struct ActividadEnVivo: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: ActividadDePinDesk.self) { x in
            let c = EnVivo(attributes: x.attributes, state: x.state, isStale: x.isStale)
            EnElBloqueo(c: c).widgetURL(c.enlace)
        } dynamicIsland: { x in
            let c = EnVivo(attributes: x.attributes, state: x.state, isStale: x.isStale)
            return DynamicIsland {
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
                    AbajoEnLaIsla(c: c)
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
