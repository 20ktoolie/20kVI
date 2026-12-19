# Linux-Vorteile von PengVIn, auf Windows übertragen

Stand: Branch `read-ahead`. Gebaut und mit Unit-Tests geprüft, im Spiel noch nicht getestet.

## Was PengVIn unter Linux nutzt

Ich habe PengVINs Code nach Linux-spezifischen Systemaufrufen durchsucht und jeden mit VODKA unter Windows verglichen.

| Linux-Funktion in PengVIn | Wofür | Unter Windows |
| --- | --- | --- |
| `posix_fadvise(WILLNEED)` | Streaming-Daten vor ihrer Zeit von der Platte lesen | **fehlte, jetzt neu: Read-ahead** |
| Gepatchter Mesa-AMD-Treiber | Der größte FPS-Vorteil | nicht übertragbar, nur AMD/Linux |
| `setpriority` (nice) für Worker und Haupt-Thread | Spiel-Threads vor anderen Programmen | VODKA hat schon eigene Thread-Prioritäten |
| Timer-Slack 50 µs, EEVDF-Zeitscheibe 0,5 ms | Threads wachen schneller auf | VODKA setzt die Timer-Auflösung schon auf 1 ms (`timeBeginPeriod`). Eine Zeitscheiben-Steuerung hat Windows nicht. Der nächste Ersatz, MMCSS, wird von VODKA bewusst vermieden |
| `userfaultfd`, `memfd` | Schreibzugriffe des Spiels auf Grafikspeicher verfolgen | VODKA nutzt dafür das Windows-eigene Write-Watch |
| `futex_waitv` | Auf mehrere Ereignisse zugleich warten | Windows kann das von Haus aus (`WaitForMultipleObjects`) |
| `malloc_trim` nach dem Shader-Kompilieren | Freien Speicher an das System zurückgeben | Den glibc-Effekt gibt es unter Windows nicht. Windows' Heap gibt große freie Blöcke selbst zurück |

Übertragbar und bisher fehlend war also vor allem der Read-ahead.

## Read-ahead

Unter Linux sagt PengVIn dem Kernel, sobald ein Streaming-Worker einen Auftrag beginnt: „Diese komprimierten Daten von ein paar Aufträgen weiter hinten brauche ich gleich.“ Der Kernel liest sie im Hintergrund in den Datei-Cache. Wenn ein Worker den Auftrag dann holt, kommen die Daten aus dem RAM statt von der SSD. Lesen und Entpacken überlappen sich.

Windows hat dafür keinen eigenen Hinweis. Die nächste Entsprechung ist `PrefetchVirtualMemory` auf einem gemappten Bereich der Datei. Windows liest die Seiten dann ohne Kopie in den Datei-Cache, und dort bleiben sie, auch wenn der Bereich wieder freigegeben ist. Die normalen Lesezugriffe der Worker finden sie dort.

So ist es gebaut:

- Startet ein Worker einen Auftrag, wird der vierte Auftrag dahinter vorausgelesen. Die drei davor starten auf deinem 6-Kerner ohnehin sofort auf den anderen Workern.
- Nur komprimierte Daten ab 4 KiB werden vorausgelesen, höchstens 8 MiB pro Auftrag.
- Das Vorauslesen läuft auf einem eigenen Thread mit niedriger Priorität und einer kurzen Warteschlange. Ist sie voll, wird der Hinweis verworfen. Ein Worker wartet also nie darauf.
- Die Datei bleibt offen, bis der Hinweis verarbeitet ist, über einen eigenen Referenzzähler wie bei den Leseaufträgen.

Einschalten:

- **F10 → Graphics → Detail → Read-ahead → on**, dann neu starten.
- Oder vor dem Start `LARP_READ_AHEAD=on`.

Sinnvoll zusammen mit **Load boost** und **Streaming lookahead**.

## Testen

1. Gleiche Strecke wie beim Streaming-Lookahead-Test, schnell fahren, einmal mit Read-ahead `off`, einmal `on`.
2. Achte darauf, wie schnell Straßen und Gebäude scharf werden.
3. Ladezeit vom Start bis ins Spiel stoppen, beide Male nach einem Neustart des PCs. Sonst liegen die Daten schon vom letzten Lauf im Cache.
4. Im Task-Manager die Datenträgeraktivität ansehen. Mit Read-ahead sollte sie in kürzeren, dichteren Blöcken kommen.

## Grenzen

- Liegt das Spiel auf einer schnellen NVMe-SSD und ist der Cache schon warm, ist der Gewinn klein. Am meisten hilft es bei kaltem Cache und auf SATA-SSDs oder Festplatten.
- Zusätzlicher RAM-Bedarf: Windows' Datei-Cache nutzt freien RAM, bei 32 GB unkritisch.
- Ob `PrefetchVirtualMemory` auf diesem Laufwerk so wirkt wie `fadvise` unter Linux, ist nicht gemessen.

## Cache-Auswirkung

Keine. Shader und Caches bleiben unverändert.
