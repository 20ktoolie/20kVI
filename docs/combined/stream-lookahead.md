# Vorausschauendes Streaming: Spieltest

## Das Problem

Das Spiel lädt jede gestreamte Textur in 4 Detailstufen, je nach Entfernung zur Kamera. Die feinste Stufe fordert es erst an, wenn die Textur nah ist.

Beim schnellen Fahren bist du schon an der Straße, bevor ihre feinen Stufen von der Platte gelesen und entpackt sind. Dann siehst du die gröbste Stufe, und die Straße wirkt fast einfarbig.

## Der Fix

Der Runner liest einmal pro Frame die Kameraposition (dieselbe, die DLSS nutzt) und berechnet daraus deine Geschwindigkeit. Jede Textur wird dann so angefordert, als wärst du schon um die eingestellte Zeit weiter.

- Bei 180 km/h (50 m/s) und 1,5 s sind das 75 m Vorlauf. Die Straße wird also 75 m früher in voller Qualität angefordert.
- Stehen oder Gehen (unter 18 km/h) ändert nichts.
- Ein Kameraschnitt oder ein Ladebildschirm setzt die Geschwindigkeit auf 0 zurück.
- Der Vorlauf ist auf 120 m begrenzt.
- Wird der Grafikspeicher knapp, nimmt VODKAs eigene Drosselung wie bisher Details zurück.

## Einschalten

- Im Spiel: **F10 → Graphics → Detail → Streaming lookahead**, mit `1 s`, `1.5 s` oder `2 s`. Das wirkt sofort, ohne Neustart.
- Vor dem Start: `LARP_STREAM_LOOKAHEAD=1.5` setzen.

Zusammen mit dem **Load boost** sinnvoll: Der Lookahead fordert früher an, der Boost hilft nur auf Ladebildschirmen.

## Ist es aktiv?

Im Log steht beim ersten Frame `streaming lookahead: the camera is followed`.

Fehlt die Zeile, liest der Runner die Kamera nicht. Das passiert, wenn kein Upscaler über VODKA läuft, also ohne DLSS oder FSR. Dann bleibt alles wie vorher.

## Testen

1. Eine lange, gerade Straße oder Autobahn, schnelles Auto, gleiche Tageszeit.
2. Einmal mit `off`, einmal mit `1.5 s` dieselbe Strecke mit Vollgas fahren.
3. Achte auf die Straßentextur direkt vor dem Auto und am Bildrand. Wie oft ist sie einfarbig oder verwaschen, und wie schnell wird sie scharf?
4. Im F9-Overlay den Grafikspeicher beider Fahrten vergleichen. Während der Fahrt darf er etwas höher sein.

## Annahmen, die nur das Spiel bestätigen kann

- Ich gehe davon aus, dass die Entfernungen des Spiels in Metern sind. Wirkt der Vorlauf zu schwach oder zu stark, nimm eine andere Stufe.
- Die Kamera wird auf dem Thread gelesen, der den Upscaler auswählt. Läuft das dort nicht einmal pro Frame, ist die Geschwindigkeit ungenau.

## Streaming reach: früher anfordern, auch im Stand

Der Lookahead hilft nur in Bewegung. Laden Texturen auch beim Gehen, Stehen oder langsamen Fahren zu spät, fordert das Spiel sie zu spät an: Seine Streaming-Aufträge laufen auf denselben Threads wie die übrige Spiellogik, und die sind bei voller CPU im Rückstand.

**Streaming reach** teilt jede Entfernung, nach der das Spiel die Detailstufe wählt, durch den eingestellten Faktor:

- Bei `2x` bekommt eine Textur in 100 m die Stufe, die sie sonst in 50 m bekäme. Feine Stufen werden also doppelt so weit draußen angefordert.
- Bis du nah dran bist, ist mehr Zeit zum Laden, egal wie schnell du bist und aus welcher Richtung du kommst.
- Mit dem Lookahead zusammen wird erst der Vorlauf abgezogen, dann geteilt.

**Kosten:** mehr VRAM, mehr Lese- und Entpackarbeit. Wird der Grafikspeicher knapp, nimmt VODKAs Drosselung wie bisher Details zurück, zuerst in der Ferne.

- Im Spiel: **F10 → Graphics → Detail → Streaming reach**, mit `1x` (aus), `1.5x` oder `2x`. Wirkt sofort, ohne Neustart.
- Vor dem Start: `LARP_STREAM_REACH=1.5` setzen.
- Im Log steht beim Umstellen `streaming reach factor=1.5`.

**Testen:** An einer Stelle mit vielen Gebäuden stehen bleiben und langsam drehen, dann langsam durch die Stadt fahren. Einmal mit `1x`, einmal mit `1.5x`. Im F9-Overlay den Grafikspeicher vergleichen: Steigt der Druck auf Stufe 3 oder 4, ist `2x` zu viel.

## Cache-Auswirkung

Keine. Shader und Caches bleiben unverändert.
