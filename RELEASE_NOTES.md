## 📱 yNotes v1.1.4: menos de 20 MB

Memoria activa de la app (Java + nativa) medida con el APK de release y **200 notas**, en cada pantalla:

| Pantalla | Normal | Ultra RAM |
|---|---|---|
| Inicio | 14,8 MB | 13,6 MB |
| Inicio tras hacer scroll | 15,9 MB | 14,5 MB |
| Editor | 14,2 MB | 13,2 MB |
| Ajustes | 16,1 MB | 15,2 MB |
| Papelera | 12,8 MB | 12,1 MB |

### ⚡ Rendimiento
- Lista de notas más ligera: las tarjetas ya no recortan su contenido a la forma redondeada (lo más costoso de dibujar) y se reutilizan al hacer scroll.
- Ultra RAM: SQLite con una sola conexión y cachés de vista previa más pequeñas.

### 🔬 Medición
- Nueva sonda de memoria por pantalla (como la de OpenManager) sobre el APK de release, con Ultra RAM encendido y apagado y el límite de 20 MB.
