# Cómo funciona Pliego

[← Volver al README](../README.md) · [Guía de uso](uso.md) · [Instalación](instalacion.md)

Pliego es una aplicación de escritorio en Rust, con una interfaz `egui/eframe`. No hay servidor, base de datos ni cola remota. La app mantiene en memoria las listas de archivos, la selección y el orden de páginas; solo escribe un resultado cuando alguien elige guardarlo.

```mermaid
flowchart LR
    User["Acción en la interfaz"] --> Plan["Archivos, páginas y orden"]
    Plan --> Worker["Trabajo en segundo plano"]
    Worker --> Engine["PDFium · lopdf · Tesseract"]
    Engine --> Stage["Archivo o carpeta temporal"]
    Stage --> Publish["Publicar sin reemplazar"]
    Publish --> Done["Confirmación y acceso a la copia"]
```

## Cómo se guarda una copia

Hay dos rutas: un PDF nuevo o una carpeta nueva de imágenes o partes de PDF. En ninguna de ellas se entrega un original al motor como destino de escritura.

1. **Plan.** La interfaz toma el orden y las páginas de su estado actual. Cuando cambias una posición, el modelo se actualiza una vez; la animación dibuja el trayecto hasta ese orden. No calcula un orden distinto para la exportación.
2. **Temporal.** Para un PDF, `save::pdf_copy` dirige el motor a un temporal en el directorio de destino. Para exportar imágenes o dividir cada N páginas, `save::folder` reúne las salidas en un directorio temporal.
3. **Comprobación.** Pliego registra los errores de escritura del motor PDFium, aunque el motor devuelva éxito. La ruta PDF verifica además que la copia no esté vacía y que contenga una cabecera PDF. Es un filtro básico, no una validación completa de fidelidad. Las pruebas vuelven a leer las salidas para comprobar páginas, orientación y texto.
4. **Publicación.** El archivo se publica con una operación que no sustituye un nombre existente, aun si otro proceso lo crea mientras Pliego trabaja. En salidas múltiples, `save::folder` reserva un nombre de carpeta nuevo y publica cada archivo sin reemplazar. Si falla durante la publicación, intenta retirar los archivos que llegó a crear e informa el error.
5. **Resultado.** La confirmación describe el plan que realmente se guardó, no el que esté visible después de una edición. Los borradores y la referencia a la última copia se mantienen en la memoria de la aplicación durante la sesión; no se crea un archivo de borrador en el disco.

```mermaid
sequenceDiagram
    actor P as Persona
    participant U as Interfaz
    participant S as Guardado
    participant E as Motor
    P->>U: Elige Guardar una copia
    U->>S: Plan y nombre de salida
    S->>E: Procesar hacia el temporal
    E-->>S: PDF nuevo
    S->>S: Comprobar y publicar sin reemplazar
    S-->>U: Resultado o error
    U-->>P: Confirmar la copia si se publicó
```

## Mapa del código

| Archivo | Dónde empezar a leer |
| :--- | :--- |
| [`src/main.rs`](../src/main.rs) | Punto de entrada; inicia la ventana o comprueba la versión y los motores. |
| [`src/ui.rs`](../src/ui.rs) y [`src/workbench.rs`](../src/workbench.rs) | Portada, estado de los documentos, selección y diálogo de guardado. Una sola tarea PDF se ejecuta a la vez desde la interfaz. |
| [`assets/`](../assets) y [`src/art.rs`](../src/art.rs) | Marca e iconos SVG, botones con nombres accesibles y ayuda, y alineación de controles. Pliego rasteriza cada icono al tamaño físico que muestra y reutiliza la textura; Windows deriva el `.ico` del mismo logotipo. |
| [`src/edition.rs`](../src/edition.rs) | Describe la edición preparada para guardar. El resultado conserva ese plan aunque después cambie la selección del borrador. |
| [`src/split_ui.rs`](../src/split_ui.rs), [`src/combine_ui.rs`](../src/combine_ui.rs) y [`src/page_transfer.rs`](../src/page_transfer.rs) | División y composición mediante planes de páginas. El motor importa páginas sin rasterizar; la salida se escribe en temporales antes de publicarse. |
| [`src/motion.rs`](../src/motion.rs) | Animaciones de entrada, guardado y desplazamiento entre posiciones. |
| [`src/engine.rs`](../src/engine.rs) | Abre y renderiza PDF con PDFium; copia, reordena y gira páginas sin volverlas imágenes. Las fotos se componen mediante `image` y PDFium. Usa `lopdf` para inspección estructural. |
| [`src/resize.rs`](../src/resize.rs) y [`src/resize_ui.rs`](../src/resize_ui.rs) | Calculan el tamaño físico y el ajuste visible con una misma geometría para la vista previa y la copia. `lopdf` escribe la transformación y las cajas sin rasterizar el PDF. |
| [`src/compression.rs`](../src/compression.rs) | Prepara y mide candidatos sin tocar el original. Los niveles con pérdida solo recomprimen imágenes compatibles; la publicación reutiliza los bytes medidos. |
| [`src/ocr.rs`](../src/ocr.rs) | Renderiza páginas sin texto para Tesseract y reintegra la capa invisible. Conserva la página original como contenido visual de la copia. |
| [`src/save.rs`](../src/save.rs) | Separa temporales y rutas públicas; protege contra sobrescritura. |
| [`src/tests.rs`](../src/tests.rs) | Pruebas de las operaciones con motores reales, conservación de originales y comparación de la capa OCR con la página visible. |

## Qué se protege, y qué no se promete

Copiar páginas no implica reconstruir todo el catálogo de un PDF. La presencia de formularios, enlaces, anotaciones o marcadores no impide procesar el documento, pero la importación de páginas puede perder funciones que dependen del catálogo o de páginas que no se copiaron. Tamaño de hoja conserva el catálogo y aplica la misma transformación del contenido a coordenadas como los rectángulos de enlaces y campos; no garantiza la fidelidad de todas las apariencias, acciones o destinos. No se rasterizan páginas para ocultar estas diferencias. El cifrado y las firmas digitales se tratan por separado: una edición no puede conservar la validez de una firma sobre los bytes originales.

La compresión solo publica el PDF optimizado si pesa menos; si no, copia los bytes de la entrada. El OCR necesita distinguir una página que es imagen de una que ya tiene texto; por ahora omite esta última por completo. La exportación **PDF a imágenes** es, en cambio, la operación que sí rasteriza la página a propósito.

## Cómo comprobar un cambio

```bash
cargo fmt --check
cargo clippy --release --locked --all-targets --no-deps -- -D warnings
cargo test --locked
```

En Fedora x86_64, prepara los motores y ejecuta [`scripts/package-fedora.sh`](../scripts/package-fedora.sh), tal como explica [la guía de instalación](instalacion.md). Así se prueban PDFium y Tesseract en la disposición de archivos del paquete. En Windows, el [flujo de Actions](../.github/workflows/windows.yml) compila, ejecuta las pruebas con los motores y comprueba la apertura, el cierre y la limpieza del portátil.

Para revisar cambios de interfaz, comprueba los selectores de **Tamaño de hoja** en una ventana amplia y a 560 × 480: cada fila debe mantener alineados los iconos y sus etiquetas. En **Dividir PDF**, usa un documento con hojas identificables, guarda las páginas 2 y 4 y luego marca también la 3: la copia anterior no debe cambiar. Repite con el destino ocupado y comprueba que no se sobrescriba.
