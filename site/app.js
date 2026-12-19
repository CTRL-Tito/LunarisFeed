const messages = {
  "pt-BR": {
    features: "Recursos",
    project: "O projeto",
    language: "Idioma",
    dark: "Ativar tema escuro",
    light: "Ativar tema claro",
    title: "Seus feeds,",
    emphasis: "no seu ritmo.",
    intro:
      "Um leitor leve de RSS e podcasts para acompanhar seus sites favoritos, ler e ouvir em um só lugar.",
    windows: "Baixar para Windows",
    linux: "Baixar para Linux",
    portable: "Windows portátil",
    versions: "Todas as versões",
    preview: "Ampliar captura do Lunaris Feed",
    close: "Fechar",
    alt: "Tela inicial do Lunaris Feed com categorias, destaques e artigos recentes",
    heading: "Para ler e ouvir com calma",
    low: "Baixo consumo",
    lowText:
      "O Lunaris carrega 30 artigos por vez e reaproveita imagens para economizar memória e dados.",
    read: "Interface simples",
    readText:
      "Ajuste o tamanho do texto, salve artigos para depois ou ouça a leitura em voz alta.",
    listen: "Podcasts integrados",
    listenText:
      "Escolha a velocidade do episódio e continue ouvindo enquanto explora seus feeds.",
    local: "Biblioteca local",
    localText:
      "Suas assinaturas ficam no computador. Sem conta e sem telemetria. Importe e exporte feeds em OPML.",
    letter: "Um projeto pessoal",
    note: "Criei o Lunaris Feed no meu tempo livre para reunir os sites que leio e os podcasts que ouço. Resolvi abrir o código e compartilhar o app com quem também queria um lugar assim.",
    updates:
      "Ele ainda tem suas imperfeições. Faço o melhor que posso a cada versão e vou publicar atualizações frequentes. Se algo fizer falta, me conte no GitHub.",
    feedback: "Enviar uma sugestão",
    top: "Voltar ao topo",
  },
  en: {
    features: "Features",
    project: "The project",
    language: "Language",
    dark: "Switch to dark mode",
    light: "Switch to light mode",
    title: "Your feeds,",
    emphasis: "at your pace.",
    intro:
      "A lightweight RSS and podcast reader to follow your favorite sites, read and listen in one place.",
    windows: "Download for Windows",
    linux: "Download for Linux",
    portable: "Portable Windows version",
    versions: "All releases",
    preview: "Enlarge Lunaris Feed screenshot",
    close: "Close",
    alt: "Lunaris Feed home screen with categories, highlights and recent articles",
    heading: "Settle in to read and listen",
    low: "Light on resources",
    lowText:
      "Lunaris loads 30 articles at a time and reuses cached images to save memory and data.",
    read: "Simple interface",
    readText:
      "Adjust the text size, save articles for later or have them read aloud.",
    listen: "Built-in podcasts",
    listenText:
      "Set the playback speed and keep listening while you browse your feeds.",
    local: "Local library",
    localText:
      "Your subscriptions stay on your computer. No account or telemetry. Import and export feeds with OPML.",
    letter: "A personal project",
    note: "I built Lunaris Feed in my spare time to bring together the sites I read and the podcasts I listen to. I decided to open the source code and share the app with anyone who wanted a place like that too.",
    updates:
      "It still has rough edges. I do my best with each release and will publish frequent updates. If you’re missing something, let me know on GitHub.",
    feedback: "Send a suggestion",
    top: "Back to top",
  },
  es: {
    features: "Funciones",
    project: "El proyecto",
    language: "Idioma",
    dark: "Activar tema oscuro",
    light: "Activar tema claro",
    title: "Tus feeds,",
    emphasis: "a tu ritmo.",
    intro:
      "Un lector ligero de RSS y pódcasts para seguir tus sitios favoritos, leer y escuchar en un solo lugar.",
    windows: "Descargar para Windows",
    linux: "Descargar para Linux",
    portable: "Windows portátil",
    versions: "Todas las versiones",
    preview: "Ampliar captura de Lunaris Feed",
    close: "Cerrar",
    alt: "Inicio de Lunaris Feed con categorías, destacados y artículos recientes",
    heading: "Para leer y escuchar con calma",
    low: "Bajo consumo",
    lowText:
      "Lunaris carga 30 artículos a la vez y reutiliza imágenes para ahorrar memoria y datos.",
    read: "Interfaz sencilla",
    readText:
      "Ajusta el tamaño del texto, guarda artículos para después o escúchalos en voz alta.",
    listen: "Pódcasts integrados",
    listenText:
      "Elige la velocidad del episodio y sigue escuchando mientras exploras tus feeds.",
    local: "Biblioteca local",
    localText:
      "Tus suscripciones se guardan en tu equipo. Sin cuenta ni telemetría. Importa y exporta feeds en OPML.",
    letter: "Un proyecto personal",
    note: "Creé Lunaris Feed en mi tiempo libre para reunir los sitios que leo y los pódcasts que escucho. Decidí abrir el código y compartir la aplicación con quienes también buscaban un lugar así.",
    updates:
      "Todavía tiene sus imperfecciones. Me esfuerzo por dar lo mejor en cada versión y publicaré actualizaciones frecuentes. Si echas algo en falta, cuéntamelo en GitHub.",
    feedback: "Enviar una sugerencia",
    top: "Volver arriba",
  },
};

const root = document.documentElement;
const select = document.querySelector("select");
const toggle = document.querySelector("#theme");
const dialog = document.querySelector("dialog");
function save(key, value) {
  try {
    localStorage.setItem(key, value);
  } catch {}
}
function render() {
  const t = messages[select.value];
  const mode = root.dataset.theme;
  root.lang = select.value;
  document.querySelector("meta[name=description]").content = t.intro;
  document
    .querySelectorAll("[data-text]")
    .forEach((el) => (el.textContent = t[el.dataset.text]));
  toggle.dataset.label = mode === "light" ? "dark" : "light";
  document.querySelectorAll("[data-label]").forEach((el) => {
    el.title = t[el.dataset.label];
    el.setAttribute("aria-label", el.title);
  });
  document.querySelectorAll(".capture").forEach((img) => {
    img.alt = t.alt;
    img.src = "LunarisFeed-" + mode + ".png";
  });
  document.querySelector(".logo").src = "lunaris_bar_" + mode + ".png";
}
select.value =
  { en: "en", es: "es" }[navigator.language.split("-")[0]] || "pt-BR";
try {
  const lang = localStorage.getItem("lunaris-language");
  if (Object.hasOwn(messages, lang)) select.value = lang;
} catch {}
select.onchange = () => {
  save("lunaris-language", select.value);
  render();
};
toggle.onclick = () => {
  root.dataset.theme = root.dataset.theme === "light" ? "dark" : "light";
  save("lunaris-theme", root.dataset.theme);
  render();
};
document.querySelector(".preview").onclick = () => dialog.showModal();
dialog.onclick = () => dialog.close();
render();
