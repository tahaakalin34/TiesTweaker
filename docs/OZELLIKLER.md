# Özellik listesi

Biten ve sırada olan her şey. İşaretsiz satırlar henüz yok, birini yapmak istersen [CONTRIBUTING.md](../CONTRIBUTING.md) dosyasına bak.

### Check-up
- [x] Ekran Hz'i, RAM hızı ve modülleri, ekran kartı ve sürücü tarihi
- [x] Güç planı, işlemci sınırı, şarj/pil, disk doluluğu
- [x] Oyun Modu, HAGS, pencereli oyun optimizasyonu, bellek bütünlüğü
- [x] Arka planda kayıt alan ve overlay basan programlar
- [x] Resizable BAR, monitörün hangi karta bağlı olduğu (MUX ya da yanlış takılmış kablo), fare takılması düzeltmesi, G-SYNC ve değişken yenileme hızı
- [x] Sıcaklık uyarısı: ekran kartı oyunda sınırın üstünde kalırsa haber verir. İşlemcinin sıcaklığını Windows vermediği için o izlenmez

### FPS Booster / Tweaker
- [x] Yeşil raf: Oyun Modu, Game Bar kaydı, güç planı, fare hızlandırma, Shift uyarısı, kol tuşu, reklamlar
- [x] Oyuna özel: güçlü ekran kartı, pencereli oyun, tam ekran optimizasyonu, ölçekleme
- [x] İnce güç ayarı: fişteyken USB, PCIe ve çekirdek uykusu kapalı
- [x] Serin mod (laptop): işlemcinin en yüksek hızı, genel ya da oyun başına
- [x] Oyun başına NVIDIA ayarları: FPS sınırı, güç yönetimi, dikey eşitleme, kare kuyruğu, doku filtreleme
- [x] Açılış Programları sayfası: hepsi tek tek, hiçbiri silinmeden
- [ ] Yeşil raf devamı: ekran Hz'i
- [x] Sarı raf: HAGS, pencereli oyun optimizasyonu, değişken yenileme hızı
- [ ] Gölgelendirici önbelleği temizliği
- [x] Kırmızı raf (mühürlü): bellek bütünlüğü, network throttling, MPO, zamanlayıcı, oyun başına çekirdek seçimi
- [x] Önce test et: riskli ayar oyunda kapalıyken ve açıkken ölçülür, sonuca göre önerilir, açmadan önce "Emin misin?" sorulur. Yeniden başlatma isteyen test, dönünce kaldığı yerden devam eder
- [x] Otomatik kurulum: üç soru, sonra değişecek ayarların listesi. Onaysız bir şey değişmez, riskli ayarlar listeye girmez
- [x] Oyun başına profil: oyun açılınca devreye girer, kapanınca geri alır
- [ ] Windows sadeleştirme: reklamlar, öneriler, gereksiz uygulamalar (FPS vaadi olmadan)

### Donanım ve sürücüler
- [x] İşlemci ve ekran kartının tam modeline göre öneriler, tek tek ya da toplu uygulama
- [x] NVIDIA: yeni sürücüyü bulma, indirme, imza kontrolü, kurulumu açma
- [x] AMD: resmi yükleyiciyi indirme (kartı kendisi tanır). Gerçek AMD kartta denenmedi
- [ ] Intel: şimdilik üreticinin sayfasını açar

### Kanıt Makinesi
- [x] Ortalama FPS, 1% low, kare süresi grafiği, önce/sonra karşılaştırması
- [x] İŞE YARADI / FARK YOK / KÖTÜLEŞTİ / KARARSIZ damgaları
- [x] Klip kaydının kaç FPS yediği (Klipler > Kaç FPS yiyor?)
- [ ] Kaydedici vergisi: Medal, OBS, ShadowPlay kaç FPS yiyor?

### Akıllı RAM
- [x] RAM'i kim yiyor
- [x] Seçilenleri kapatma, oyun açılınca kapanacaklar listesi, oyundan sonra geri açma
- [x] Deneysel zorla boşaltma: etkisini öncesi ve sonrasıyla gösterir

