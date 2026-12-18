# Lunaris Feed Privacy Policy

Last updated December 18, 2026

**Lunaris Feed does not collect telemetry.** You can use the desktop app without an account. As the developer, I do not receive your subscriptions, reading history, searches, API keys, device identifiers, usage statistics, or crash reports through the app. There is no Lunaris analytics service or advertising SDK.

## What stays on your device

Lunaris Feed keeps your library in a local SQLite database. It stores feed addresses, categories, preferences, article text, links to media, read and saved status, and cached translations. It also stores information used to refresh feeds efficiently, such as the last successful check, error status, ETag, and Last-Modified. Searches run locally.

The Windows portable edition stores the library and cached images in `LunarisData` next to the executable. The installed Windows edition and Linux AppImage use the operating system’s application data and cache directories. The app limits its image cache to 96 MiB and removes older images during cleanup. The library is separate from this cache.

If you save a translation API key, the app uses your operating system’s credential store, including in the portable edition. The key is separate from the library and OPML exports.

## When the app connects to the internet

Lunaris Feed contacts services directly to perform the tasks below. Their servers can see ordinary request details such as your IP address, the requested URL, the time of the request, and the app’s name and version. A private feed URL may contain an access token. Each service handles requests under its own privacy policy.

| Feature | What happens |
| --- | --- |
| Feed discovery and refresh | The app requests the site or feed address you enter and may follow advertised feed links and redirects. It checks subscriptions at startup and periodically, including while running in the system tray. When available, it sends previously received cache validators to check for changes. |
| Articles, images, and podcasts | Opening an article may fetch its original page for local text extraction. Visible images are requested from their hosts. Starting an episode requests audio from the podcast host. Seeking may request another part of the file. |
| Translation | When you request a translation that is not already cached, the app sends the title, article text, target language, and your API key directly to the provider you chose, Google Cloud Translation or DeepL. |
| Read aloud | The app passes text to the speech engine available on your device. Some voices may use an online service, depending on your system and voice settings. |
| Update checks | By default, the app asks GitHub for the latest release when the window opens and about once a day while it stays open. The app compares versions locally. You can turn off **Check automatically** under **Settings → Updates** and check manually instead. |

Opening an external link hands the address to your default browser. Desktop notifications may show feed names and article titles on your screen. You can adjust alerts per feed, per category, or for the whole library.

## Managing your data

- Remove a feed to delete its articles and cached translations from the library, including saved articles from that feed. Moving it to **Uncategorized** keeps the subscription and articles.
- Remove a saved API key in **Settings** by selecting the provider and using the trash button. Repeat for each provider you used.
- To clear the local library, quit the app completely, including the tray process, and remove its data and cache folders. Keep a backup first if you want to preserve your library.
- OPML files contain feed names, URLs, and categories. Review them for private links before sharing. If you place an export or a portable library in a synced folder, your sync provider may copy it to other devices or the cloud.

## Questions

Use the [Lunaris Feed issue tracker](https://github.com/CTRL-Tito/LunarisFeed/issues) for general questions. Keep API keys, private feed addresses, and personal reading data out of public reports.
