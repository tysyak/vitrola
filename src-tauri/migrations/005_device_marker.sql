-- Marcador de identidad de dispositivo, independiente del transporte
-- (MTP/ADB): permite reconocer que dos conexiones distintas apuntan al
-- mismo teléfono comparando un archivo oculto en la raíz de `target_dir`,
-- en vez de comparar seriales que no tienen por qué coincidir entre
-- transportes.
ALTER TABLE devices ADD COLUMN marker_id TEXT;
