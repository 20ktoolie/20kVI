# Texturladen und Streaming: Befund, Fixes, Test

Die Analyse stützt sich nur auf den Code. Gemessen ist nichts; die Zahlen im Spiel musst du selbst erheben.

## Befund

**Ladezeiten.** Texturen und andere Spieldaten kommen gepackt von der Platte (zlib und BCPack) und werden auf der CPU entpackt. Auf einer CPU mit 12 Threads und ohne E-Kerne, also deinem Ryzen 5 5600X, entpacken dabei nur **2 Threads**. Bei Andrang helfen 2 weitere mit niedriger Priorität.

Im Spiel ist das gewollt: Mehr Threads haben bei schneller Fahrt Ruckler verursacht (VODKA #1896). Auf Ladebildschirmen gibt es aber keine Frames, die ruckeln könnten. Dort bremst die Grenze nur.

**Lecks.** Ich habe die Speicherpools durchgesehen, die in VODKA-Fehlerberichten als „wachsend“ gemeldet wurden:

- Kopien von Spielspeicher (`Copies`)
- Textur-Heaps (`Streamed`)
- zurückbehaltene Mip-Stufen (`kept`)
- Alias-Pool
- Entpack-Zwischenspeicher

Alle haben Obergrenzen und werden jede Sekunde aufgeräumt. Leere Heaps gehen an den Treiber zurück, höchstens einer bleibt pro Pool als Reserve.

Ein echtes Leck habe ich im Code nicht gefunden. Was in den Berichten wie ein Leck aussieht, ist meist gehaltene Reserve: Freier Platz in Heaps wird erst bei Speicherdruck zusammengeschoben.

Ob es bei dir ein Leck gibt, kann nur ein Log aus einer langen Sitzung zeigen. Dafür gibt es jetzt das Werkzeug unten.

## Fix 1: Lade-Boost (`load_boost`)

Während das Spiel lädt, entpacken zusätzliche Threads mit. Bei dir sind es 6 mehr, also bis zu 10 von 12 Threads; 2 bleiben frei.

Als „lädt“ gilt: seit einer Viertelsekunde lief kein Spiel-Tick, etwa bei Spielstart, Spielstand laden oder Schnellreise. Sobald das Spiel wieder läuft, nehmen die zusätzlichen Threads keine neue Arbeit mehr an. Im Spiel ändert sich also nichts.

- **Einschalten:** F10 → Graphics → Detail → **Load boost → on**, dann neu starten. Oder vor dem Start `LARP_LOAD_BOOST=1` setzen.
- **Prüfen:** Im Log steht `dstorage: workers workers=2 ... burst=2 load=6`.
- **Ausnahme:** Mit `LARP_DSTORAGE_WORKERS` (feste Thread-Zahl) bleibt der Boost aus.

**Test:** Miss die Zeit vom Klick auf „Spiel laden“ bis zur Steuerung, je dreimal mit Boost aus und an. Beim ersten Start nach einem Update dauert es immer länger, weil Caches gefüllt werden, also vorher einmal warm laden.

## Fix 2: Log-Werkzeug gegen Lecks

`scripts/vram_growth.py` liest die Zeilen `card memory summary` aus dem Log; VODKA schreibt alle 30 Sekunden eine. Das Werkzeug zeigt für jede Sitzung von mindestens 20 Minuten, welcher Speicherpool stetig wächst:

```powershell
python -I -B scripts\vram_growth.py "<Pfad>\launcher.log"
```

Die Logs findest du im Launcher unter **Console → Open Logs Folder**.

So liest du die Ausgabe:

- **`no pool kept rising`:** kein Leck in dieser Sitzung.
- **Ein Pool unter `rising`:**
  - Fällt er wieder, wenn `pressure level` auf 3 oder 4 steigt, ist es Reserve.
  - Steigt er weiter, ohne je zu fallen, ist es ein Leck-Kandidat. Schick mir dann die Ausgabe, dann suche ich gezielt in genau diesem Pool.

## Cache-Auswirkung

Keine. Shader werden nicht neu übersetzt, und der Cache für entpackte Daten behält sein Format.
