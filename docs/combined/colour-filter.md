# Farbfilter: Spieltest

Der Colour Filter aus PengVIn nimmt den warmen Gelb-Grün-Stich aus dem Spielbild. Die Werte sind PengVIns Standardwerte:

- Weißabgleich Richtung neutral, der in hellen Bereichen ausblendet, damit Weiß weiß bleibt
- etwas mehr Farbkraft bei blassen Farben (Vibrance 0,35)
- eine leichte Kontrastkurve (1,12), die Schwarz, Mittelgrau und Weiß an ihrem Platz lässt

## Einschalten

- Im Spiel: **F10 → Graphics → Effects → Colour filter → on**. Das wirkt sofort, ohne Neustart.
- Per Kommandozeile: Vor dem Start `LARP_COLOUR_FILTER=1` setzen.

Der Filter arbeitet nur in **SDR**. Ist HDR an, ist die Zeile im F10-Menü ausgeblendet, und das Bild bleibt unverändert.

## Worauf achten

Am besten schaltest du an derselben Stelle mehrmals zwischen `off` und `on` hin und her:

1. **Farbstich:** Asphalt, Straßenmarkierungen und Himmel sollten neutraler wirken, also weniger gelb-grün.
2. **HUD:** Karte, Symbole und Menüs sollten unverändert aussehen. Färbt sich das HUD mit, zeichnet das Spiel es in diesem Modus ins Bild selbst (dann bitte melden).
3. **Helle Flächen:** Weiße Wände und Wolken dürfen nicht bläulich wirken. Dunkle Bereiche dürfen nicht absaufen.
4. **Frame Generation:** Teste einmal mit und einmal ohne. In beiden Fällen sollte jedes Bild gefiltert sein, also kein Flackern zwischen gefiltert und ungefiltert.
5. **Leistung:** Der Filter ersetzt eine Kopie durch einen einfachen Zeichenschritt. Auf der RTX 5070 sollte das nicht messbar sein.

## Bekannte Grenzen

- **Reflex Frame Warp:** Mit Frame Warp bleibt das Bild ungefiltert.
- **Ein-Ebenen-Modus:** Zeichnet das Spiel das HUD selbst ins Bild, wird es mitgefiltert.
- **Keine eigenen Werte:** Die Werte lassen sich noch nicht anpassen. PengVIns `colour.toml` ist nicht übernommen.
- **Kein Shader-Neubau:** Der Shader-Cache bleibt unberührt, es gibt keine Neu-Übersetzung beim Start.
