# Instalar o compilar Pliego

[← Volver al README](../README.md) · [Guía de uso](uso.md) · [Cómo funciona](arquitectura.md)

La guía de esta rama corresponde a **Pliego 2.1.3**. Las descargas oficiales de Windows y Fedora siguen siendo **0.1.9**. Las compilaciones de prueba de la rama se distribuyen aparte.

## Windows de 64 bits

Descarga [Pliego-0.1.9-Windows-x64.exe](https://github.com/Yarlan1503/pliego/releases/download/v0.1.9/Pliego-0.1.9-Windows-x64.exe) y ábrelo con doble clic. El archivo incluye los motores PDF y OCR y los idiomas español e inglés. No se instala, no necesita permisos de administrador y no requiere instalar el redistribuible de Visual C++ ni colocar DLL a su lado.

El ejecutable no tiene firma digital, por lo que Windows puede mostrar un aviso de SmartScreen. Obtén la versión oficial desde GitHub Releases. Ahí también está el `.sha256`; para comprobarlo en PowerShell, ejecuta `Get-FileHash -Algorithm SHA256 .\Pliego-0.1.9-Windows-x64.exe` y compara el valor con la suma publicada.

### Compilación de prueba para Windows

1. Inicia sesión en GitHub y abre [las ejecuciones de Windows de esta rama](https://github.com/Yarlan1503/pliego/actions/workflows/windows.yml?query=branch%3Afeat%2Fpliego-dividir-combinar). Elige una ejecución exitosa para la revisión que quieres probar. En **Artifacts**, descarga `pliego-windows-x64` mientras esté disponible. Los artefactos de Actions caducan y no son releases oficiales.
2. Extrae el ZIP. Para Pliego 2.1.3, en PowerShell y desde la carpeta extraída, ejecuta `Get-FileHash -Algorithm SHA256 .\Pliego-2.1.3-Windows-x64.exe` y compara el valor con el del archivo `.sha256` incluido.
3. Abre el `.exe`. Es un portátil de un solo archivo e incluye los motores PDF y OCR. El flujo de Windows ejecuta las pruebas y comprueba que el portátil abre, cierra y limpia su carpeta temporal.

Si el artefacto caduca, alguien con permisos de escritura en el repositorio puede lanzar de nuevo el [flujo de Windows](../.github/workflows/windows.yml) desde **Actions → Pliego portable para Windows → Run workflow**. Selecciona la rama que contiene la revisión que quieres compilar y comprueba el commit de la nueva ejecución.

## Fedora 45 en x86_64

Hace falta un escritorio con OpenGL y un selector de archivos disponible. El paquete es portátil dentro de ese entorno: no es un RPM, no instala servicios y no es un binario universal de Linux.

Descarga el paquete y su suma SHA-256 en [la publicación de Pliego 0.1.9](https://github.com/Yarlan1503/pliego/releases/tag/v0.1.9).

En la carpeta con `Pliego-0.1.9-Fedora-x86_64.tar.gz` y su archivo `.sha256`:

```bash
sha256sum -c Pliego-0.1.9-Fedora-x86_64.tar.gz.sha256
tar -xzf Pliego-0.1.9-Fedora-x86_64.tar.gz
cd Pliego-0.1.9-Fedora-x86_64
./Pliego
```

No separes `runtime/` del ejecutable. Incluye PDFium, el ejecutable de Tesseract, sus bibliotecas y datos para español e inglés. La aplicación usa las bibliotecas gráficas y del sistema de Fedora; no necesita que instales PDFium o Tesseract por fuera del paquete. Puedes dejar esta carpeta en tu directorio personal y ejecutar Pliego sin `sudo`.

## Compilar en Fedora

Necesitas **Rust estable y Cargo**, Git, un enlazador de C y las utilidades `curl`, `sha256sum`, `tar`, `dnf` (con el subcomando `download`), `rpmkeys`, `rpm2cpio`, `cpio` y `python3`. La preparación necesita conexión para descargar las dependencias; **usar Pliego después no requiere subir archivos ni conectarse a un servidor**.

```bash
git clone --branch feat/pliego-dividir-combinar https://github.com/Yarlan1503/pliego.git
cd pliego
bash scripts/prepare-fedora-runtime.sh
bash scripts/package-fedora.sh
```

El primer script comprueba el SHA-256 de PDFium, verifica la firma de los RPM que descarga y extrae los motores a `runtime/`. No instala esos RPM en el sistema. El segundo compila Pliego en modo *release*, ejecuta las pruebas junto a los motores y deja el `.tar.gz` y su `.sha256` en `dist/`. Aplica entonces los pasos de arriba para verificar y abrir el paquete, usando el nombre de la versión que acabas de compilar. Ambos scripts están pensados para Fedora x86_64; no los trates como un instalador para cualquier distribución.

## Ejecutar durante el desarrollo en Fedora

```bash
PLIEGO_PDFIUM="$PWD/runtime/libpdfium.so" \
PLIEGO_TESSERACT="$PWD/runtime/tesseract" \
PLIEGO_TESSDATA="$PWD/runtime/tessdata" \
  cargo run --locked
```

Las variables son solo para desarrollo. El ejecutable empaquetado encuentra los motores por su ubicación junto a `runtime/`. Para pruebas sin esos motores, usa `cargo test --locked`: las pruebas que los necesitan están marcadas como ignoradas por defecto. `bash scripts/package-fedora.sh` también ejecuta ese conjunto.

## Diagnóstico en Fedora

Dentro de la carpeta extraída:

```bash
./Pliego --version
./Pliego --verificar-motores
```

- **No se encuentra PDFium:** verifica que `runtime/libpdfium.so` esté junto al programa, en la estructura del paquete.
- **No se detecta `eng` o `spa`:** ejecuta el diagnóstico y conserva `runtime/tessdata/` con el resto del paquete. Un PDF sin texto seleccionable no es un error de instalación: puede ser un escaneo.
- **La ventana no abre o no hay selector:** ejecuta `./Pliego` desde una sesión gráfica para ver el error en la terminal. Una prueba de arranque en X11 no demuestra que un portal de archivos concreto funcione en otro escritorio.

No hace falta adjuntar un documento privado para reportar un problema. Indica la versión de Pliego, tu sistema, la herramienta que usaste y el mensaje de error; si hace falta un archivo, fabrica un ejemplo mínimo sin datos reales.
