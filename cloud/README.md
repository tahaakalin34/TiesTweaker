# Topluluk sunucusu

Paylaşılan temaları, beğenileri ve bildirimleri tutar. Cloudflare Workers ve D1 üzerinde çalışır.

**Ücreti yok.** Ücretsiz planda günde 100.000 istek, 5 milyon satır okuma, 100.000 satır yazma ve 5 GB yer var
([Workers](https://developers.cloudflare.com/workers/platform/pricing/), [D1](https://developers.cloudflare.com/d1/platform/pricing/)).
Veritabanı sınırı dolunca para kesilmez, gece yarısına (UTC) kadar cevap vermez.

Bizimki yayında: `https://ties-tweaker.tiestools.workers.dev`. Kodu güncellemek için bu klasörde `npx wrangler deploy` yeter.

## Kendi sunucunu kurmak
1. https://dash.cloudflare.com/sign-up adresinden ücretsiz hesap aç.
2. `wrangler.toml` içindeki `database_id` değerini `BURAYA-NUMARA` yap. Sonra bu klasörde `powershell -ExecutionPolicy Bypass -File kur.ps1` yaz. Açılan sayfada izin ver.
3. Sonda çıkan adresi uygulamada **Ayarlar > Veri > Topluluk sunucusu** kutusuna yapıştır.
4. Herkese gidecek sürüm için adresi `app/src/cloud.rs` içindeki `HOME` satırına yaz ve yeniden derle.

## Neyi saklar
- Tema (6 renk, birkaç seçim, 16x16 simge), adı, takma ad, tarih.
- Kimin temasıysa onun rastgele anahtarının özeti. Hesap, e-posta ya da donanım bilgisi yok.
- Beğeni ve bildirimde internet adresinin geri çevrilemeyen kısa özeti. Bir kişinin yüzlerce anahtarla beğeni basmasını zorlaştırır.

## Kurallar
- Cihaz başına bir beğeni, aynı internetten bir temaya en çok 5. Kendi temanı beğenemezsin.
- Günde 5 paylaşım. Aynı tema iki kez paylaşılamaz.
- Kaba adlar baştan reddedilir. 4 ayrı internetten bildirilen tema gizlenir (beğenisi çoksa daha fazlası gerekir).

## Bakım
```
npx wrangler d1 execute ties-tweaker --remote --command "SELECT id, name, nick, likes, reports FROM themes WHERE hidden = 1"
npx wrangler d1 execute ties-tweaker --remote --command "UPDATE themes SET hidden = 0, reports = 0 WHERE id = 12; DELETE FROM reports WHERE theme = 12"
npx wrangler d1 execute ties-tweaker --remote --command "DELETE FROM themes WHERE id = 12"
```

## Deneme
`node --test cloud/test` kuralları sınar. `node cloud/test/local.mjs` sunucuyu bu bilgisayarda açar.