### Lag Azaltıcı
- [x] Ping, jitter, paket kaybı, yük altında ping (bufferbloat), sunucu bölgeleri
- [x] İndirme ve yükleme hızı (en çok 100 MB). Basılan düğmenin altındaki ince çizgi ölçümün neresinde olduğunu gösterir
- [x] Wi-Fi/kablo kontrolü, arka planda interneti kullananı bulma, sabit Wi-Fi
- [ ] DNS karşılaştırma

### Konsol modu
- [x] Tam ekran, gamepad ve klavye, açılış animasyonu ve sesler, 7 görünüm
- [x] Oyunları doğrudan başlatma, oyun kapanınca geri dönme
- [x] Müzik, uygulama ekleme, tarayıcı ve hızlı ayarlar

### Overlay
- [x] Oyun üstünde panel: müzik, program başına ses, RAM, sabitlenen uygulamalar
- [x] Spotify, YouTube, Kick, Twitch ve web, panelin içinde açılır; sayfa temanın renklerini giyer. Arama, sadece video, geri, küçük pencere ("Oyunda izle") ve tarayıcıda açma üst çubukta
- [x] Köşe göstergesi: ping, RAM, şarkı, saat. FPS yok
- [x] Çerçevesiz tam ekran: ilk açılışta sorar, oyun başına değişir. Hile korumalı oyunlara dokunmaz

### Müzik ve video
- [x] Yan oynatıcı: sağdan kayarak gelir, sayfayı kapatmaz. Kapak, kayan şarkı adı, kaynak başına ses
- [x] Uygulamada açılan YouTube, Twitch ve Kick videosu yan oynatıcıda izlenir; tam ekran ya da ayrı pencere olur
- [x] "Uygulamaya al": başka tarayıcıda çalan video, adresi adres çubuğundan okunarak içeri alınır. Sekme o pencerede önde olmalı; okunamazsa YouTube'da adıyla aranır, Twitch ve Kick'te kanal adı denenir
- [x] PC'de çalan her şey, hesaba girmeden (Windows'un "şu an çalıyor" bilgisi)
- [x] Ties Tarayıcı'daki her sekme ayrı kaynak: YouTube, Twitch, Kick ve müzik ayrı durur, ayrı sesi vardır
- [x] Oyunun içinde de çalışan, değiştirilebilir kısayollar
- [x] Son çalan şarkı: hiçbir şey açık değilken de görünür, çal deyince servisin sekmesinde çal düğmesine basılır. Şarkı adı ve kapağı sadece bu bilgisayarda durur
- [x] "Tarayıcında aç": en son kullanılan açık tarayıcı, sekme zaten açıksa o sekme, hiçbiri açık değilse varsayılan tarayıcı
- [x] Sıra: Spotify, diğer müzik oynatıcıları, YouTube, canlı yayın (Kick, Twitch). Hepsi kendi logosuyla (Simple Icons, CC0)
- [x] Küçük pencere: yayın oyunun üstünde durur, klavyeyi oyundan almaz. Köşe ve boy seçilir, çubuğu sadece fare üstündeyken görünür. Tam ekranı tek başına kaplayan oyunların üstünde görünmez

### Ties Tarayıcı
- [x] uBlock Origin Lite ile reklam engelleme, sekmeler, Google ve Spotify girişi
- [x] Spotify ayrı profilde ve engelleyicisiz açılır
- [x] Oturumlar: tanıtımdan sonra bir kez izin ister. Firefox ve akrabalarından sadece bu sitelerin çerezleri kopyalanır. Edge, Chrome gibi oturumlarını kilitleyen tarayıcılarda kilide dokunulmaz: siteyi o tarayıcının kendisi, açık hesapla, overlay'in çerçevesinde gösterir
- [x] Spotify panelin içinde kendi görünümümüzle: çalan şarkı, çalma listeleri, şarkılar, arama. Seçilen tarayıcı Spotify sayfasını görünmeden çalıştırır; pencere ya da sekme çıkmaz. Yan oynatıcıda ve konsolda da aynı
- [x] Spotify kartında karışık çalma, tekrar (kapalı, liste, tek şarkı) ve Spotify'ın kendi sesi; kapağın renkleri panele çerçevesiz yayılır
- [x] Spotify listeleri son hâliyle anında gelir, sayfa arkada hazırlanır; sessiz kalan YouTube, Kick ve Twitch sayfası 10 dakika hazır bekler
- [x] Discord overlay'de: kullanıcının kendi Discord penceresi çerçeveye gelir, kapatınca yerine döner

