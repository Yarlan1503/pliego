# Cambios de Pliego

[← Volver al README](README.md)

## 2.1.3 — Revisión de la copia

- El aviso de guardado incluye las anotaciones, además de los formularios, enlaces y marcadores que conviene revisar en la copia.
- Las herramientas de edición comparten la validación de los bytes del PDF sin cambiar la protección de los originales ni el tratamiento de documentos cifrados o firmados.

## 2.1.2 — Copias de PDF con elementos interactivos

- Los formularios, enlaces, anotaciones y marcadores ya no bloquean Unir, Combinar, Organizar, Dividir, Tamaño de hoja ni Compresión. Al mover o ajustar páginas, revisa estos elementos en la copia: no todos se conservan ni funcionan igual en todos los visores.
- Tamaño de hoja recoloca los rectángulos de enlaces, campos y otras anotaciones junto al contenido. Los originales se mantienen intactos; los PDF cifrados o con firmas digitales no se reescriben.

## 2.1.1 — Controles alineados

- Los selectores y sus etiquetas quedan en la misma línea en Tamaño de hoja, Dividir PDF, Compresión, exportación de imágenes y Reconocer texto. Las filas se mantienen alineadas cuando se envuelven en ventanas estrechas.
- Los encabezados, los campos y los botones ya no se colocan a alturas distintas dentro de una misma fila.

## 2.1.0 — Divide un PDF y combina hojas entre documentos

- **Dividir PDF** conserva la extracción por selección y añade un rango inclusivo y la división cada N páginas en una carpeta nueva.
- **Combinar PDFs** inserta una selección de páginas en el PDF receptor por arrastre. La composición se puede reordenar antes de guardar una copia sin cambiar los originales.
- Se redibujaron los iconos SVG y se renderizan a la escala real de la pantalla para evitar bordes dentados en tamaños pequeños.

## 2.0.1 — Una sola portada, iconos en SVG

- La portada reúne las ocho herramientas en una sola cuadrícula adaptable. Sus tarjetas vuelven a mostrar el nombre y la descripción; el resto de los botones sigue sin texto.
- El logotipo y los iconos tienen fuentes SVG. Las variantes que necesita el sistema se generan a partir de ellas.

## 2.0.0 — Tamaño de hoja y botones con iconos

- **Tamaño de hoja** ajusta todo el PDF a A4, A3, A5, Carta, Legal o a medidas personalizadas, con comparación por hoja y exportación a una copia independiente.
- Los botones propios de Pliego muestran solo iconos. El nombre aparece tras detener el puntero; se mantienen la navegación por teclado y los nombres accesibles.

## 0.1.9 — Ordena archivos y compara la compresión

- En **Unir PDFs** y **Fotos a PDF**, arrastra una entrada dentro de la lista para reordenarla. Los rangos se actualizan y cada foto conserva su propio giro.
- **Comprimir PDF** compara los pesos de tres copias preparadas: **Sin pérdida**, **Equilibrada** y **Máxima**. Los dos últimos niveles pueden reducir el detalle de imágenes compatibles; el peso mostrado se mide antes de guardar.
- Si cambia el PDF de origen y se vuelve a medir, **Comprimir PDF** distingue el nuevo borrador de la última copia guardada.
- **Organizar páginas**, **Extraer páginas** y **PDF a imágenes** conservan el borrador si no se puede abrir el PDF elegido para sustituirlo.
- **Reconocer texto** también rechaza PDF cifrados que se pueden abrir sin introducir contraseña.

## 0.1.8 — Ordena las hojas al arrastrarlas

- En **Organizar páginas**, arrastra una miniatura y suéltala en la posición señalada. Las otras hojas se recorren sin intercambiarse entre sí. Puedes usar **Deshacer** o seguir moviendo con los botones.

## 0.1.7 — Revisa antes de guardar

- **Organizar, Extraer y PDF a imágenes**: hojas grandes con proporciones reales, vista ampliada con anterior/siguiente y salto por número. **Organizar** distingue la posición de salida y permite girar en ambos sentidos; **Extraer** y **PDF a imágenes** permiten revisar solo las marcadas.
- **Unir**: primera hoja y rango de salida por PDF. **Fotos a PDF**: vista de la hoja Carta con la orientación de la cámara y giro por foto. **PDF a imágenes**: perfiles de exportación y dimensiones previstas por hoja.
- **Comprimir**: comprueba el ahorro y, si se indica, si cabe en el límite del trámite antes de elegir dónde guardar. **Reconocer texto**: progreso por página, informe de omisiones y búsqueda en la copia.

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
