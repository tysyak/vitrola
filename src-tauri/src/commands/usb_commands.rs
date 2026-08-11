use crate::error::AppError;
use crate::usb;

#[tauri::command]
pub fn list_usb_devices() -> Result<Vec<usb::UsbDeviceInfo>, AppError> {
    Ok(usb::list_usb_devices()?)
}

/// Devuelve el texto de la regla udev que haría falta instalar (module 1).
/// No escribe nada en el sistema todavía: ver `usb::udev::install_udev_rule`.
#[tauri::command]
pub fn generate_udev_rule(vendor_id: u16, product_id: u16) -> String {
    usb::udev::generate_udev_rule(vendor_id, product_id)
}
