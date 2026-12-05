# Cambios de Pliego

[← Volver al README](README.md)

## 0.1.6 — Las herramientas, de entrada

- La portada abre directamente en las siete herramientas, sin el recuadro de bienvenida. Las fichas de proporción 3:2 se acomodan al ancho de la ventana.

## 0.1.5 — Mesa de trabajo

- El resumen de la copia se distingue del trabajo que todavía no se ha guardado. El resultado y los errores aparecen junto a la acción de guardar.
- Volver a la portada conserva el trabajo de cada herramienta durante la sesión. El archivo original no cambia y Pliego sigue sin reemplazar copias existentes.
- **Fotos a PDF** muestra miniaturas y el orden de las hojas. **Organizar páginas** distingue la hoja activa de las páginas marcadas para exportar en otras herramientas.
- En ventanas pequeñas, el paisaje ocupa menos altura y la salida queda al alcance durante la revisión de las páginas.

## 0.1.4 — Copias fiables y menos trabajo al guardar

- Si falla una escritura de PDFium, Pliego informa del error y no publica la copia incompleta, incluso si el motor devuelve éxito. El original permanece intacto.
- **Organizar** y **Extraer** importan la selección de una vez, conservando el orden y los giros. **Comprimir** analiza el archivo una sola vez.
- **Fotos a PDF** y la exportación JPG evitan copias innecesarias de píxeles. **Reconocer texto** reutiliza la configuración de Tesseract y no vuelve a abrir el PDF para contar páginas.

## 0.1.3 — Se ve cómo cambia el orden

- **Subir** y **Bajar** animan el intercambio de filas en **Unir PDFs** y **Fotos a PDF**; el archivo movido se resalta y la app indica su nueva posición.
- Las miniaturas se desplazan al reordenar páginas, incluso cuando pasan a otra fila; **Deshacer** anima el intercambio inverso.
- Se retiró el interruptor **Reducir movimiento** de la cabecera.

## 0.1.2 — Una mesa de trabajo más clara

- Las siete herramientas separan el **archivo de origen** de la **copia de salida**.
- El botón **Guardar una copia…** señala explícitamente el resultado; la app rechaza nombres ya existentes, incluidos los que apuntan al original.
- La salida de imágenes va a una carpeta nueva. El nombre sugerido, el formato y el idioma son visibles donde corresponden.

## 0.1.1 — Primera luz

- **Pliegue de luz**, el logo de la hoja y el amanecer, identifica la ventana y el lanzador.
- Cada herramienta tiene su propio icono. La portada anima el sol al abrir; las miniaturas muestran los giros y el guardado confirma la copia sin hacer desaparecer el mensaje.

## 0.1.0 — Las siete herramientas

Primera versión para Fedora x86_64: unir, comprimir, organizar, extraer, convertir fotos a PDF, exportar páginas a imágenes y reconocer texto de escaneos. El procesamiento es local y los resultados se guardan aparte.
