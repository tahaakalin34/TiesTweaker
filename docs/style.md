# STYLE.md — "Sepia Arcade" Tasarım Sistemi

> **Tek cümle:** Eski bir oyun kılavuzu kitabının sayfasına gömülmüş, son derece modern bir cihaz ekranı.
> Kenarlar **analog ve sıcak**. Ekranlar ve cihazlar (gamepad, klavye, mouse) **soğuk, ince ve premium**.
> Bu kontrast markanın kendisidir. Asla karıştırma.

---

## 1. İki Katman Kuralı

| Katman | Ne | His | Kenar | Gölge |
|---|---|---|---|---|
| **KAĞIT** (dış dünya) | Sayfa, kartlar, butonlar, başlıklar | Sepya, analog, dokunsal, kitap | 2px koyu sepya, köşe 10–14px | Ofsetli "retro" gölge, hafif yumuşak |
| **CAM** (ekran/cihaz) | Sonuç ekranları, grafikler, gamepad/klavye/mouse çizimleri | Modern, koyu, net, premium | **1px ince**, yarı saydam | Çok hafif, geniş, düşük opaklık + iç parlama |

Kural: CAM her zaman KAĞIT'ın **içinde** durur, bir "cihaz çerçevesi" ile. Kağıt asla camın içine girmez.

---

## 2. Renkler

### Kağıt (Sepya) paleti
```css
:root {
  /* zemin */
  --paper-50:  #FBF5E9;  /* en açık sayfa, input zemini */
  --paper-100: #F4EAD5;  /* ana sayfa zemini */
  --paper-200: #EADCC0;  /* kart zemini */
  --paper-300: #DCC8A3;  /* bölücü, pasif buton */
  --paper-400: #C4A77B;  /* kenar açık */

  /* mürekkep */
  --ink-900: #2B1E14;    /* ana metin, kalın kenarlar */
  --ink-700: #4A3727;    /* ikincil metin */
  --ink-500: #7A6249;    /* soluk metin, placeholder */

  /* vurgu (sepyaya uyumlu, doygunluğu düşük) */
  --rust:   #B5542D;     /* ana aksiyon (primary buton) */
  --rust-d: #8E3E1F;     /* primary basılı / gölge */
  --olive:  #6B7A3A;     /* başarı, "GÜVENLİ" damgası */
  --mustard:#C9972E;     /* uyarı, "ŞÜPHELİ" */
  --oxblood:#8A2A22;     /* hata, "DOLANDIRICI" */
  --teal-ink:#2F5E5C;    /* link, ikincil vurgu */

  /* retro gölge rengi: siyah değil, koyu kahve */
  --shadow-ink: rgba(43, 30, 20, 0.85);
  --shadow-soft: rgba(43, 30, 20, 0.18);
}
```

### Cam (Modern ekran) paleti
```css
:root {
  --glass-bg:      #0E1114;               /* ekran zemini (saf siyah DEĞİL) */
  --glass-bg-2:    #151A1F;               /* panel içi yüzey */
  --glass-line:    rgba(255,255,255,0.08);/* 1px outline */
  --glass-line-hi: rgba(255,255,255,0.16);/* hover outline */
  --glass-text:    #E8ECEF;
  --glass-dim:     #8A949C;
  --glow-amber:    #FFB547;               /* ekran vurgusu: kağıttaki rust'ın neon kuzeni */
  --glow-mint:     #7CF5C4;               /* pozitif veri */
  --glow-coral:    #FF7A66;               /* negatif veri */
}
```
**Kural:** Ekranda tek bir parlak vurgu rengi kullan (varsayılan `--glow-amber`). Mint ve coral sadece veri içindir.

---

## 3. Tipografi

### Font ailesi (hepsi Google Fonts, ücretsiz)
| Rol | Font | Neden |
|---|---|---|
| **Display / Logo / H1** | **Jacquard 24** | 8-bit pikselli **kitap (blackletter) yazısı**. Eski el yazması ile NES'in buluştuğu yer. |
| **Süs harfi (drop-cap)** | **Jacquarda Bastarda 9** | Paragraf başı büyük harfler, damgalar, rozetler. Kitap hissini veren ana detay. |
| **UI / H2-H4 / Butonlar / Gövde** | **Pixelify Sans** (400–700) | Okunaklı piksel font. Uzun metinde yormaz, 8-bit hissini korur. |
| **Mikro etiket** | **Silkscreen** | 10–12px BÜYÜK HARF etiketler, kısayol tuşları. |
| **CAM ekran içi** | **JetBrains Mono** + **Inter** | Ekran modern olmalı. Sayılar mono, açıklamalar Inter. Piksel font ekrana **girmez**. |

