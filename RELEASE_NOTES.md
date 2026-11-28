## 📱 yNotes v1.1.2

### 🖼️ Galería
- **Arreglado:** las fotos añadidas desaparecían al volver a abrir la galería. Solo pasaba en el APK instalado (release): el optimizador R8 renombraba los campos de la lista de la galería y no se podía volver a leer.
- La galería ya no abre otra pantalla: la barra se **despliega hacia abajo** dentro de la Zona Segura, con miniaturas pequeñas (fotos y vídeos con su duración).
- Las fotos de la nube (sin tamaño conocido) también se pueden añadir, y si algo falla el aviso dice el motivo.

### 💾 Copias de seguridad
- **Arreglado:** una copia hecha con otra versión podía no restaurarse, porque cada versión guardaba el manifiesto con nombres de campo distintos. Ahora se lee cualquier copia anterior, también las de la app antigua (`y.notes`).
