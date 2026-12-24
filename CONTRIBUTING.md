# Contributing

Thanks for looking in. **Pull requests are open to everyone**, in English or Turkish. [Türkçesi aşağıda.](#türkçe)

## How to send a change
1. [Fork](https://github.com/tahaakalin34/TiesTweaker/fork) the repository and make a branch.
2. Make your change and run the tests below.
3. Open a pull request against `main`. Say what changes for the user and how you tried it. A picture helps when the look changes.

For something big, open an issue first so nobody works in vain.

## Good first steps
- **Languages.** Read the app in yours and fix what sounds odd, or [add a new one](#languages).
- **Trying it on other machines:** AMD cards, Windows 10, HDR, two screens. A report is a contribution too.
- Unticked lines in [docs/OZELLIKLER.md](docs/OZELLIKLER.md) (Turkish).

## Build and test
You need Windows, [Rust](https://rustup.rs) with the MSVC build tools, and Node.js 24 or newer for the community server tests.

```powershell
cargo run -p ties-tweaker      # start the app
cargo test                     # Rust tests, they do not change your Windows settings
node --test cloud/test/worker.test.mjs
```

| Folder | What |
|---|---|
| `core/` | Reads the hardware, knows the tweaks, keeps the log. No window. |
| `app/` | The Tauri app: windows, overlay, clips, browser, music. |
| `ui/` | HTML, CSS and JavaScript, no framework, no build step. |
| `lang/` | One file per language. |
| `cloud/` | The community server (Cloudflare Workers and D1). |

## Languages
The code is written in Turkish, and the Turkish sentence is also the key: `"Yeniden tara": "Scan again"`. To fix a translation, change the right-hand side in `lang/<code>.json`.

**A new language** takes three steps: copy `lang/en.json` to `lang/<code>.json` and translate the right-hand sides, add one line to `ALL` in `core/src/lang.rs`, and add its name to `NAMES` in `ui/js/settings.js`.

- `{0}` is a part the app fills in. It may move, but it must stay. `{0|game|games}` picks a word for one and for more.
- `§` in a key only tells two meanings apart. Never write it in a translation.
- Do not add `<`, `>`, `"` or a backtick the Turkish text does not have.
- New text in the code goes through ``T`…` `` in JavaScript and `tr` or `tf` in Rust, and gets a line in every file. `cargo test` checks that all files match.

## House rules
These protect people's PCs, so a change that breaks one is not merged:
1. **No placebo.** A new tweak needs a source or a measurement, and its price is written next to it.
2. **Everything can be undone.** Read the old value, write it to the log, apply, read again.
3. **The interface never runs as administrator.** The helper accepts only known tweak ids, never free commands.
4. **Never** switch off Defender or Windows Update, inject code into games, or touch anti-cheat games.
5. **No telemetry, ads or accounts.** Data stays on the PC.
6. Browser cookie protection is not bypassed.

By sending a change you agree that it is published under [GPLv3](LICENSE).

---

## Türkçe
**Pull request'ler herkese açık**, Türkçe ya da İngilizce yazabilirsin.

1. Depoyu [fork'la](https://github.com/tahaakalin34/TiesTweaker/fork), bir dal (branch) aç.
2. Değişikliğini yap, `cargo test` çalıştır.
3. `main` dalına pull request aç. Kullanıcı için ne değiştiğini ve nasıl denediğini yaz, görünüm değiştiyse resim ekle.

Büyük bir şey yapacaksan önce issue aç ki emeğin boşa gitmesin. Kod yazmıyorsan da işe yararsın: AMD kartta, Windows 10'da ya da HDR ekranda deneyip sonucu yazman bizim için değerli. Sırada bekleyen işler [docs/OZELLIKLER.md](docs/OZELLIKLER.md) dosyasındaki işaretsiz satırlar.

**Çeviri:** Kod Türkçe yazılır, Türkçe cümle aynı zamanda anahtardır. Bir çeviriyi düzeltmek için `lang/` klasöründeki dosyada satırın sağ tarafını değiştir. Yeni dil için `lang/en.json` dosyasını kopyalayıp çevir, `core/src/lang.rs` içindeki `ALL` listesine ve `ui/js/settings.js` içindeki `NAMES` listesine birer satır ekle. `{0}` gibi parçalar yer değiştirebilir ama silinemez. `cargo test` eksikleri söyler.

**Değişmeyen kurallar:** plasebo ayar yok (kaynak ya da ölçüm iste), her şey geri alınabilir, arayüz yönetici olarak çalışmaz, Defender ve Windows Update kapatılmaz, oyuna kod sokulmaz, telemetri ve reklam yok.

Gönderdiğin değişiklik [GPLv3](LICENSE) ile yayınlanır.