```html
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Jacquard+24&family=Jacquarda+Bastarda+9&family=Pixelify+Sans:wght@400;500;600;700&family=Silkscreen&family=JetBrains+Mono:wght@400;600&family=Inter:wght@400;500;600&display=swap" rel="stylesheet">
```
```css
:root {
  --f-display: "Jacquard 24", "Pixelify Sans", serif;
  --f-cap:     "Jacquarda Bastarda 9", "Jacquard 24", serif;
  --f-ui:      "Pixelify Sans", system-ui, sans-serif;
  --f-label:   "Silkscreen", "Pixelify Sans", monospace;
  --f-mono:    "JetBrains Mono", ui-monospace, monospace;
  --f-screen:  "Inter", system-ui, sans-serif;
}
```

### Ölçek
| Token | Boyut / satır | Font |
|---|---|---|
| `display` | 72/1.0 (mobil 48) | Jacquard 24 |
| `h1` | 48/1.05 | Jacquard 24 |
| `h2` | 28/1.2 | Pixelify Sans 700 |
| `h3` | 20/1.3 | Pixelify Sans 600 |
| `body` | 17/1.6 | Pixelify Sans 400 |
| `small` | 14/1.5 | Pixelify Sans 400 |
| `label` | 11/1 · letter-spacing .08em · UPPERCASE | Silkscreen |

**Piksel font kuralları:**
- Jacquard'ı **asla 32px altında** kullanma, çamur gibi görünür.
- `-webkit-font-smoothing: antialiased;` + `text-rendering: optimizeLegibility;`
- Gövde metninde satır uzunluğu en fazla **68ch**.
- Drop-cap: Her makale ve sonuç açıklamasının ilk harfi Jacquarda Bastarda 9, 3 satır yüksekliğinde, `--rust` renginde.

```css
.prose > p:first-of-type::first-letter {
  font-family: var(--f-cap);
  float: left; font-size: 4.2em; line-height: .85;
  padding: 4px 8px 0 0; color: var(--rust);
}
```

---

## 4. Analog Butonlar (KAĞIT katmanı)

His: Eski bir ders kitabındaki baskı bloğu ya da arcade jetonu. **Kalın mürekkep kenar + ofset retro gölge.** Ama köşeler yumuşak ve gölgenin altında hafif bir yayılma var, sert pixel-art değil.

```css
.btn {
  --btn-bg: var(--paper-50);
  --btn-fg: var(--ink-900);
  font: 600 16px/1 var(--f-ui);
  letter-spacing: .02em;
  color: var(--btn-fg);
  background:
    linear-gradient(180deg, rgba(255,255,255,.55), rgba(255,255,255,0) 55%),
    var(--btn-bg);
  border: 2px solid var(--ink-900);
  border-radius: 12px;
  padding: 14px 22px;
  box-shadow:
    4px 4px 0 0 var(--shadow-ink),      /* retro ofset gölge */
    6px 8px 14px 0 var(--shadow-soft),  /* hafif yumuşak yayılma */
    inset 0 -3px 0 rgba(43,30,20,.10);  /* alt kenar kalınlığı */
  transform: translate(0,0);
  transition: transform .09s ease-out, box-shadow .09s ease-out, background-color .2s;
  cursor: pointer;
}
.btn:hover   { transform: translate(-1px,-1px);
               box-shadow: 5px 5px 0 0 var(--shadow-ink), 8px 10px 18px 0 var(--shadow-soft), inset 0 -3px 0 rgba(43,30,20,.10); }
.btn:active  { transform: translate(4px,4px);   /* fiziksel olarak "basılır" */
               box-shadow: 0 0 0 0 var(--shadow-ink), 1px 2px 4px 0 var(--shadow-soft), inset 0 2px 0 rgba(43,30,20,.15); }
.btn:focus-visible { outline: 2px dashed var(--teal-ink); outline-offset: 4px; }

.btn--primary { --btn-bg: var(--rust); --btn-fg: var(--paper-50); }
.btn--ghost   { --btn-bg: transparent; box-shadow: none; border-style: dashed; }
.btn[disabled]{ --btn-bg: var(--paper-300); --btn-fg: var(--ink-500); box-shadow: 2px 2px 0 0 var(--shadow-soft); cursor: not-allowed; }
```

