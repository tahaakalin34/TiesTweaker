<p align="center"><b>English</b> &nbsp;·&nbsp; <a href="README.tr.md">Türkçe</a></p>
<p align="center"><img src="docs/img/en/banner.png" alt="Ties Tweaker" width="100%"></p>
<p align="center">
  <a href="https://github.com/tahaakalin34/TiesTweaker/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/tahaakalin34/TiesTweaker?style=flat-square&color=2f6bff"></a>
  <a href="https://github.com/tahaakalin34/TiesTweaker/actions/workflows/ci.yml"><img alt="Tests" src="https://img.shields.io/github/actions/workflow/status/tahaakalin34/TiesTweaker/ci.yml?branch=main&style=flat-square&label=tests"></a>
  <a href="LICENSE"><img alt="GPLv3" src="https://img.shields.io/badge/license-GPLv3-2f6bff?style=flat-square"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-2f6bff?style=flat-square">
  <a href="#languages"><img alt="6 languages" src="https://img.shields.io/badge/languages-6-2f6bff?style=flat-square"></a>
</p>
<h3 align="center">The gaming toolkit that shows you the receipt.</h3>
<p align="center">Tweaks you can measure and undo, clips, smart RAM, console mode, music and themes. Free, open source, no account, no ads, no telemetry.</p>
<p align="center"><a href="https://github.com/tahaakalin34/TiesTweaker/releases/latest/download/TiesTweaker.exe"><b>⬇ Download TiesTweaker.exe</b></a> &nbsp;·&nbsp; <a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md">Contribute</a></p>

## Why another tweaker?

Most "FPS boosters" ask you to believe them. Ties Tweaker measures your game before and after, and tells you when a tweak did **nothing**. Every change goes into a log and can be undone, one by one or all at once.

![The proof page compares two measurements](docs/img/en/proof.png)
<p align="center"><sub>Example data, not a promise. Your own numbers come from your own game.</sub></p>

## What is inside

| | |
|---|---|
| **Check-up** | Finds missed settings: screen Hz, RAM speed, wrong graphics card, Resizable BAR, power plan. Only reads. |
| **Tweaks** | Safe, careful and risky shelves. Risky ones offer to be tested in your game first. |
| **Per game** | Profiles that switch on with the game and off after it, with NVIDIA settings and volume levels. |
| **Proof machine** | Average FPS, 1% low and stutters, before and after, with an honest verdict. |
| **Session receipts** | Play, quit, get a receipt. Warns you when a game got slower and lists what changed since. |
| **Clips** | One key saves the last seconds. Nothing is uploaded. |
| **Smart RAM and lag** | Who eats your memory, who eats your line, ping under load. |
| **Console mode and overlay** | A full-screen launcher for the gamepad; Spotify, YouTube, Kick and Twitch over your game. |
| **Themes** | Modern black, five retro looks, a workshop to draw your own and a community to share them. |

<table>
  <tr><td width="50%"><img src="docs/img/en/checkup.png" alt="Check-up"></td><td width="50%"><img src="docs/img/en/witch.png" alt="Tweaks in the wizard theme"></td></tr>
  <tr><td><img src="docs/img/en/community.png" alt="Community themes"></td><td><img src="docs/img/en/workshop.png" alt="Theme workshop"></td></tr>
</table>

## Install

1. Download [**TiesTweaker.exe**](https://github.com/tahaakalin34/TiesTweaker/releases/latest/download/TiesTweaker.exe). There is no installer, it is one file.
2. Run it. Windows may say *"Windows protected your PC"* because the file is not signed yet: **More info → Run anyway**.
3. To remove it, undo your changes on the **Repair Log** page, quit the app and delete the file. Its data is in `%LOCALAPPDATA%\TiesTweaker`.

Needs 64-bit Windows 11, or Windows 10 with [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). It has only been tried on Windows 11 so far.

**Check the file yourself:** the exe is built by [GitHub Actions](.github/workflows/release.yml) from the code you see here. Compare it with `SHA256SUMS.txt` on the release, or run `gh attestation verify TiesTweaker.exe --repo tahaakalin34/TiesTweaker`.

## Languages

English, Türkçe, Deutsch, Español, Français and Italiano. The app follows the language of Windows; you can pick another one in the first tour or under **Settings → General**.

The app is written in Turkish and the other five have not been read by a native speaker yet. If a sentence sounds odd, [tell us](https://github.com/tahaakalin34/TiesTweaker/issues/new/choose) or [fix the line](CONTRIBUTING.md#languages). A new language is one file.

## Honest limits

- This is an early version. Some parts have not been tried on many machines yet, above all AMD cards, clips in real games and settings that need administrator rights.
- It never injects code into games and leaves the windows and processes of anti-cheat games alone. Still, no anti-cheat company has approved it, so choose knowingly in competitive games.
- It does not touch Defender or Windows Update, and it does not promise FPS.

## Privacy

Measurements, clips and settings stay on your PC. Only the community page sends anything about you: the theme you share, the nickname you type, your likes, and a random key instead of an account.

## Contributing

**Pull requests are open.** Bug fixes, new tweaks with a source, translations and themes are all welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), or [open an issue](https://github.com/tahaakalin34/TiesTweaker/issues/new/choose) if you only have an idea. If you like the project, a ⭐ helps others find it.

```powershell
git clone https://github.com/tahaakalin34/TiesTweaker
cd TiesTweaker
cargo run -p ties-tweaker
```

## License

[GPLv3](LICENSE). You may use, change and share it; if you share a changed version, share its code too. Other people's work inside is listed in [THIRD_PARTY.md](THIRD_PARTY.md).
