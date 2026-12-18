<p align="center">
  <img src="artwork/lunaris_icon.png" alt="" width="84" height="84">
</p>

<h1 align="center">Lunaris Feed</h1>

<p align="center">Un lector de RSS y pódcasts para Windows y Linux que guarda tu biblioteca en tu equipo.</p>

<p align="center">
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-setup.exe"><img src="docs/downloads/windows-setup.svg" alt="Descargar el instalador para Windows" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-portable.exe"><img src="docs/downloads/windows-portable.svg" alt="Descargar la versión portátil para Windows" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed.AppImage"><img src="docs/downloads/linux.svg" alt="Descargar el AppImage para Linux" height="36"></a>
</p>

<p align="center">
  <a href="README.md">Português (Brasil)</a> · <a href="README.en.md">English</a> · <strong>Español</strong>
</p>

Creé Lunaris Feed en mi tiempo libre para seguir los sitios que leo y escuchar mis pódcasts en un mismo lugar. Es un proyecto personal sin ánimo de lucro y forma parte de un grupo de proyectos que decidí compartir públicamente hace poco.

[Ver el tema claro](screenshots/LunarisFeed-light.png) · [Ver el tema oscuro](screenshots/LunarisFeed-dark.png) · [Todas las versiones](https://github.com/CTRL-Tito/LunarisFeed/releases)

## Primeros pasos

Las tres descargas son para sistemas de 64 bits (x86-64).

- **Instalador para Windows** — Ejecuta el instalador y sigue las instrucciones.
- **Versión portátil para Windows** — Guarda el ejecutable en una carpeta donde tengas permiso de escritura. La biblioteca se guarda en `LunarisData`, junto al ejecutable. Para actualizar, sal de la aplicación y sustituye solo el archivo `.exe`.
- **Linux** — Dale permiso de ejecución al AppImage con `chmod +x LunarisFeed.AppImage` y abre el archivo.

Elige **Añadir feed** y pega la dirección de un sitio web, como `tecnoblog.net`. Lunaris busca un feed anunciado en la página. Si el sitio no indica ninguno, pega la URL directa del RSS, Atom o JSON Feed. Si ya usas otro lector, importa tus suscripciones en **Ajustes → OPML**.

## Qué puedes hacer

- **Ponerte al día.** Consulta los artículos destacados en **Inicio**, reúne tus fuentes favoritas en **Mis intereses** y pulsa `Ctrl+K` para buscar en toda tu biblioteca.
- **Leer artículos.** El modo de lectura extrae el texto y las imágenes cuando están disponibles. Ajusta el tamaño de la letra, guarda un artículo, escucha la lectura en voz alta o abre el original en el navegador. Lunaris elimina parámetros de seguimiento habituales al copiar o abrir enlaces de artículos.
- **Escuchar pódcasts.** Elige **Escuchar episodio** en la lista o en el lector. Ajusta la velocidad y el volumen, avanza o retrocede 15 segundos y sigue escuchando mientras navegas.
- **Organizar suscripciones.** Arrastra las categorías para cambiar su orden. Suelta un feed en otra categoría o en **Quitar de la categoría** para dejarlo en **Sin categoría**. Importa y exporta suscripciones en formato OPML.
- **Controlar las actualizaciones.** Define el intervalo en minutos o actualiza con `Ctrl+R`. Activa las notificaciones por fuente, por categoría o para todas las suscripciones. Un aviso junto a las fuentes que fallan te permite corregir su dirección.
- **Traducir artículos.** Usa tu propia clave de API de Google Cloud Translation o DeepL para traducir artículos al idioma de la interfaz. El proveedor puede cobrar por el uso.
- **Personalizar la aplicación.** Alterna entre los temas claro y oscuro y elige español, portugués de Brasil o inglés. Minimiza la ventana para seguir escuchando. Al cerrar la ventana y dejar la aplicación en la bandeja del sistema, se detiene el audio y se siguen comprobando las fuentes.
- **Buscar nuevas versiones.** En **Ajustes → Actualizaciones**, consulta GitHub y descarga la edición que corresponda a tu instalación.

## Cómo funciona

Lunaris utiliza Rust, Tauri y Svelte. Guarda tu biblioteca en una base de datos SQLite local, carga los artículos en grupos de 30, consulta hasta tres fuentes a la vez y almacena las imágenes en caché. Si el servidor responde con `304 Not Modified`, Lunaris evita volver a procesar el feed.

## Privacidad y licencia

Lunaris Feed funciona sin cuenta y no recopila telemetría. Se conecta directamente a las fuentes y los servicios que utilizas. La [política de privacidad](PRIVACY.md), en inglés, explica estas conexiones y cómo gestionar tus datos.

Código abierto bajo la [licencia MIT](LICENSE).