**Varyantlar:**
- **Damga butonu** (`GÜVENLİ / ŞÜPHELİ`): `rotate(-3deg)`, 3px çift kenar (`outline: 2px solid; outline-offset: 3px`), Jacquarda Bastarda 9, mürekkep dokusu (aşağıda).
- **Döner düğme / Fader** (ayarlar): Kağıt rengi silindir, 2px kenar, üstte tek çentik çizgisi. Değer CAM bir mini ekranda görünür.
- **Toggle:** Eski elektrik şalteri. Ray kağıt, topuz rust. Aynı ofset gölge.

### Kartlar
```css
.card {
  background: var(--paper-200);
  border: 2px solid var(--ink-900);
  border-radius: 14px;
  box-shadow: 6px 6px 0 0 var(--shadow-ink), 10px 14px 28px 0 var(--shadow-soft);
  padding: 24px;
}
.card--inset { box-shadow: inset 3px 3px 0 rgba(43,30,20,.12); border-width: 1.5px; }
```

### Input
Kağıt zemin `--paper-50`, 2px kenar, **içe** gölge (`inset 2px 2px 0 rgba(43,30,20,.12)`). Focus olunca kenar `--rust` olur ve dışa 3px ofset gölge çıkar.

---

## 5. Kağıt Dokusu (çok hafif)

```css
body {
  background-color: var(--paper-100);
  background-image:
    radial-gradient(rgba(43,30,20,.045) 1px, transparent 1px),         /* baskı noktası */
    radial-gradient(120% 80% at 50% 0%, rgba(255,255,255,.5), transparent 60%), /* ışık */
    radial-gradient(140% 100% at 50% 120%, rgba(122,98,73,.18), transparent 60%);/* kenar kararması */
  background-size: 3px 3px, 100% 100%, 100% 100%;
  color: var(--ink-900);
}
```
- Opsiyonel SVG `feTurbulence` grain (opaklık **en fazla %6**).
- Bölücüler: Düz çizgi değil, `border-top: 2px dashed var(--paper-400)` ya da ortada küçük bir ❦ süsü.

---

## 6. Modern Ekran (CAM katmanı) — premium kısım

Sonuç ekranları, grafikler, skorlar, terminal çıktısı. **Apple / Teenage Engineering / Nothing** sadeliği.

```css
.device {                          /* cihaz gövdesi: kağıt dünyasına oturan kasa */
  background: linear-gradient(180deg, #2A2F35, #1A1E22);
  border-radius: 22px;
  padding: 14px;
  box-shadow:
    0 0 0 1px rgba(0,0,0,.6),
    0 1px 0 0 rgba(255,255,255,.08) inset,
    0 24px 48px -12px rgba(43,30,20,.45),   /* kağıda düşen sıcak gölge */
    0 8px 16px -8px rgba(43,30,20,.35);
}
.screen {
  background:
    radial-gradient(120% 90% at 50% 0%, rgba(255,181,71,.06), transparent 60%),
    var(--glass-bg);
  border: 1px solid var(--glass-line);
  border-radius: 12px;
  color: var(--glass-text);
  font: 400 14px/1.5 var(--f-screen);
  padding: 20px;
  box-shadow:
    inset 0 1px 0 rgba(255,255,255,.04),
    inset 0 0 40px rgba(0,0,0,.5);         /* derinlik */
  position: relative; overflow: hidden;
}
.screen::after {                           /* camın üstündeki tek yumuşak yansıma */
  content:""; position:absolute; inset:0;
  background: linear-gradient(155deg, rgba(255,255,255,.05) 0%, transparent 35%);
  pointer-events:none;
}
.screen .metric { font: 600 40px/1 var(--f-mono); letter-spacing: -.02em; }
.screen .metric--hot { color: var(--glow-amber); text-shadow: 0 0 18px rgba(255,181,71,.35); }
.screen .row { border-top: 1px solid var(--glass-line); padding: 10px 0; }
```

