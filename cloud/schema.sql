-- Ties Tweaker topluluk veritabanı (Cloudflare D1). Kişisel bilgi yok: "who" rastgele bir anahtarın özeti, "net" internet adresinin geri çevrilemeyen kısa özeti.
CREATE TABLE IF NOT EXISTS themes (
  id INTEGER PRIMARY KEY AUTOINCREMENT, who TEXT NOT NULL, nick TEXT NOT NULL, name TEXT NOT NULL, find TEXT NOT NULL,
  body TEXT NOT NULL, look TEXT NOT NULL UNIQUE, likes INTEGER NOT NULL DEFAULT 0, reports INTEGER NOT NULL DEFAULT 0, hidden INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS themes_top ON themes (hidden, likes DESC, id DESC);
CREATE INDEX IF NOT EXISTS themes_new ON themes (hidden, id DESC);
CREATE INDEX IF NOT EXISTS themes_who ON themes (who, id DESC);
CREATE TABLE IF NOT EXISTS likes (theme INTEGER NOT NULL, who TEXT NOT NULL, net TEXT NOT NULL, PRIMARY KEY (theme, who)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS likes_net ON likes (theme, net);
CREATE TABLE IF NOT EXISTS reports (theme INTEGER NOT NULL, who TEXT NOT NULL, net TEXT NOT NULL, PRIMARY KEY (theme, who)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS hits (k TEXT PRIMARY KEY, n INTEGER NOT NULL, until INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS hits_until ON hits (until);