### Klipler
- [x] Kısayolla son 15-120 saniye (Ctrl+Alt+F9). Görüntü Windows'un pencere yakalamasıyla alınır, ekran kartının kodlayıcısı sıkıştırır, oyuna kod girmez
- [x] Oynatma, kesme, adlandırma, dosyayı kopyalama, çöp kutusuna atma. Kayıtlar Videolar\Ties Klipler klasöründe
- [ ] Gerçek oyunda, HDR'de ve tek başına tam ekranda deneme

### Ses profilleri
- [x] Oyun açılınca programların sesi seçilen düzeye geçer, kapanınca döner. Elle değiştirilene dokunmaz. Genel ya da oyun başına

### Temalar ve topluluk
- [x] Tema atölyesi: 6 renk, yapı, desen, ses, 16x16 simge. Uygulamanın kendisi canlı önizleme, okunmayan yazı kendiliğinden düzelir
- [x] Kodla paylaşma
- [x] Menüde ayrı Topluluk sekmesi, içinde "Bizden" bölümünün 6 hazır teması var
- [x] Topluluk: paylaşma, beğenme, arama, bildirme, kendi temanı kaldırma. Hesap yok, rastgele anahtar var. Sunucu kodu `cloud/` klasöründe
- [x] Topluluk sunucusu yayında: `https://ties-tweaker.tiestools.workers.dev` ([cloud/README.md](../cloud/README.md))

### Geri dönme sebepleri
- [x] Rozetler: klip, oynama süresi, gün, farklı oyun, ölçüm, test, serin seans, tema, paylaşım, beğeni. Bronz, gümüş, altın
- [x] Seans Fişi: oyun kapanınca köşede çıkar (süre, FPS, takılma, ekran kartı sıcaklığı, en çok RAM ve işlemci yiyen), PNG olarak kaydedilir. FPS için bir kez izin verilir
- [x] Düşüş Alarmı: önceki en az 3 seansa ya da ölçüme göre belirgin yavaşlamayı ve arada ne değiştiğini gösterir
- [x] İkisi de kapalı gelir. Köşedeki kart bir kez sorar, "Hayır" denince Ayarlar'daki yerini söyler ve bir daha çıkmaz
- [x] İlk açılış tanıtımı (Ayarlar > Genel'den yeniden açılır)
- [x] Tanıtım, düğme ve üstüne gelme sesleri: her temanın kendi sesi, Ayarlar > Genel'den kapanır. "Sesleri yumuşat" açık gelir, konsol ve overlay sesleri kapalı gelir
- [x] Check-up uyarısı çarpıyla gizlenir, kötüleşirse kendiliğinden geri gelir
- [x] Oyun ekleme: ada göre arama (sadece gerçek programlar, kısayol değil) ya da dosyadan seçme
- [ ] Rig Karnesi (PNG), Efsane Avcısı

### Güvenlik
- [x] Tamirci Günlüğü, tek tek veya toplu geri alma, çökme sonrası kurtarma
- [x] Hesap yok, telemetri yok, reklam yok. Topluluğa sadece paylaştığın tema, takma ad ve beğeni gider

### Görünüm
- [x] Basic (koyu, açık, vurgu renkleri) ve Arcade (5 retro tema), yayılan geçiş
- [x] Oyunlarda kapak ve kompakt görünüm; logo ve görev çubuğu simgesi temaya uyar
- [x] Menü solda, solda dar ya da üstte. Aranabilir gelişmiş ayarlar
- [x] Temaya uyan başlık çubuğu
- [x] Altı dil: Türkçe, İngilizce, Almanca, İspanyolca, Fransızca, İtalyanca. Kendiliğinden Windows'un dili, Ayarlar > Genel ya da ilk tanıtımdan seçilir
- [ ] Çevirileri anadili o dil olan birinin okuması
- [ ] Portekizce (Brezilya), Rusça, Lehçe