**Ekran kuralları:**
- Outline her zaman **1px** ve yarı saydam. Kalın kenar yok.
- Gölge geniş ve hafif. Glow **sadece** tek vurgu rakamında.
- CRT scanline efekti **yok**. Bu retro değil, modern bir ekran. (İsteğe bağlı: açılışta 200ms "power-on" fade.)
- Grafik çizgileri 1.5px, uçları yuvarlak. Grid çizgileri `--glass-line`.
- Kart içi boşluk 20–24px. Sayılar `tabular-nums`.

---

## 7. Cihaz İllüstrasyonları (Gamepad / Klavye / Mouse)

- **Stil:** Line-art SVG. `stroke-width: 1.25` (24px ikonda 1.5), `stroke-linecap/linejoin: round`, dolgu yok ya da `--glass-bg-2`.
- **Renk:** CAM üstünde `--glass-dim`, aktif tuş `--glow-amber` dolgu + 8px blur glow. KAĞIT üstünde `--ink-900` 1.25px. Kağıtta bile ince kalır, kontrastın kendisi premium hissi verir.
- **Gamepad:** Modern asimetrik (Xbox/DualSense oranları, marka logosu YOK). Tuş basıldığında 120ms amber nabız.
- **Klavye:** Low-profile, 75% düzen. Tuşlar 1px outline, 6px köşe. Kısayol göstergelerinde `<kbd>` aynı stili kullanır:
```css
kbd {
  font: 500 12px/1 var(--f-mono);
  color: var(--glass-text);
  background: linear-gradient(180deg, #23282E, #181C20);
  border: 1px solid var(--glass-line-hi);
  border-bottom-width: 2px;
  border-radius: 6px;
  padding: 4px 7px;
  box-shadow: 0 1px 0 rgba(255,255,255,.06) inset, 0 2px 6px rgba(0,0,0,.3);
}
```
- **Mouse:** Tek parça, ortada scroll çizgisi. Tıklanan taraf amber yanar.
- **İkon seti:** Lucide veya Phosphor (Thin/Light), stroke'u 1.25'e ayarla. Kağıt tarafında aynı ikonları kullanabilirsin, ama 1.75 stroke ile.

---

## 8. Boşluk, Köşe, Gölge Tokenları

```css
:root {
  --s-1: 4px; --s-2: 8px; --s-3: 12px; --s-4: 16px; --s-5: 24px; --s-6: 32px; --s-7: 48px; --s-8: 72px;
  --r-sm: 8px; --r-md: 12px; --r-lg: 14px; --r-device: 22px;
  --sh-retro-sm: 2px 2px 0 0 var(--shadow-ink);
  --sh-retro:    4px 4px 0 0 var(--shadow-ink), 6px 8px 14px 0 var(--shadow-soft);
  --sh-retro-lg: 6px 6px 0 0 var(--shadow-ink), 10px 14px 28px 0 var(--shadow-soft);
  --sh-glass:    0 24px 48px -12px rgba(43,30,20,.45), 0 8px 16px -8px rgba(43,30,20,.35);
}
```
Grid: 8px tabanlı. Ana içerik en fazla 1120px. Cihaz/ekran bloğu sayfanın "kahramanı"dır, her araçta ekranın üst yarısında yer alır.

---

## 9. Hareket ve Ses

| Olay | Hareket |
|---|---|
| Buton basma | 90ms translate, `ease-out`. Geri dönüşte hafif `cubic-bezier(.3,1.6,.5,1)` yaylanma |
| Kart giriş | 240ms: 8px aşağıdan + opaklık. Sırayla, 40ms arayla |
| Damga | 180ms: `scale(1.4)` → `scale(1)` + `rotate(-3deg)`. Ardından 1 kare mürekkep sıçraması |
| Ekran açılışı | 200ms parlaklık 0 → 1, metric sayıları "sayaç gibi" artar (600ms) |
| Çark / slot | Fiziksel yavaşlama (ease-out 2.4s). Son tıkta 40ms sarsıntı |

- `prefers-reduced-motion` açıkken tüm translate ve rotate kapanır, sadece opaklık kalır.
- **Ses (opsiyonel, varsayılan kapalı):** Analog buton → kâğıt/daktilo "tık". Ekran → çok kısa, yumuşak 8-bit "blip". Asla ikisini birden çalma.

---

## 10. Erişilebilirlik

