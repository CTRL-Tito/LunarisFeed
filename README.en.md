<p align="center">
  <img src="artwork/lunaris_icon.png" alt="" width="84" height="84">
</p>

<h1 align="center">Lunaris Feed</h1>

<p align="center">An RSS and podcast reader for Windows and Linux that keeps your library on your computer.</p>

<p align="center">
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-setup.exe"><img src="docs/downloads/windows-setup.svg" alt="Download the Windows installer" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed-portable.exe"><img src="docs/downloads/windows-portable.svg" alt="Download the portable Windows edition" height="36"></a>
  <a href="https://github.com/CTRL-Tito/LunarisFeed/releases/latest/download/LunarisFeed.AppImage"><img src="docs/downloads/linux.svg" alt="Download the Linux AppImage" height="36"></a>
</p>

<p align="center">
  <a href="README.md">Português (Brasil)</a> · <strong>English</strong> · <a href="README.es.md">Español</a>
</p>

I built Lunaris Feed in my spare time to follow the sites I read and listen to podcasts in one place. I run it as a personal, non-profit project. It’s one of several projects I recently decided to share publicly.

[Light theme](screenshots/LunarisFeed-light.png) · [Dark theme](screenshots/LunarisFeed-dark.png) · [All releases](https://github.com/CTRL-Tito/LunarisFeed/releases)

## Getting started

All three downloads are for 64-bit (x86-64) systems.

- **Windows installer** — Run the installer and follow the prompts.
- **Portable Windows edition** — Save the executable in a writable folder. Your library lives in `LunarisData` beside the executable. To update, quit the app and replace only the `.exe`.
- **Linux** — Make the AppImage executable with `chmod +x LunarisFeed.AppImage`, then open it.

Choose **Add feed** and paste a website address such as `tecnoblog.net`. Lunaris looks for a feed advertised on the page. If the site doesn’t list one, paste a direct RSS, Atom, or JSON Feed URL. Moving from another reader? Import your subscriptions under **Settings → OPML**.

## What you can do

- **Catch up on the day.** See highlights on **Home**, follow your favorite feeds in **My interests**, and press `Ctrl+K` to search your entire library.
- **Read articles.** Reader mode extracts text and images when available. Adjust the type size, save a story, listen to it read aloud, or open the original in your browser. Lunaris removes common tracking parameters when you copy or open article links.
- **Listen to podcasts.** Select **Play episode** in the list or reader. Change playback speed and volume, skip forward or back 15 seconds, and keep listening as you browse.
- **Organize subscriptions.** Drag categories to reorder them. Drop a feed onto another category or onto **Remove from category** to keep it under **Uncategorized**. Import and export subscriptions as OPML.
- **Control feed checks.** Set an interval in minutes or refresh with `Ctrl+R`. Enable notifications for a feed, a category, or your entire library. A warning next to a failing feed lets you correct its address.
- **Translate articles.** Use your own Google Cloud Translation or DeepL API key to translate articles into the interface language. Your provider may charge for usage.
- **Make it your own.** Switch between light and dark themes and choose English, Brazilian Portuguese, or Spanish. Minimize the window to keep listening. Closing to the system tray stops playback and keeps feed checks running.
- **Check for new versions.** Open **Settings → Updates** to check GitHub and download the edition that matches your installation.

## How it works

Lunaris uses Rust, Tauri, and Svelte. It stores your library in a local SQLite database, loads 30 articles at a time, checks up to three feeds concurrently, and caches images. When a server returns `304 Not Modified`, Lunaris skips parsing that feed.

## Privacy and license

Lunaris Feed works without an account and collects no telemetry. It connects directly to your sources and the services you use. The [privacy policy](PRIVACY.md) explains these connections and how to manage your data.

Open source under the [MIT License](LICENSE).
