<p align="center">
  <img src="assets/pliego.svg" width="88" height="88" alt="Pliegue de luz: una hoja plegada con un sol dorado sobre verde cenote">
</p>

<h1 align="center">Pliego</h1>

<p align="center">
  <strong>Ordena, convierte y guarda una copia.</strong><br>
  Una mesa de trabajo para tus PDF, sin sacarlos de tu equipo.
</p>

<p align="center">
  <a href="docs/instalacion.md">Instalación</a> ·
  <a href="docs/uso.md">Guía de uso</a> ·
  <a href="docs/arquitectura.md">Cómo funciona</a> ·
  <a href="CHANGELOG.md">Cambios</a>
</p>

Un comprobante y su anexo tienen que viajar juntos. Un escaneo llegó de cabeza. De un PDF largo solo necesitas dos páginas. En Pliego eliges la tarea, preparas la salida y guardas una copia. **No necesitas una cuenta, no se suben documentos y el original queda intacto.**

## Nueve herramientas, una forma de trabajar

| Necesitas… | Pliego hace… |
| :--- | :--- |
| **Unir PDFs** | Junta los archivos en el orden de la lista. Arrástralos o usa los botones y revisa el rango de salida de cada uno. |
| **Combinar PDFs** | Arrastra varias páginas de un PDF a otro, colócalas en el punto de inserción y reordena la copia. |
| **Comprimir PDF** | Compara cuánto pesa cada copia antes de guardar: Sin pérdida, Equilibrada y Máxima. Los dos últimos niveles pueden reducir el detalle de las imágenes. |
| **Organizar páginas** | Arrastra, gira o quita hojas en una vista de miniaturas. Puedes deshacer cambios antes de guardar. |
| **Dividir PDF** | Guarda las páginas marcadas, extrae un rango o crea un PDF por cada N páginas. |
| **Tamaño de hoja** | Cambia las dimensiones físicas de todo el PDF a A4, A3, A5, Carta, Legal o a tus propias medidas. Revisa el ajuste sin recortar antes de guardar. |
| **Fotos a PDF** | Ordena las fotos arrastrándolas, gíralas por separado y coloca una por hoja Carta, sin recortarla. |
| **PDF a imágenes** | Exporta las páginas elegidas como JPG o PNG en una carpeta nueva. |
| **Reconocer texto** | Añade a un escaneo una capa de texto que puedes buscar y copiar, en español, inglés o ambos. |

La portada reúne las herramientas en una cuadrícula adaptable, con icono, nombre y descripción en cada tarjeta. Los demás botones muestran solo iconos: deja el puntero quieto sobre uno para ver qué hace. Prueba [combinar páginas entre dos PDF](docs/uso.md#combinar-páginas-entre-dos-pdf) o [dividir un PDF](docs/uso.md#dividir-un-pdf).

## Descargar Pliego

La guía de uso describe el código de Pliego 2. Las siguientes son las descargas publicadas de Pliego 0.1.9 y no incluyen estos cambios.

- **Windows de 64 bits:** [descarga el `.exe` de Pliego 0.1.9](https://github.com/Yarlan1503/pliego/releases/download/v0.1.9/Pliego-0.1.9-Windows-x64.exe) y ábrelo con doble clic. No necesitas instalar nada.
- **Fedora 45, x86_64:** [descarga y extrae el paquete de Pliego 0.1.9](https://github.com/Yarlan1503/pliego/releases/download/v0.1.9/Pliego-0.1.9-Fedora-x86_64.tar.gz). Abre **Pliego** sin separar `runtime/` del ejecutable.

Las sumas de verificación están en [la publicación de Pliego 0.1.9](https://github.com/Yarlan1503/pliego/releases/tag/v0.1.9). Para compilar en Fedora, usa Rust estable, Git y las utilidades de [la guía de instalación](docs/instalacion.md):

```bash
git clone https://github.com/Yarlan1503/pliego.git
cd pliego
bash scripts/prepare-fedora-runtime.sh
bash scripts/package-fedora.sh
```

El paquete y su suma SHA-256 quedan en `dist/`. Tras extraerlo, abre **Pliego** y conserva `runtime/` a su lado. Ahí van PDFium y Tesseract: se preparan al construir el paquete, no cada vez que lo usas.

## Antes de guardar

- **La copia no reemplaza nada.** Si el nombre elegido ya existe —incluido el del original—, elige otro. Al exportar imágenes, Pliego crea una carpeta nueva.
- **Si mover páginas puede romper el documento, Pliego se detiene.** Algunas operaciones no aceptan PDF con firmas, formularios, marcadores, enlaces u otras estructuras que no puedan conservarse con garantías.
- **El OCR no sustituye una revisión.** Omite las páginas que ya contienen texto, aunque también tengan una imagen escaneada. Comprueba los nombres, fechas y números que importen.

Si quieres entender cómo se protege el original, [el recorrido del guardado](docs/arquitectura.md#cómo-se-guarda-una-copia) lo muestra paso a paso.

## Primera luz

La identidad de Pliego se inspira en el equinoccio de primavera en la Riviera Maya. El sol y el verde cenote se conservan en el logotipo; la portada abre directamente en las herramientas. De [Tajo](https://github.com/Yarlan1503/tajo) toma esa idea: una herramienta pequeña puede tener carácter sin estorbar.

El repositorio es público; el código de Pliego todavía no tiene una licencia de reutilización declarada.