- `--ink-900` / `--paper-100` kontrastı ≈ 14:1 ✅. `--ink-500` sadece 16px üstü ve ikincil metinlerde.
- `--paper-50` üstünde `--rust`: Büyük metin ve buton için yeterli (≈ 4.6:1), küçük metinde kullanma.
- Ekran `--glass-text` / `--glass-bg` ≈ 15:1 ✅.
- Focus her zaman görünür: kağıtta **kesikli teal outline**, camda `0 0 0 2px var(--glow-amber)`.
- Piksel fontlar dekoratif. Damga gibi önemli bilgileri ayrıca düz metinle (`aria-label`) de ver.

---

## 11. Yap / Yapma

✅ **Yap**
- Bir sayfada tek bir CAM kahramanı ve onu çevreleyen KAĞIT içerik
- Sepya + tek vurgu (rust). Ekranda tek glow (amber)
- Gölgeler kahverengi tonlu, siyah değil
- Analog öğelerde kalın ve dokunsal kenar, cihazlarda ince ve hassas kenar

❌ **Yapma**
- Ekrana piksel font, scanline ya da CRT bükülmesi koymak (ekran **modern**)
- Kağıda glassmorphism, neon ya da 1px gri kenar koymak
- Saf siyah `#000` ya da saf beyaz `#FFF`
- Gökkuşağı vurgular, 3'ten fazla font ağırlığı
- Sert 0px köşeli, tam pixel-art butonlar (biz "yumuşak retro"yuz)

---

## 12. Tema Sistemi: 4 tema + sinematik geçiş

### 12.1 Temalar
Her temada aynı değişken isimleri bulunur, sadece değerler değişir. Bileşenler **asla** sabit renk kullanmaz, her zaman `var(--...)` kullanır.

| Tema | `data-theme` | İkon (8-bit) | Ruh | Zemin / Kart / Kenar / Vurgu |
|---|---|---|---|---|
| **Sepya** (varsayılan) | `sepia` | ⏳ Kum saati | Eski oyun kılavuzu, antika | `#F4EAD5` / `#EADCC0` / `#2B1E14` / rust `#B5542D` |
| **Aydınlık** | `light` | ☀️ Güneş | Temiz, gün ışığı, kâğıt beyazı | `#F6F4EF` / `#FFFFFF` / `#1D1A17` / domates `#E4572E` |
| **Karanlık** | `dark` | 🌙 Hilal ay | Kontrastlı koyu siyah, yumuşak ay ışığı vurgular | `#08090B` / `#111317` / krem `#CFC9BC` / ay mavisi `#B8C4F0` |
| **LARP** | `larp` | 💀 Kuru kafa | Meme, "bro is larping", gotik + eskitilmiş altın | `#16060A` / `#240A0F` / bronz `#8C6E3C` / antik altın `#B8955A` |

