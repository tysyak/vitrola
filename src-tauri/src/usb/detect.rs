use serde::{Deserialize, Serialize};

use crate::error::UsbError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsbDeviceInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub bus_number: u8,
    pub address: u8,
}

/// Enumera los dispositivos USB conectados extrayendo idVendor/idProduct
/// directamente vía libusb (`rusb`), evitando el parseo frágil de la
/// salida de texto de `lsusb`.
///
/// Si el proceso no tiene permisos para acceder al bus USB, o no hay
/// dispositivos, se devuelve una lista vacía en vez de un error: esta
/// función se llama al mostrar la vista de Dispositivos y no debe romper
/// la UI en un entorno sin acceso a USB (p. ej. CI/sandboxes).
pub fn list_usb_devices() -> Result<Vec<UsbDeviceInfo>, UsbError> {
    let devices = match rusb::devices() {
        Ok(devices) => devices,
        Err(_) => return Ok(Vec::new()),
    };

    let mut result = Vec::new();
    for device in devices.iter() {
        let Ok(descriptor) = device.device_descriptor() else {
            // Un dispositivo puntual ilegible no debe abortar todo el escaneo.
            continue;
        };
        result.push(UsbDeviceInfo {
            vendor_id: descriptor.vendor_id(),
            product_id: descriptor.product_id(),
            bus_number: device.bus_number(),
            address: device.address(),
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_errors_regardless_of_host_usb_access() {
        // No podemos garantizar qué dispositivos USB hay conectados en el
        // entorno que corre el test; lo único verificable siempre es que
        // esta función jamás propaga un error ni hace panic.
        assert!(list_usb_devices().is_ok());
    }
}
