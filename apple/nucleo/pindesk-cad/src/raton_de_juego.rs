//! **El raton de juego del paseo** (12-dic-2026, el usuario: «en el modo de
//! persona tengo que dar clic, mantener y arrastrar para mover la camara,
//! pero no tiene que ser asi. Tiene que ser como un juego: el raton es donde
//! estoy mirando, sin clic ni arrastrar»).
//!
//! Capturado, el cursor se esconde y se queda clavado en el centro de la
//! vista (`ClipCursor` a un pixel) y lo movido llega por la entrada cruda
//! (`WM_INPUT`, cuentas del raton sin aceleracion ni bordes de pantalla).
//! Las cuentas (lo movido a grados, Esc y el clic) son de
//! `pindesk_geom::paseo::raton`.
//!
//! **Que nunca quede el cursor atrapado**: se suelta con Esc, al perder el
//! foco o activarse otra ventana (`WM_KILLFOCUS`, `WM_ACTIVATE`,
//! `WM_ACTIVATEAPP`), al abrirse un menu (`WM_ENTERMENULOOP`), al mover o
//! estirar la ventana con el sistema (`WM_ENTERSIZEMOVE`), con
//! `WM_CANCELMODE` (un dialogo modal), al destruirse la ventana, al salir del
//! paseo y, por si algo se escapa, al soltar la [`Guardia`] del bucle de la
//! ventana (tambien si ese hilo entra en panico).

use std::cell::RefCell;

use pindesk_geom::paseo::raton::{Movido, de_absoluto};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, MOUSE_VIRTUAL_DESKTOP, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTDEVICE_FLAGS, RAWINPUTHEADER, RID_INPUT, RIDEV_REMOVE, RIM_TYPEMOUSE,
    RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetClientRect, GetForegroundWindow, GetSystemMetrics, HTCLIENT, IDC_ARROW,
    IsIconic, LoadCursorW, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN,
    SetCursor, SetCursorPos, WA_INACTIVE, WM_ACTIVATE, WM_ACTIVATEAPP, WM_CANCELMODE, WM_DESTROY,
    WM_DPICHANGED, WM_ENTERMENULOOP, WM_ENTERSIZEMOVE, WM_INPUT, WM_KILLFOCUS, WM_SETCURSOR,
    WM_SIZE, WM_WINDOWPOSCHANGED,
};

/// Lo de la captura, de este hilo (el de la ventana del modelo).
struct Captura {
    hwnd: HWND,
    movido: Movido,
    /// Lo ultimo de un raton absoluto (escritorio remoto, tableta).
    absoluto: Option<(i32, i32)>,
}

thread_local! {
    static CAPTURA: RefCell<Option<Captura>> = const { RefCell::new(None) };
}

/// Raton y su pagina de uso HID (Generic Desktop, Mouse).
const PAGINA: u16 = 0x01;
const RATON: u16 = 0x02;

/// **Capturar el raton para mirar** con `hwnd` (la ventana del modelo):
/// solo si esta delante y no minimizada. Devuelve si quedo capturado.
pub(crate) fn capturar(hwnd: HWND) -> bool {
    // SAFETY: solo leen el estado de ventanas.
    if unsafe { GetForegroundWindow() } != hwnd || unsafe { IsIconic(hwnd) }.as_bool() {
        return false;
    }
    if capturado(hwnd) {
        clavar(hwnd);
        return true;
    }
    soltar();
    let d = RAWINPUTDEVICE {
        usUsagePage: PAGINA,
        usUsage: RATON,
        dwFlags: RAWINPUTDEVICE_FLAGS(0),
        hwndTarget: hwnd,
    };
    // SAFETY: estructura local con su tamano; ventana propia.
    if let Err(e) =
        unsafe { RegisterRawInputDevices(&[d], std::mem::size_of::<RAWINPUTDEVICE>() as u32) }
    {
        tracing::warn!(error = %e, "paseo: sin entrada cruda del raton");
        return false;
    }
    let _ = CAPTURA.try_with(|c| {
        *c.borrow_mut() = Some(Captura {
            hwnd,
            movido: Movido::default(),
            absoluto: None,
        })
    });
    clavar(hwnd);
    // SAFETY: esconder el cursor (sin contador: el `WM_SETCURSOR` de la
    // ventana lo sigue escondiendo mientras este capturado).
    unsafe {
        SetCursor(None);
    }
    true
}

