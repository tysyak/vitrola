//! Integración de Sistema / System & USB Automator (module 1).
//!
//! `detect` es real (enumeración libusb, no requiere un dispositivo
//! Android conectado). La generación de reglas udev + `pkexec` vive en
//! `udev` y todavía es un stub (module 1's parte privilegiada).

pub mod detect;
pub mod udev;

pub use detect::{list_usb_devices, UsbDeviceInfo};
