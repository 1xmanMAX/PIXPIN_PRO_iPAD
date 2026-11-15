//! Lectura de enteros little-endian sin salirse nunca del bloque: fuera de rango = `None`.

pub fn u8_en(b: &[u8], o: usize) -> Option<u8> {
    b.get(o).copied()
}

pub fn u16_en(b: &[u8], o: usize) -> Option<u16> {
    let t = b.get(o..o.checked_add(2)?)?;
    Some(u16::from_le_bytes([t[0], t[1]]))
}

pub fn u32_en(b: &[u8], o: usize) -> Option<u32> {
    let t = b.get(o..o.checked_add(4)?)?;
    Some(u32::from_le_bytes([t[0], t[1], t[2], t[3]]))
}

pub fn i32_en(b: &[u8], o: usize) -> Option<i32> {
    u32_en(b, o).map(|v| v as i32)
}

pub fn u64_en(b: &[u8], o: usize) -> Option<u64> {
    let t = b.get(o..o.checked_add(8)?)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(t);
    Some(u64::from_le_bytes(a))
}

/// Un real; NaN e infinitos se toman como 0.
pub fn f64_en(b: &[u8], o: usize) -> Option<f64> {
    let v = f64::from_bits(u64_en(b, o)?);
    Some(if v.is_finite() { v } else { 0.0 })
}

/// El trozo `[o, o+n)`, o lo que haya hasta el final (vacio si `o` cae fuera).
pub fn trozo(b: &[u8], o: usize, n: usize) -> &[u8] {
    let ini = o.min(b.len());
    let fin = o.saturating_add(n).min(b.len());
    &b[ini..fin]
}
