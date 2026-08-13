-- El tema "Océano" (ver src/app.css) pasa a ser el default de la app.
-- Solo actualiza filas que todavía tienen el valor semillado por la
-- migración 001 ('dark'): si alguien ya elige explícitamente otro tema
-- (incluido 'dark' desde el selector), esa elección no se toca.
UPDATE app_settings SET value = 'ocean' WHERE key = 'theme' AND value = 'dark';
