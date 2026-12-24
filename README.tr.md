<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>Türkçe</b></p>
<p align="center"><img src="docs/img/tr/banner.png" alt="Ties Tweaker" width="100%"></p>
<p align="center">
  <a href="https://github.com/tahaakalin34/TiesTweaker/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/tahaakalin34/TiesTweaker?style=flat-square&color=2f6bff"></a>
  <a href="https://github.com/tahaakalin34/TiesTweaker/actions/workflows/ci.yml"><img alt="Tests" src="https://img.shields.io/github/actions/workflow/status/tahaakalin34/TiesTweaker/ci.yml?branch=main&style=flat-square&label=tests"></a>
  <a href="LICENSE"><img alt="GPLv3" src="https://img.shields.io/badge/license-GPLv3-2f6bff?style=flat-square"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-2f6bff?style=flat-square">
  <a href="#diller"><img alt="6 dil" src="https://img.shields.io/badge/dil-6-2f6bff?style=flat-square"></a>
</p>
<h3 align="center">Fişini kesen oyuncu araç takımı.</h3>
<p align="center">Ölçebildiğin ve geri alabildiğin ayarlar, klipler, akıllı RAM, konsol modu, müzik ve temalar. Ücretsiz, açık kaynak; hesap, reklam ve telemetri yok.</p>
<p align="center"><a href="https://github.com/tahaakalin34/TiesTweaker/releases/latest/download/TiesTweaker.exe"><b>⬇ TiesTweaker.exe indir</b></a> &nbsp;·&nbsp; <a href="CHANGELOG.md">Sürümler</a> &nbsp;·&nbsp; <a href="docs/OZELLIKLER.md">Bütün özellikler</a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md#türkçe">Katkıda bulun</a></p>

## Neden bir tweaker daha?

Çoğu "FPS booster" ona inanmanı ister. Ties Tweaker oyununu ayardan önce ve sonra ölçer, ayar **hiçbir işe yaramadıysa** onu da söyler. Her değişiklik günlüğe yazılır, tek tek ya da topluca geri alınır.

![Kanıt Makinesi iki ölçümü karşılaştırır](docs/img/tr/proof.png)
<p align="center"><sub>Örnek veri, söz değil. Senin sayıların kendi oyunundan gelir.</sub></p>

## İçinde ne var?

| | |
|---|---|
| **Check-up** | Kaçırılmış ayarları bulur: ekran Hz'i, RAM hızı, yanlış ekran kartı, Resizable BAR, güç planı. Sadece okur. |
| **Tweak Tezgâhı** | Güvenli, dikkatli ve riskli raflar. Riskli olanı önce oyununda denemeyi önerir. |
| **Oyun başına profil** | Oyunla açılır, oyunla kapanır. NVIDIA ayarları ve ses düzeyleri dahil. |
| **Kanıt Makinesi** | Ortalama FPS, 1% low ve takılma: önce, sonra ve dürüst bir sonuç. |
| **Seans Fişi ve Düşüş Alarmı** | Oyunu kapat, fişini al. Oyun yavaşladıysa haber verir, arada ne değiştiğini listeler. |
| **Klipler** | Tek tuşla son saniyeleri kaydeder. Hiçbir şey internete yüklenmez. |
| **Akıllı RAM ve Lag Azaltıcı** | RAM'i kim yiyor, interneti kim yiyor, hat doluyken ping ne oluyor. |
| **Konsol modu ve overlay** | Gamepad için tam ekran; Spotify, YouTube, Kick ve Twitch oyununun üstünde. |
| **Temalar** | Modern siyah, beş retro görünüm, kendi temanı çizeceğin atölye ve paylaşacağın topluluk. |

<table>
  <tr><td width="50%"><img src="docs/img/tr/checkup.png" alt="Check-up"></td><td width="50%"><img src="docs/img/tr/witch.png" alt="Büyücü temasında Tweak Tezgâhı"></td></tr>
  <tr><td><img src="docs/img/tr/community.png" alt="Topluluk temaları"></td><td><img src="docs/img/tr/workshop.png" alt="Tema atölyesi"></td></tr>
</table>

## Kurulum

1. [**TiesTweaker.exe**](https://github.com/tahaakalin34/TiesTweaker/releases/latest/download/TiesTweaker.exe) dosyasını indir. Kurulum yok, tek dosya.
2. Çalıştır. Dosya henüz imzalı olmadığı için Windows *"Windows kişisel bilgisayarınızı korudu"* diyebilir: **Ek bilgi → Yine de çalıştır**.
3. Kaldırmak için **Tamirci Günlüğü** sayfasından değişikliklerini geri al, uygulamadan çık ve dosyayı sil. Verileri `%LOCALAPPDATA%\TiesTweaker` klasöründedir.

64 bit Windows 11 ya da [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) kurulu Windows 10 gerekir. Şimdiye kadar sadece Windows 11'de denendi.

**Dosyayı kendin doğrula:** exe'yi, burada gördüğün koddan [GitHub Actions](.github/workflows/release.yml) derler. Sürüm sayfasındaki `SHA256SUMS.txt` ile karşılaştır ya da `gh attestation verify TiesTweaker.exe --repo tahaakalin34/TiesTweaker` çalıştır.

## Diller

Türkçe, English, Deutsch, Español, Français ve Italiano. Uygulama Windows'un dilini kullanır; ilk tanıtımda ya da **Ayarlar → Genel** bölümünde başka bir dil seçebilirsin.

Uygulama Türkçe yazıldı, diğer beş dili henüz anadili o dil olan biri okumadı. Garip duran bir cümle görürsen [haber ver](https://github.com/tahaakalin34/TiesTweaker/issues/new/choose) ya da [satırı düzelt](CONTRIBUTING.md#türkçe). Yeni bir dil tek dosyadır.

## Dürüst sınırlar

- Bu erken bir sürüm. Bazı kısımlar henüz çok bilgisayarda denenmedi: en başta AMD kartlar, gerçek oyunda klip ve yönetici izni isteyen ayarlar.
- Oyunlara kod sokmaz, hile korumalı oyunların penceresine ve sürecine dokunmaz. Yine de hiçbir hile koruması firmasının resmî onayı yok, rekabetçi oyunlarda bilerek kullan.
- Defender'a ve Windows Update'e dokunmaz, FPS sözü vermez.

## Gizlilik

Ölçümlerin, kliplerin ve ayarların bilgisayarında kalır. Seninle ilgili bir şey gönderen tek yer Topluluk sayfasıdır: paylaştığın tema, yazdığın takma ad, beğenilerin ve hesap yerine rastgele bir anahtar.

## Katkıda bulun

**Pull request'lere açığız.** Hata düzeltmesi, kaynağı olan yeni ayar, çeviri ve tema: hepsi olur. [CONTRIBUTING.md](CONTRIBUTING.md#türkçe) ile başla. Sadece fikrin varsa [issue aç](https://github.com/tahaakalin34/TiesTweaker/issues/new/choose). Projeyi sevdiysen bir ⭐ başkalarının da bulmasını sağlar.

```powershell
git clone https://github.com/tahaakalin34/TiesTweaker
cd TiesTweaker
cargo run -p ties-tweaker
```

## Lisans

[GPLv3](LICENSE). Kullanabilir, değiştirebilir ve paylaşabilirsin; değiştirilmiş hâlini paylaşırsan kodunu da paylaşman gerekir. İçindeki başkalarına ait işler [THIRD_PARTY.md](THIRD_PARTY.md) dosyasında.