```css
:root, [data-theme="sepia"] {
  --bg:#F4EAD5; --card:#EADCC0; --field:#FBF5E9; --line:#2B1E14; --text:#2B1E14;
  --soft:#4A3727; --muted:#7A6249; --accent:#B5542D; --on-accent:#FBF5E9; --link:#2F5E5C;
  --sh:rgba(43,30,20,.85); --sh-soft:rgba(43,30,20,.18); --dash:#C4A77B; --dot:rgba(43,30,20,.045);
  --ok:#6B7A3A; --warn:#C9972E; --bad:#8A2A22; --glow:#FFB547;
}
[data-theme="light"] {
  --bg:#F6F4EF; --card:#FFFFFF; --field:#FBFAF7; --line:#1D1A17; --text:#1D1A17;
  --soft:#3A342E; --muted:#6E675F; --accent:#E4572E; --on-accent:#FFFFFF; --link:#1F5FAD;
  --sh:rgba(29,26,23,.9); --sh-soft:rgba(29,26,23,.12); --dash:#CFC8BC; --dot:rgba(29,26,23,.035);
  --ok:#3F7D3A; --warn:#B9861A; --bad:#B3261E; --glow:#FFB547;
}
[data-theme="dark"] {
  --bg:#08090B; --card:#111317; --field:#16191E; --line:#CFC9BC; --text:#F4F1EA;
  --soft:#D6D1C6; --muted:#8F949C; --accent:#B8C4F0; --on-accent:#08090B; --link:#A9C7F5;
  --sh:#262A31; --sh-soft:rgba(0,0,0,.6); --dash:#2A2E36; --dot:rgba(255,255,255,.025);
  --ok:#A8D5A2; --warn:#E8CF9A; --bad:#F2A7A0; --glow:#C9D4FF;
}
[data-theme="larp"] {
  --bg:#16060A; --card:#240A0F; --field:#2C0D13; --line:#8C6E3C; --text:#EADBC2;
  --soft:#D9C6A6; --muted:#A88E7C; --accent:#B8955A; --on-accent:#16060A; --link:#C9A96A;
  --sh:rgba(0,0,0,.85); --sh-soft:rgba(0,0,0,.4); --dash:#4A1A21; --dot:rgba(184,149,90,.04);
  --ok:#B7C27A; --warn:#C9A25E; --bad:#E0605A; --glow:#C9A25E;
}
```
**CAM ekran her temada koyu kalır.** Sadece `--glow` değişir (LARP'ta altın).

**Karanlık tema notu:** Zemin neredeyse saf siyah, metin `#F4F1EA` (≈18:1 kontrast). Vurgular **pastel ve yumuşaktır** (ay mavisi, soluk yeşil, soluk mercan), asla neon değil. Kenarlar krem rengindedir. Retro ofset gölge siyah zeminde görünmeyeceği için **koyu gri (`#262A31`) düz bir blok** olarak çizilir.

**LARP tema kuralları (meme katmanı):**
- Kenarlar **bronz** (`#8C6E3C`), vurgular **eskitilmiş antik altın** (`#B8955A`). Parlak sarı altın yok, bordoyla kavga etmez. Butonlar bordo zemin, altın kenar ve siyah ofset gölge.
- Metinler meme diline döner: `"Likely scam"` → `"bro is larping 💀"`, `"Verify first"` → `"lowkey sus 🤨"`, `"Looks legit"` → `"valid fr 🗿"`.
- Arka planda %4 opaklıkta tekrar eden küçük kuru kafa deseni olabilir. Asla okunabilirliği bozmamalı.
- Meme metinleri sadece **süs** olarak kullanılır. Gerçek uyarı metni ve `aria-label` her zaman düz ve ciddi kalır.

### 12.2 8-bit tema ikonları
- **16×16 piksel ızgara**, SVG `<rect>` ile çizilir ve `shape-rendering="crispEdges"` kullanılır.
- **Büyük piksel gölge:** Aynı şekil, 1 piksel sağa ve 1 piksel aşağı kaydırılmış koyu renkli bir kopya olarak arkaya konur. 160px boyutta bu 10px'lik sert bir gölge eder.
- Her ikonda 3 ton bulunur: ana renk `#`, parlak kenar `+`, koyu detay `x` (ay kraterleri, güneş ışınları, kum saati ahşabı, kafatası göz çukurları).

| İkon | Ana renk | Parlak | Koyu |
|---|---|---|---|
| Ay | `#E9E4D0` | `#FFFFFF` | `#9A9385` |
| Güneş | `#FFC23A` | `#FFE89A` | `#E0761F` |
| Kum saati | `#D9C39A` (cam) | `#E8B44A` (kum) | `#6B4423` (ahşap) |
| Kuru kafa | `#F2E6CF` | `#FFFFFF` | `#3B0A0F` + antik altın parıltı `#B8955A` |

Aynı ikonlar küçük hâlleriyle (20px) tema butonlarının içinde de kullanılır.

### 12.3 Geçiş koreografisi (= cooldown)
Tema butonuna basıldığında:

```
t=0ms      Tüm tema butonları kilitlenir (disabled + aria-busy). Ortadaki overlay açılır.
0→400ms    8-bit ikon ekranın ortasında belirir: opacity 0→1, scale .85→1, translateY 8px→0
350ms      <html data-theme> değişir + .theming sınıfı eklenir:
           renkler 1000ms boyunca yavaşça "akarak" geçer (background-color, color,
           border-color, box-shadow, fill)
400→1200ms İkon havada asılı durur (2px yukarı-aşağı süzülme)
1200→1600ms İkon kaybolur: opacity 1→0, scale 1→1.04
1600ms     .theming kaldırılır, butonlar açılır.  ANİMASYON SÜRESİ = COOLDOWN = 1600ms
```
- Overlay `pointer-events: none` olur, sayfanın geri kalanı kullanılabilir kalır. Sadece tema butonları kilitlenir.
- Aynı temaya tekrar basılırsa hiçbir şey olmaz (animasyon yok, kilit yok).
- `prefers-reduced-motion` açıkken: sadece fade olur, toplam 400ms. Cooldown da 400ms.
- Seçim `localStorage`'a kaydedilir. Sayfa ilk açılışta animasyon **oynatmaz**.
- Geçiş CSS'i (sadece geçiş sırasında devrede olur, normal hover/press hızını bozmaz):
```css
html.theming *, html.theming *::before, html.theming *::after {
  transition: background-color 1000ms ease, color 1000ms ease, border-color 1000ms ease,
              box-shadow 1000ms ease, fill 1000ms ease, outline-color 1000ms ease !important;
}
.theme-overlay { position:fixed; inset:0; display:grid; place-items:center; pointer-events:none; z-index:999; }
.theme-overlay svg { width:168px; height:168px; opacity:0; image-rendering:pixelated; }
.theme-overlay.show svg { animation: themeIcon 1600ms cubic-bezier(.2,.7,.2,1) forwards; }
@keyframes themeIcon {
  0%   { opacity:0; transform: translateY(8px) scale(.85); }
  25%  { opacity:1; transform: translateY(0) scale(1); }
  50%  { transform: translateY(-2px) scale(1); }
  75%  { opacity:1; transform: translateY(0) scale(1); }
  100% { opacity:0; transform: translateY(0) scale(1.04); }
}
```

### 12.4 Tema seçici bileşeni
4 küçük kare analog buton yan yana durur (44×44, 10px köşe, retro gölge). İçlerinde 20px'lik 8-bit ikon bulunur.
- Aktif tema: butona basılı hâlde kalır (`translate(3px,3px)`, gölge yok), zemin `--accent` olur.
- Kilitliyken: `opacity:.55`, `cursor: wait`.
- Her butonda `aria-label="Theme: Dark"` gibi bir etiket ve `aria-pressed` durumu bulunur.

---

## 13. Hızlı Şablon (her yeni araç için)

```
┌──────────────────────────────────────────────┐
│  [Jacquard logo]  ANALOG LAB      [araçlar ▾]│  ← kağıt header, alt kenar dashed
├──────────────────────────────────────────────┤
│  H1 (Jacquard)  "Bu key isteği gerçek mi?"    │
│  Açıklama (Pixelify, drop-cap)               │
│  ┌─────────── kağıt kart ───────────┐         │
│  │ textarea / inputlar              │         │
│  │ [ ANALİZ ET ]  ← primary analog  │         │
│  └──────────────────────────────────┘         │
│  ╔═════════ CİHAZ ═════════════════╗          │
│  ║ ┌──── CAM EKRAN ──────────────┐ ║          │
│  ║ │ 87  güven skoru (amber)     │ ║          │
│  ║ │ ─ satır ─ satır ─ satır ─   │ ║          │
│  ║ └─────────────────────────────┘ ║          │
│  ╚═════════════════════════════════╝          │
│       [ DAMGA: ŞÜPHELİ ]  ← döndürülmüş       │
│  Diğer araçlar: kartlar (retro gölge)         │
└──────────────────────────────────────────────┘
```

---

## 14. Basic görünüm (Ties Tweaker'da varsayılan)
Kodu `ui/css/modern.css`. **Basic** modern görünümdür (koyu, açık), **Arcade** retro temalardır (sepya, aydınlık, karanlık, LARP, büyücü).
- **İmza, kare cetveli:** bir saniyelik oyun, yan yana ince çizgilerdir. Göstergeler, kaydırıcılar, ilerleme çubukları, FPS grafiği, renk seçenekleri ve logo hep bu çizgilerden yapılır. Yeni bir ölçer gerekirse yuvarlak kadran değil, cetvel çiz (`AL.meter`).
- **Zemin** tam siyah `#000` (istersen kömür). Kutu yerine 1px ince çizgi. Parlama, geçişli düğme, hap şekli ve kart yığını yok.
- **Renk** sadece canlı değeri ve açık olanı gösterir. Ana düğme beyazdır (açık modda siyah).
- **Font** Archivo. Başlık ve rakamlar geniş (%125).
- **Anahtar** dikdörtgendir, köşesi köşe ayarını izler. `:is()` içine `::after` yazma, tarayıcı o kuralı atlar.
- **İkonlar** düz çizgili, her birinde tek dolu parça var (`.k`).
- Menü solda (geniş ya da dar) veya üstte. Dar pencerede kendiliğinden üste geçer.
- Tema, tıklanan noktadan daire şeklinde yayılarak değişir. Animasyon süresi bekleme süresidir. Arcade'de piksel ikon da çıkar.

### Logo
Cetvel çizgilerinden bir papyon, düğümü yanan ibre. Çizimi `ui/js/mark.js`, exe ikonu `app/icons/make_icon.py`: ikisi aynı kalmalı.
- Basic'te renk hep resmî: siyah, beyaz, mavi `#4C82FF`. Vurgu rengi değişse de değişmez.
- Arcade'de piksel papyon olur ve temanın renklerini alır. Büyücüde üstüne şapka gelir.
- Görev çubuğu ve tepsi simgesi temayla birlikte değişir. Exe dosyasının simgesi resmî renkte kalır.

### Büyücü teması
Koyu mor zemin, lavanta çizgi, sarı vurgu, beyaz yazı. Arkada seyrek piksel yıldızlar, yazıların arkasında yıldız olmaz.

### Başlık çubuğu, konsol, overlay, oynatıcı
- **Başlık çubuğu** bizim (`ui/js/tbar.js`): Basic'te 1px çizgi ve düz ikonlar, Arcade'de gölgeli küçük butonlar. Ortası boş kalır, pencere oradan tutulur.
- **Konsol** (`ui/console.html`) 1600×900 sahne olarak çizilir, ekrana göre büyütülür. Seçili olan her zaman 2.5px çerçeveyle belli olur. Her şeye ok tuşu ve gamepad ile ulaşılmalı (`data-f`).
- **Açılış** (`ui/js/intro.js`): Basic'te cetvel çizgileri papyona toplanır, Arcade'de piksel logo düşer. Atlanabilir, "hareketi azalt" açıksa oynamaz.
- **Overlay** soldan gelen tek panel. Oyunun geri kalanı görünür kalır.
- **Oynatıcı** (`ui/js/music.js`) her yerde aynıdır: üstte seçili kaynak, altında çalan her yer için bir satır (ad, başlık, duraklat, ses).
- **Kısayol cevabı** köşede 2,4 saniye duran tek satırdır, tıklamayı engellemez.
- **Seans Fişi** (`ui/js/receipt.js`, `ui/css/receipt.css`): Arcade'de tırtıklı kenarlı yazar kasa kâğıdı, satır satır basılır; FPS çizgileri barkod gibi durur. Basic'te ince çerçeveli siyah şerit, FPS cetvelle çizilir. Ekrandaki fiş ve PNG aynı satır listesinden çıkar, birini değiştirince diğerine de bak.
- **Yan oynatıcı** (`ui/js/side.js`, `ui/css/side.css`): sağdan kayar, geniş pencerede sayfa daralır. Kapak net durur, sadece düğmelere bakan alt kenarı bulanıklaşıp zemine karışır. Sığmayan başlık gidip gelir (`AL.run`), devamı olan uçta yumuşak gölge olur; hareket azaltma açıksa durur.
- **Tanıtım ve öneri kartı** (`ui/js/welcome.js`): tanıtım gerçek düğmeleri ışıklandırır, adımlar cetvel çizgisidir. Öneri kartı sağ altta tek başına durur, bir kez sorar.
- **Rakam yazı tipi:** Pixelify'da 5, 7 ve S birbirine benziyor. Rakamın önemli olduğu yerde Arcade'de `--f-label` (Silkscreen) kullan, Türkçe harfler için hep büyük harfle.

### Logolar ve sesler
- Servisler kendi renginde bir karo içinde kendi logosuyla durur (`AL.logo(ad)`), logosu olmayan baş harfiyle. Karonun rengi temaya göre değişmez, köşesi değişir. Spotify tek başına üst satırda.
- Masaüstü sesleri kısa ve kısık: basma 1 nota, aç/kapat 2 nota (yukarı/aşağı), menü 2 nota, üstüne gelme çok hafif tek tık. Fare durup sayfa kayıyorsa ses çıkmaz. Tanıtım her adımda bir basamak tırmanır.
