# Usar Pliego

[← Volver al README](../README.md) · [Instalación](instalacion.md) · [Cómo funciona](arquitectura.md)

No hace falta aprender una interfaz distinta para cada tarea. El **archivo de origen** es lo que estás preparando. La **copia de salida** te dice qué vas a guardar y muestra el resultado junto al botón. En una ventana ancha aparece a la derecha; en una estrecha, debajo del material de trabajo. Nada se aplica al original.

Si vuelves a **Todas las herramientas**, puedes retomar el trabajo mientras Pliego siga abierto. Cerrar la aplicación no conserva los borradores; una copia que ya guardaste sí queda en el disco.

<p align="center">
  <img src="media/unir-pdfs.png" width="760" alt="Pantalla de Unir PDFs: a la izquierda se añaden archivos; a la derecha se anuncia que el original no se modifica.">
</p>

## Juntar dos PDF

1. En la portada, elige **Unir PDFs** y pulsa **Añadir PDFs**. Para probar, elige dos PDF sencillos sin datos privados: un comprobante de muestra y un anexo, por ejemplo.
2. Coloca el comprobante primero y el anexo después con **Subir** o **Bajar**. Las filas se desplazan para mostrar el cambio y Pliego indica la nueva posición. **Quitar** solo retira un archivo de la lista; no lo borra del disco.
3. Pulsa **Guardar una copia…**. El nombre sugerido termina en `-unido.pdf`; puedes cambiarlo. Si ya existe un archivo con ese nombre, elige otro.
4. Cuando aparezca la confirmación, abre la copia desde el mismo panel para comprobar que todo quedó en su sitio.

## Preparar páginas

- **Organizar páginas** sirve cuando quieres conservar el documento, pero cambiar su orden u orientación. Elige una miniatura y usa **Mover antes**, **Mover después** o **Girar 90°**. **Deshacer** recupera el estado anterior. La miniatura gira antes de que guardes.
- **Extraer páginas** sirve si solo quieres enviar algunas hojas. Marca las necesarias; el PDF nuevo las conserva en su orden original. Pliego no modifica lo que haya dentro de cada hoja: extraer unas páginas no equivale a tachar información.

Si guardas las páginas 2 y 4 y después marcas también la 3, la última copia sigue teniendo solo las páginas 2 y 4. El panel distingue esa copia de la selección que tienes ahora. Guarda una copia nueva con otro nombre para incluir la 3.

## Fotos e imágenes

**Fotos a PDF** coloca una foto por hoja Carta, ajustada sin recortar. Usa JPG o PNG y fíjate en las miniaturas, los números y la indicación de primera hoja para comprobar el orden. En sentido contrario, **PDF a imágenes** exporta la página completa —texto, dibujo y fotos—, no solo las imágenes incrustadas. Para compartir, empieza por **JPG a 150 ppp**; para bordes más nítidos, prueba **PNG a 300 ppp**. Un ajuste más alto no recupera el detalle que ya se perdió al escanear.

Al exportar imágenes, pon nombre a **una carpeta nueva** y elige dónde crearla. Pliego no añade imágenes a una carpeta de salida que ya exista.

## Comprimir y reconocer texto

**Comprimir PDF** optimiza la estructura sin bajar la resolución de las imágenes. Si el PDF ya está optimizado o contiene elementos que no conviene reescribir, el resultado puede ocupar lo mismo. Pliego informa del peso de origen y el final.

**Reconocer texto** añade una capa buscable a páginas escaneadas. Elige **Español**, **Inglés** o ambos, guarda la copia y busca una palabra visible. Si una página ya contiene texto, se omite; un pie de página digital basta para que también se omita la imagen de esa página. Algunos PDF cifrados, firmados, recortados o girados pueden no admitirse para OCR. Verifica los datos que importen: el reconocimiento puede equivocar una letra, un nombre o una cifra.

## Si Pliego no acepta un archivo

- **El nombre de destino ya existe:** prueba con otro nombre. El original y los otros archivos existentes quedan intactos.
- **El PDF tiene estructuras que Pliego no puede conservar al reordenar:** usa una copia ordinaria si tienes una, o trabaja el original con una herramienta que admita ese tipo de PDF. Pliego no elimina en silencio firmas, formularios o marcadores para forzar la operación.
- **El resultado no se abre:** búscalo en la ubicación que se indica al guardar y comprueba que tu escritorio tiene asociada una aplicación para su formato. Si el error es de motores, consulta [el diagnóstico de instalación](instalacion.md#diagnóstico).