/// **Soltar el raton**: el cursor libre y a la vista, y sin entrada cruda.
/// Sin captura, nada.
pub(crate) fn soltar() {
    let habia = CAPTURA.try_with(|c| c.borrow_mut().take()).ok().flatten();
    if habia.is_none() {
        return;
    }
    let d = RAWINPUTDEVICE {
        usUsagePage: PAGINA,
        usUsage: RATON,
        dwFlags: RIDEV_REMOVE,
        hwndTarget: HWND::default(),
    };
    // SAFETY: llamadas sin precondiciones con estructuras locales.
    unsafe {
        let _ = ClipCursor(None);
        let _ = RegisterRawInputDevices(&[d], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        if let Ok(f) = LoadCursorW(None, IDC_ARROW) {
            SetCursor(Some(f));
        }
    }
}

/// Si el raton esta capturado por `hwnd`.
pub(crate) fn capturado(hwnd: HWND) -> bool {
    CAPTURA
        .try_with(|c| c.borrow().as_ref().is_some_and(|c| c.hwnd == hwnd))
        .unwrap_or(false)
}

/// Lo movido desde la ultima vez (cuentas; `dy` positivo, hacia abajo).
pub(crate) fn tomar() -> (i64, i64) {
    CAPTURA
        .try_with(|c| c.borrow_mut().as_mut().map(|c| c.movido.tomar()))
        .ok()
        .flatten()
        .unwrap_or((0, 0))
}

/// El cursor, clavado en el centro de la vista (un pixel).
fn clavar(hwnd: HWND) {
    let mut r = RECT::default();
    // SAFETY: ventana propia; salidas locales.
    unsafe {
        if GetClientRect(hwnd, &mut r).is_err() {
            return;
        }
        let mut c = POINT {
            x: (r.left + r.right) / 2,
            y: (r.top + r.bottom) / 2,
        };
        if !ClientToScreen(hwnd, &mut c).as_bool() {
            return;
        }
        let _ = SetCursorPos(c.x, c.y);
        let _ = ClipCursor(Some(&RECT {
            left: c.x,
            top: c.y,
            right: c.x + 1,
            bottom: c.y + 1,
        }));
    }
}

/// **Los mensajes de la ventana que tocan al raton de juego**, antes de los
/// suyos. `Some`: ya atendido (lo que se devuelve); `None`: sigue como
/// siempre.
///
/// # Safety
/// Desde el procedimiento de `hwnd`, con su mensaje.
pub(crate) unsafe fn mensaje(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !capturado(hwnd) {
        return None;
    }
    match msg {
        // Lo movido; despues, a DefWindowProc (que libera lo suyo).
        WM_INPUT => {
            // SAFETY: es el `WM_INPUT` que se atiende; `lp` es su HRAWINPUT.
            unsafe { leer_entrada(HRAWINPUT(lp.0 as *mut _)) };
            None
        }
        // Escondido mientras este capturado (solo en la vista).
        WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => {
            // SAFETY: sin precondiciones.
            unsafe { SetCursor(None) };
            Some(LRESULT(1))
        }
        WM_ACTIVATE if (wp.0 & 0xffff) as u32 == WA_INACTIVE => {
            soltar();
            None
        }
        WM_ACTIVATEAPP if wp.0 == 0 => {
            soltar();
            None
        }
        WM_KILLFOCUS | WM_ENTERMENULOOP | WM_ENTERSIZEMOVE | WM_CANCELMODE | WM_DESTROY => {
            soltar();
            None
        }
        // La ventana cambio de sitio o de tamano: al centro nuevo.
        WM_SIZE | WM_WINDOWPOSCHANGED | WM_DPICHANGED => {
            clavar(hwnd);
            None
        }
        _ => None,
    }
}

/// # Safety
/// `h` es el de un `WM_INPUT` que se esta atendiendo.
unsafe fn leer_entrada(h: HRAWINPUT) {
    let mut ri = RAWINPUT::default();
    let mut tam = std::mem::size_of::<RAWINPUT>() as u32;
    // SAFETY: `ri` local con su tamano en `tam`.
    let leido = unsafe {
        GetRawInputData(
            h,
            RID_INPUT,
            Some(&mut ri as *mut RAWINPUT as *mut _),
            &mut tam,
            std::mem::size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if leido == u32::MAX || leido == 0 || ri.header.dwType != RIM_TYPEMOUSE.0 {
        return;
    }
    // SAFETY: de tipo raton, la union es `mouse`.
    let m = unsafe { ri.data.mouse };
    let _ = CAPTURA.try_with(|c| {
        let mut c = c.borrow_mut();
        let Some(c) = c.as_mut() else { return };
        if m.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 != 0 {
            let virtual_ = m.usFlags.0 & MOUSE_VIRTUAL_DESKTOP.0 != 0;
            // SAFETY: sin precondiciones.
            let pantalla = unsafe {
                if virtual_ {
                    (
                        GetSystemMetrics(SM_CXVIRTUALSCREEN),
                        GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    )
                } else {
                    (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
                }
            };
            let ahora = (m.lLastX, m.lLastY);
            let (dx, dy) = de_absoluto(c.absoluto, ahora, pantalla);
            c.absoluto = Some(ahora);
            c.movido.sumar(dx, dy);
        } else {
            c.movido.sumar(m.lLastX, m.lLastY);
        }
    });
}

/// **Suelta el raton al acabar** (el bucle de la ventana, o su panico).
pub(crate) struct Guardia;

impl Drop for Guardia {
    fn drop(&mut self) {
        soltar();
    }
}
