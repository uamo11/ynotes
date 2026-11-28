## 📱 yNotes v1.1.0

> ⚠️ **Nueva app: `uamo11.ynotes`.** Se instala al lado de la anterior (`y.notes`) y se firma con una clave nueva y privada. Para pasar tus notas: en la app vieja, **Ajustes → Exportar copia cifrada**; en la nueva, **Importar**.

### 🖼️ Galería en la Zona Segura
- Carpeta **Galería** con tus fotos y vídeos cifrados, en cuadrícula y con miniaturas de vídeo y su duración.
- Vídeos con Media3 y el decodificador por hardware del móvil: 4K fluido y adelantar al instante.
- Cifrado en Rust por bloques de 256 KiB; cada archivo con su propia clave, protegida por el Android Keystore. Nunca se escribe nada sin cifrar.

### 🔎 Búsqueda inteligente (núcleo en Rust)
- Ignora tildes y mayúsculas, tolera errores de escritura y ordena por relevancia (primero el título).

### 🎨 Temas y Ultra RAM
- Tres temas: **Blanco**, **Gris** y **AMOLED**.
- **Modo Ultra RAM**: sin efectos de Material 3 (ondas, degradados, cristal, animaciones), sin sonidos y con cachés mínimas.
- Botón de nueva nota a elegir: «＋» o «＋ Agregar nota».

### 🔐 Seguridad
- Una nota secreta ya nunca se guarda sin cifrar si el cifrado falla.
- Copias de seguridad **V2**: Argon2id y cifrado por bloques, con memoria constante y detección de archivos cortados o manipulados. Las copias antiguas se siguen restaurando.
- Vista previa de Markdown en Rust, idéntica a la anterior y más rápida.

Verificado en emulador Android con 12 pruebas automáticas en el dispositivo.
