# Pliego para Fedora

Pliego trabaja con PDF en tu equipo. Elige una tarea, prepara el resultado y guarda una copia: la aplicación no reemplaza el archivo de origen ni sube documentos.

## Abrir Pliego

Este paquete está hecho para **Fedora 45 en x86_64**, con una sesión gráfica. Extrae toda la carpeta y abre **Pliego**. Desde una terminal situada en la carpeta extraída:

```bash
./Pliego
```

Mantén `runtime/` al lado de `Pliego`: contiene los motores de PDF y OCR en español e inglés. No hace falta instalar los motores por separado ni usar `sudo`.

## Una primera copia

Elige **Unir PDFs**, añade dos documentos sencillos y usa los botones **Subir** y **Bajar** para fijar el orden. Pulsa **Guardar una copia…** y ponle un nombre nuevo. La confirmación y el botón para abrir el archivo aparecen juntos. Si editas el trabajo después, la última copia no cambia hasta que guardes otra.

## Si algo no abre

```bash
./Pliego --version
./Pliego --verificar-motores
```

El diagnóstico debería encontrar PDFium y los idiomas `eng` y `spa`. Si la ventana no abre, ejecuta `./Pliego` desde una terminal en tu sesión gráfica para ver el mensaje de error.

[Guía de uso en GitHub](https://github.com/Yarlan1503/pliego/blob/main/docs/uso.md) · [Código y compilación](https://github.com/Yarlan1503/pliego)