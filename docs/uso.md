# Usar Pliego

[← Volver al README](../README.md) · [Instalación](instalacion.md) · [Cómo funciona](arquitectura.md)

No hace falta aprender una interfaz distinta para cada tarea. El **archivo de origen** es lo que estás preparando. La **copia de salida** te dice qué vas a guardar y muestra el resultado junto al botón. En una ventana ancha aparece a la derecha; en una estrecha, debajo del material de trabajo. Nada se aplica al original.

Si vuelves a **Todas las herramientas**, puedes retomar el trabajo mientras Pliego siga abierto. Cerrar la aplicación no conserva los borradores; una copia que ya guardaste sí queda en el disco.

Esta guía describe **Pliego 2.1.3**. En la portada, las tarjetas de herramientas muestran su nombre y una descripción. Los demás botones muestran solo iconos: detén el puntero unos 500 ms para ver la acción. Con el teclado, usa `Tab` para avanzar, `F1` para ver la ayuda del botón enfocado y `Enter` o `Espacio` para activarlo. Los nombres en negrita de esta guía corresponden a la ayuda de los botones o a etiquetas visibles.

## Juntar dos PDF

1. En la portada, elige **Unir PDFs** y pulsa **Añadir PDFs**. Para probar, elige dos PDF sencillos sin datos privados: un comprobante de muestra y un anexo, por ejemplo.
2. Identifica cada archivo por la miniatura de su primera hoja; usa **Ampliar** si necesitas ver más páginas. Arrastra una miniatura a la posición marcada por la línea, o usa **Subir** y **Bajar**. Los rangos indican dónde quedará cada PDF en la copia. **Deshacer movimiento** revierte el último cambio de orden. **Quitar** solo retira un archivo de la lista; no lo borra del disco.
3. Pulsa **Guardar una copia…**. El nombre sugerido termina en `-unido.pdf`; puedes cambiarlo. Si ya existe un archivo con ese nombre, elige otro.
4. Cuando aparezca la confirmación, abre la copia desde el mismo panel para comprobar que todo quedó en su sitio.

## Preparar páginas

- **Organizar páginas** sirve cuando quieres conservar el documento, pero cambiar su orden u orientación. Arrastra una miniatura y suéltala donde aparezca la línea de inserción. Si la hoja de destino está fuera de pantalla, acerca el puntero al borde superior o inferior de la lista para desplazarla. Con `Esc` puedes cancelar el arrastre. También puedes usar **Mover antes**, **Mover después** o girar a izquierda o derecha. Al moverla, la tarjeta distingue dónde quedará en la copia del número que tenía en el original. **Deshacer** recupera el estado anterior.
- **Dividir PDF** agrupa la extracción y la división en una sola herramienta. Pliego no modifica lo que haya dentro de cada hoja: extraer páginas no equivale a tachar información.

En **Organizar páginas**, **Dividir PDF** (modo **Páginas marcadas**) y **PDF a imágenes**, pulsa **Ampliar** y usa **Anterior / Siguiente** para recorrer hojas sin cambiar lo que está seleccionado. Puedes verla completa o usar **Ampliar al doble**. **Cerrar** o `Esc` te devuelven a la hoja revisada. También puedes saltar por número desde la cuadrícula; en **Organizar** puedes hacerlo sin cerrar el visor con **Ir a posición**.

Si guardas las páginas 2 y 4 y después marcas también la 3, la última copia sigue teniendo solo las páginas 2 y 4. El panel distingue esa copia de la selección que tienes ahora. Guarda una copia nueva con otro nombre para incluir la 3.

## Dividir un PDF

Abre **Dividir PDF**, pulsa **Elegir PDF** y selecciona un modo en **Cómo dividir el PDF**:

- **Páginas marcadas:** selecciona hojas y usa **Solo marcadas** para revisarlas. **Guardar una copia…** crea un PDF con las páginas elegidas en el orden original.
- **Un rango:** escribe la primera página en **Desde** y la última en **Hasta**. Ambas se incluyen. Por ejemplo, de 3 a 5 genera un PDF de tres páginas.
- **Cada N páginas:** completa **Páginas por archivo** y **Carpeta nueva**. Al guardar, elige dónde crear esa carpeta. Un PDF de cinco páginas dividido cada dos produce tres archivos numerados con 2, 2 y 1 página. Pliego no utiliza una carpeta ya existente.

## Combinar páginas entre dos PDF

**Unir PDFs** junta documentos enteros. **Combinar PDFs** copia hojas de un documento a otro:

1. Abre el **Receptor** a la izquierda y el **Donante** a la derecha. Marca las páginas que quieras copiar del donante.
2. Arrastra una de las páginas marcadas hasta la línea de inserción del receptor: Pliego copiará todas las marcadas a ese punto. También puedes activar una página receptora y usar **Copiar antes de la página activa** o **Copiar después de la página activa**. Sin página activa, los botones copian al principio o al final.
3. Reordena las páginas en el receptor. Puedes quitar una hoja copiada del donante o deshacer el último cambio. **Guardar una copia…** crea un único PDF nuevo sin modificar ninguno de los dos originales.

## Cambiar el tamaño de hoja

1. Abre **Tamaño de hoja** (una hoja con cotas) y usa **Elegir PDF**.
2. Elige **A4**, **A3**, **A5**, **Carta** o **Legal**. Por defecto se conserva la orientación de cada hoja. Puedes forzar **Vertical** u **Horizontal** para toda la copia. En **Personalizado**, introduce el ancho y el alto exactos, de 10 a 2000 mm por lado, con coma o punto decimal.
3. Compara **Antes** y **Después**; en una ventana pequeña puedes desplazarte en el panel de origen. Las flechas recorren las hojas sin cambiar el ajuste. Pliego centra y escala proporcionalmente el contenido visible: si la proporción cambia, quedan márgenes. No modifica el zoom ni redistribuye el texto. El texto seleccionable sigue siendo texto.
4. Usa **Guardar una copia…**. Se ajustan todas las hojas y no se cambia su orden. El PDF de origen no se toca. Pliego se detiene si encuentra firmas, cifrado o elementos cuya fidelidad no pueda garantizar, como patrones de relleno, cajas de imprenta o escalas de página especiales.

## Fotos e imágenes

**Fotos a PDF** coloca una foto por hoja Carta, ajustada sin recortar. Arrastra las miniaturas para cambiar el orden. Si una foto está de lado, ábrela con **Ampliar** y gírala: ese giro acompaña a la foto cuando la mueves, sin tocar el JPG o PNG de origen. En sentido contrario, **PDF a imágenes** exporta la página completa —texto, dibujo y fotos—, no solo las imágenes incrustadas. **Para compartir** usa JPG a 150 ppp y **Más detalle**, PNG a 300 ppp. Puedes cambiar ambos en **Personalizado**. Al ampliar una hoja, Pliego indica sus dimensiones de salida para la resolución elegida. Un ajuste más alto no recupera el detalle que ya se perdió al escanear.

Al exportar imágenes, pon nombre a **una carpeta nueva** y elige dónde crearla. Pliego no añade imágenes a una carpeta de salida que ya exista.

## Comprimir y reconocer texto

En **Comprimir PDF**, pulsa **Comprobar cuánto se reduce** para ver el peso de cada nivel antes de guardar. **Sin pérdida** conserva la calidad de las imágenes. **Equilibrada** y **Máxima** pueden reducir la resolución y el detalle de imágenes compatibles, sin volver imagen el texto ni los dibujos vectoriales. Si el trámite exige un máximo en MB, introdúcelo: cada opción indica si cabe. El peso se mide en la misma copia temporal que se guardará; el original no cambia. Algunos documentos no se reducen más con los niveles altos. Antes de enviar un escaneo comprimido, abre la copia y confirma que los datos pequeños sigan legibles.

**Reconocer texto** añade una capa buscable a páginas escaneadas. Elige **Español**, **Inglés** o ambos y revisa el progreso por página. Una vez guardada, usa **Probar búsqueda** con un folio o apellido visible. Pliego señala las hojas omitidas porque detectó texto; un pie de página digital basta para que también se omita el cuerpo escaneado de esa hoja. Algunos PDF cifrados, firmados, recortados o girados pueden no admitirse para OCR. Verifica los datos que importen: el reconocimiento puede equivocar una letra, un nombre o una cifra.

## Si Pliego no acepta un archivo

- **El nombre de destino ya existe:** prueba con otro nombre. El original y los otros archivos existentes quedan intactos.
- **El PDF contiene formularios, enlaces, anotaciones o marcadores:** puedes crear una copia. Antes de usarla, comprueba en tu visor los campos rellenados, la posición de las anotaciones y los destinos de enlaces y marcadores. Al dividir o combinar, la página de destino puede quedar fuera de la copia.
- **El PDF está cifrado o tiene firmas digitales:** las herramientas de edición no lo reescriben. Comprimir permite guardar una copia idéntica, sin reducirla.
- **El resultado no se abre:** búscalo en la ubicación que se indica al guardar y comprueba que tu escritorio tiene asociada una aplicación para su formato. Si el error es de motores en Fedora, consulta [el diagnóstico de instalación](instalacion.md#diagnóstico-en-fedora).
