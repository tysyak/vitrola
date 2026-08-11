use crate::error::UsbError;

/// Genera el contenido de la regla udev para un idVendor/idProduct dado
/// (formato hexadecimal de 4 dígitos, como espera udev). Es una función
/// pura — no toca el sistema de archivos — por eso es real y testeable ya
/// en esta pasada, a diferencia de la escritura privilegiada de abajo.
pub fn generate_udev_rule(vendor_id: u16, product_id: u16) -> String {
    format!(
        "SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vendor_id:04x}\", ATTR{{idProduct}}==\"{product_id:04x}\", MODE=\"0666\", GROUP=\"plugdev\"\n"
    )
}

/// Escribiría la regla generada en `/etc/udev/rules.d/51-android.rules`
/// vía `pkexec` y recargaría con `udevadm trigger`. Todavía no
/// implementado: la escritura privilegiada de archivos de sistema queda
/// fuera de esta primera pasada del scaffold (no requiere un dispositivo
/// Android conectado, pero sí acceso root real, que no se automatiza aquí).
pub fn install_udev_rule(_vendor_id: u16, _product_id: u16) -> Result<(), UsbError> {
    Err(UsbError::NotImplemented("usb::udev::install_udev_rule"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn generates_a_rule_with_zero_padded_lowercase_hex_ids() {
        let rule = generate_udev_rule(0x18d1, 0x4ee7);
        assert!(rule.contains("idVendor}==\"18d1\""));
        assert!(rule.contains("idProduct}==\"4ee7\""));
    }

    #[test]
    fn pads_short_ids_to_four_hex_digits() {
        let rule = generate_udev_rule(0x1, 0xab);
        assert!(rule.contains("idVendor}==\"0001\""));
        assert!(rule.contains("idProduct}==\"00ab\""));
    }

    #[test]
    fn install_udev_rule_is_not_implemented() {
        let err = install_udev_rule(0x18d1, 0x4ee7).unwrap_err();
        assert_eq!(err.code(), "ERR_USB_NOT_IMPLEMENTED");
    }
}
