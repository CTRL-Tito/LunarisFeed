<p align="center">
  <img src="artwork/lunaris_icon.png" alt="" width="84" height="84">
</p>

<h1 align="center">Lunaris Feed</h1>

<p align="center">Um leitor de RSS e podcasts para Windows e Linux, com a biblioteca no seu computador.</p>

<p align="center">
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-setup.exe"><img src="docs/downloads/windows-setup.svg" alt="Baixar o instalador para Windows" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-portable.exe"><img src="docs/downloads/windows-portable.svg" alt="Baixar a versão portátil para Windows" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed.AppImage"><img src="docs/downloads/linux.svg" alt="Baixar o AppImage para Linux" height="36"></a>
</p>

<p align="center">
  <strong>Português (Brasil)</strong> · <a href="README.en.md">English</a> · <a href="README.es.md">Español</a>
</p>

Criei o Lunaris Feed no meu tempo livre. Queria acompanhar os sites que leio e ouvir meus podcasts no mesmo lugar. É um projeto pessoal, sem fins lucrativos, e faz parte de um grupo de projetos que decidi tornar públicos recentemente.

[Ver o tema claro](screenshots/LunarisFeed-light.png) · [Ver o tema escuro](screenshots/LunarisFeed-dark.png) · [Todas as versões](https://github.com/CTRL-Tito/LunarisFeed/releases)

## Primeiros passos

Os três downloads são para sistemas de 64 bits (x86-64).

- **Windows instalado** — Execute o instalador e siga as instruções.
- **Windows portátil** — Salve o executável em uma pasta onde você possa gravar arquivos. A biblioteca fica na pasta `LunarisData`, ao lado do executável. Para atualizar, saia do app e substitua apenas o `.exe`.
- **Linux** — Dê permissão de execução ao AppImage com `chmod +x LunarisFeed.AppImage` e abra o arquivo.

Abra **Adicionar feed** e cole o endereço de um site, como `tecnoblog.net`. O Lunaris procura um feed anunciado na página. Se o site não indicar nenhum, cole o link direto do RSS, Atom ou JSON Feed. Se você já usa outro leitor, importe suas assinaturas em **Configurações → OPML**.

## O que você pode fazer

- **Acompanhar o dia.** Veja os destaques em **Início**, reúna seus feeds favoritos em **Meus interesses** e use `Ctrl+K` para pesquisar em toda a biblioteca.
- **Ler artigos.** O modo de leitura extrai texto e imagens quando disponíveis. Ajuste o tamanho da fonte, salve a matéria, escute o texto em voz alta ou abra o original no navegador. O app remove rastreadores comuns ao copiar ou abrir links.
- **Ouvir podcasts.** Escolha **Ouvir episódio** na lista ou no leitor. Ajuste a velocidade e o volume, avance ou volte 15 segundos e continue ouvindo enquanto navega.
- **Organizar assinaturas.** Arraste categorias para reordená-las. Solte um feed em outra categoria ou em **Retirar da categoria** para mantê-lo em **Sem categoria**. Importe e exporte assinaturas em OPML.
- **Controlar as atualizações.** Defina o intervalo de verificação em minutos ou atualize com `Ctrl+R`. Ative notificações por feed, por categoria ou para todos. Um aviso indica feeds com falhas e permite corrigir o endereço.
- **Traduzir.** Use sua própria chave de API do Google Cloud Translation ou DeepL para traduzir artigos para o idioma da interface. O provedor pode cobrar pelo uso.
- **Personalizar o app.** Alterne entre os temas claro e escuro e escolha português, inglês ou espanhol. Minimize a janela para continuar ouvindo. Ao fechar para a bandeja, o áudio para e a verificação dos feeds continua.
- **Buscar novas versões.** Em **Configurações → Atualizações**, consulte o GitHub e baixe a edição correspondente à que você usa.

## Como funciona

O app usa Rust, Tauri e Svelte. A biblioteca fica em um banco SQLite local. O Lunaris carrega 30 artigos por vez, limita as verificações simultâneas a três feeds e reutiliza imagens em cache. Quando o servidor responde com `304 Not Modified`, o app pula o processamento do feed.

## Privacidade e licença

O Lunaris Feed funciona sem conta e não coleta telemetria. O app se conecta diretamente às fontes e aos serviços que você utiliza. A [política de privacidade](PRIVACY.md), em inglês, explica essas conexões e como gerenciar seus dados.

Código aberto sob a [licença MIT](LICENSE).
