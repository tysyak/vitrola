-- ADB no expone un serial estable al enumerar (a diferencia de MTP, que sí
-- lo lee barato con `list_devices`) — hace falta una conexión completa y
-- autorizada para leerlo (`getprop ro.serialno`). Guardar vendor_id/product_id
-- del momento del registro permite descartar de la lista de "detectados sin
-- registrar" un dispositivo ADB que ya está registrado, sin reconectar.
ALTER TABLE devices ADD COLUMN adb_vendor_id INTEGER;
ALTER TABLE devices ADD COLUMN adb_product_id INTEGER;
