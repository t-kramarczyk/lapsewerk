# Lapsewerk – Anleitung

Lapsewerk macht aus einer Fotoserie ein Zeitraffer-Video. Die Bilder werden mit LightCraft entwickelt.
Belichtungssprünge der Kamera werden ausgeglichen, Flackern wird entfernt, und am Ende entsteht direkt ein
ProRes- oder HEVC-Film (am Mac) oder eine Bildfolge (16-Bit-TIFF, DPX oder OpenEXR, auf jedem System). Die Originale
werden nie verändert, und Exporte kommen nie zwischen die Fotos, sondern in einen eigenen Ordner (Standard:
`Lapsewerk-Export` im Fotoordner). Neben die Fotos legt Lapsewerk nur seine Projektdatei (`lapsewerk.json`), die
gespeicherte Messung (`.lapsewerk-analysis.json`, `.lapsewerk-corrections.json`) und die XMP-Dateien der Keyframes.

> **Linux:** Videodateien (`.mov`) entstehen nur am Mac. Unter Linux exportiert Lapsewerk eine Bildfolge, die du in
> DaVinci Resolve, Premiere oder mit ffmpeg zum Video machst, z. B.
> `ffmpeg -framerate 25 -i Ordner/Ordner_%06d.tif -c:v libx264 -pix_fmt yuv420p -crf 16 film.mp4`.
> In den Rezepten unten steht dann statt `--out film.mov` einfach `--sequence --out ORDNER`.

## Mit der App (empfohlen)

`cargo run --release -p lapsewerk-app` (oder das gebaute `target/release/lapsewerk-app`) öffnet Lapsewerk mit Oberfläche:
Beim ersten Start erklärt eine kurze Einführung (vier Seiten) das Wichtigste; später holt sie „Einführung ansehen“
zurück. In jedem Schritt öffnet das **?** oben (oder **F1**) eine Hilfe zu diesem Schritt mit Tipps für die Aufnahme.

Auf der **Startseite** wählst du den Ordner mit der Fotoserie (oder ziehst ihn ins Fenster); die letzten Projekte
öffnen sich mit einem Klick. Dann führen sechs Schritte durch das Projekt.

**Automatisch** (Startseite, *Film automatisch machen*, oder unten in Schritt 1): Lapsewerk geht alle Schritte selbst durch, und am Ende
liegt ein fertiger Film in `Lapsewerk-Export`. Liegen mehrere Serien im Ordner, fragt es vorher, welche. Es erkennt, ob die
Serie bei Tag, bei Nacht (oder Dämmerung) oder über den Wechsel dazwischen aufgenommen ist, und wählt danach Helligkeit und Schärfe. Format ist
4K, bei kleineren Fotos Full HD, mit 25 Bildern/s. Probefotos am Anfang und Ende lässt es weg. Danach zeigt es, was gewählt
wurde; *Etwas ändern* öffnet dieselbe Serie in den normalen Schritten. Hast du an der Serie schon gearbeitet, gelten deine
Einstellungen und deine Keyframes. Im Projekt merkt sich die App dabei den neuen Filmnamen. Ein früherer Film wird
nie ersetzt, der neue heißt dann zum Beispiel `Name-2.mov`. Einzelne Fotos ersetzt die Automatik nur, wenn sie sicher ein Blitz oder ein
Scheinwerfer sind; sie nennt die Nummern, und *Meine Fotos behalten* macht den Film ohne diesen Eingriff neu. Mit bearbeiteten Keyframes
ersetzt sie nichts. Dunkle Flecken vom Sensorstaub entfernt sie, wenn sie im Film deutlich zu sehen sind, und sagt, wie viele es waren.
*Staub nicht entfernen* macht den Film ohne diesen Eingriff neu. Schwache oder fragliche Flecken bleiben stehen. Funktionen in Erprobung schaltet die Automatik nie ein. Kommandozeile: `lapsewerk auto ORDNER`.

Die sechs Schritte:

1. **Bilder:** wie viele Bilder es sind, das Intervall und ob Bilder fehlen oder kaputt sind (sie werden weggelassen
   und ihre Stelle später gefüllt) → *Analyse starten*. Liegen die ersten oder letzten Fotos durch eine lange Pause
   vom Rest getrennt (Probeaufnahmen), bietet die App *Weglassen* an; *Doch verwenden* macht es rückgängig. Keine
   Datei wird dabei verschoben oder gelöscht.
   Liegen **fremde Fotos** in der Serie – etwa aus einer anderen Nacht mit denselben Dateinummern, oder von einer
   anderen Kamera oder einem anderen Objektiv –, sagt Schritt 1 das gelb mit Datum und Dateinamen („3 Fotos passen
   zeitlich nicht in die Serie (aufgenommen am 12.09.2024)“). Im Film würden sie als fremde Bilder aufblitzen.
   Solange du nichts wählst, lässt Lapsewerk die zeitlich unpassenden weg – wie die Kommandozeile –, der Hinweis bleibt
   stehen, und *Behalten* holt sie zurück; *Wieder aufnehmen* macht ein *Auslassen* rückgängig. Fotos, die nur von
   einer anderen Kamera oder einem anderen Objektiv stammen (ihre Zeit passt, vielleicht gewollt), bleiben drin, bis du
   *Auslassen* wählst. Schritt 6 sagt beim Export noch einmal, wie viele fremde Fotos ausgelassen oder behalten sind.
   Die Wahl wird im Projekt gespeichert. Ein Projekt aus Lapsewerk 0.4.2 oder älter hatte die fremden Fotos im Film,
   und seine Bildnummern (gezeichnete Helligkeit, zu ersetzende Bilder) zählen mit ihnen: Es behält sie, bis du
   *Auslassen* wählst – dann wandern diese Angaben mit ihrem Foto (einen Knopf *Behalten* gibt es dort nicht, sie sind
   ja schon drin). Die Hinweise zu fremden Fotos und Probeaufnahmen stehen rechts unter den Bildern, sodass
   *Analyse starten* auch bei mehreren Hinweisen ohne Scrollen sichtbar bleibt. Die Videolänge in Schritt 1 zählt die
   Bilder, die der Export in Lücken einfügt (Feinschliff → *Lücken füllen*), schon mit, wie Schritt 6. Sprünge in der
   Aufnahmezeit an behaltenen fremden Fotos sind keine Lücken – dort wird nichts eingefügt –, Schritt 1 nennt sie
   getrennt („2 Zeitsprünge an fremden Fotos (keine Lücken)“). Als fremd gilt höchstens jedes 20. Foto (mindestens
   3); mehr, die abweichen – etwa 20 Fotos von einem anderen Tag oder mit einem anderen Objektiv –, sind eher eine
   zweite Serie: Schritt 1 und das Protokoll nennen sie und fragen, ob das gewollt ist, lassen sie aber nie weg.
   Ein ausgelassenes Foto zählt nirgends mit: nicht beim
   Entflackern, bei den Keyframes, beim Glätten des Weißabgleichs und nicht bei der Filmlänge. Erkannt wird nur an
   der Aufnahmezeit (sie passt nicht zum Ablauf der Serie: anderer Tag, weit außerhalb, ein Sprung zurück und wieder
   vor) und an Kamera oder Objektiv – nie an der Belichtung, denn die ändert sich bei Tag-zu-Nacht-Serien gewollt.
   Pausen, ein geändertes Intervall, Serien über Mitternacht und mehrere ganze Nächte in einem Ordner gelten nicht als
   fremd. Die Originale bleiben unverändert.
   Liegen **mehrere Serien** in einem Ordner (etwa zwei Aufnahmen eines Abends und ein paar Einzelfotos), zeigt Schritt 1 sie
   mit Bild, Anzahl und Uhrzeit. Du wählst eine davon, und Lapsewerk rechnet nur mit ihr; die übrigen Fotos bleiben liegen, wo sie
   sind. Vorher geht es nicht weiter; willst du wirklich alles in einem Film, klick auf *Trotzdem alle … Fotos nehmen*. Jede Serie behält ihre eigenen Einstellungen, du kannst also später die nächste wählen. Erkannt werden Serien am
   Takt der Aufnahmen, an Brennweite und Bildform und, wenn eine Pause dazwischen liegt, am Motiv. Im Zweifel fragt
   Lapsewerk, statt selbst zu teilen. Ordner mit nur einer Serie und schon begonnene Projekte bleiben, wie sie sind.
2. **Analyse:** Flackern, Belichtungssprünge und Lichtwechsel in Worten, dazu die Helligkeitskurve. Klicken oder
   ziehen in der Kurve zeigt das Bild an dieser Stelle.
   Darunter stehen **Hinweise**: auffällige Einzelbilder (Blitz, Scheinwerfer, jemand vor der Linse) werden durch ihre
   Nachbarn ersetzt, Lücken in der Aufnahme mit Zwischenbildern gefüllt, ausgebrannte Lichter und gemischte
   Hoch-/Querformate werden gemeldet. Die Bildnummern springen zur Stelle. In der Vorschau (*Bild für Bild*) lässt
   sich jedes Bild auch von Hand ersetzen. Die Analyse wird neben den Fotos gespeichert: beim Wiederöffnen wird
   nicht neu gemessen, solange Fotos und Keyframes gleich bleiben.
   Unter den Hinweisen steht auch, wenn **mit der Kamera etwas schiefging**: Linse beschlagen, Schärfe verrutscht, Stativ angestoßen,
   einzelne Fotos unscharf – mit der Bildnummer. Es ist nur ein Hinweis, am Film ändert sich nichts. Der Hinweis auf eine beschlagene Linse ist
   in Erprobung: Kurze Serien und ein sehr leichter oder sehr plötzlicher Beschlag werden nicht immer erkannt, und beim Wechsel zwischen Tag und
   Nacht sagt Lapsewerk dazu nichts. In der Kommandozeile stehen dieselben Zeilen im Protokoll von `analyze`.
3. **Keyframes:** *Vorschläge als Keyframes anlegen*, ein Bild wählen, mit den Reglern einstellen und *Keyframe
   speichern*. Es gilt der **Auto-Übergang**: angelegte, aber nie bearbeitete Keyframes stehen in der
   Liste als *automatisch* und folgen den bearbeiteten (sie werden aus ihnen überblendet und gespeichert, entlang
   des Lichts der Szene: ein Keyframe in der blauen Stunde bekommt so viel vom Nacht-Look, wie das Licht dort schon
   gefallen ist, nicht so viel, wie seine Bildnummer sagt). Typisch:
   nur den ersten (Tag) und letzten (Nacht) Keyframe einstellen, die übrigen gehen weich mit. Schon bearbeitete
   Keyframes aus XMP-Dateien (LightCraft oder ein anderes Raw-Programm) übernimmt Lapsewerk von selbst; die Farben
   bleiben dabei die der Kamera (siehe *Farben* weiter unten). Folgen können nur
   Keyframes *zwischen* bearbeiteten; einer davor oder danach behält seinen Look (wird nur die Nacht bearbeitet,
   bleibt der Tag, wie er ist). Wird ein automatischer Keyframe bearbeitet – hier, in LightCraft oder von Hand –, gilt er als bearbeitet und wird nie
   überschrieben (Sterne/Bewertungen in der XMP zählen nicht als Bearbeitung). *Wieder automatisch* macht einen
   bearbeiteten Keyframe zwischen anderen wieder zum folgenden. Welche Keyframes automatisch sind, steht in
   `lapsewerk.json` und als Markierung `lapsewerk:Automatic` in ihrer eigenen XMP: wer nur Fotos und XMP weitergibt,
   behält sie.
   Der Filmstreifen unter dem Bild zeigt die Nachbarbilder (Keyframes mit Punkt); *Rückgängig* / *Wiederholen*
   (Cmd/Strg+Z, Umschalt+Cmd+Z oder Strg+Y) gehen Regler-Änderungen zurück und vor.
   Über den Reglern: ein Histogramm (Punkte zeigen abgeschnittene Lichter oder Tiefen), *Auto* (wie die Auto-Taste gängiger Raw-Programme),
   *Weißabgleich: Auto* und die *Pipette*: anklicken, dann ins Bild auf etwas Graues oder Weißes klicken.
   Alle Regler stehen in den üblichen Gruppen (Grundeinstellungen, Präsenz, Gradationskurve, Farbmischer,
   Color Grading, Details, Objektiv, Vignette und Körnung, Kalibrierung); ein Punkt zeigt, wo etwas eingestellt ist,
   Doppelklick setzt einen Regler zurück. *Übertragen …* kopiert angehakte Gruppen (Belichtung
   und Weißabgleich sind zuerst aus) auf angehakte Keyframes und speichert sie.
   **Masken** wirken nur auf einen Teil des Bildes: *Verlauf* (Anfang und Ende im Bild ziehen, auch schräg),
   *Radial* (Mitte und Ränder ziehen), *Himmel* (von Lapsewerk erkannt; bei bewegter Kamera den Himmel in der
   Vorschau prüfen und bei Flecken lieber einen Verlauf nehmen), *Helligkeit* (nur helle oder dunkle Teile) und
   *Pinsel* (im Bild malen oder radieren, mit Größe und weicher Kante; jeder Strich lässt sich rückgängig machen). Jede Maske hat eigene Regler und lässt sich umkehren. Zwischen Keyframes blenden Masken weich über, auch
   ihre Lage; ein Keyframe ohne die Maske lässt sie aus- oder einblenden. Zugeordnet wird nach dem Namen der Maske.
   Für alles, was die App nicht selbst kann (z. B. Kurvenpunkte), öffnet *In LightCraft öffnen*
   den Keyframe dort. Speichere in LightCraft die Metadaten in die Datei (oder schalte das automatische XMP-Schreiben
   ein): Lapsewerk bemerkt das und übernimmt die Änderungen von selbst. Ein anderes LightCraft-Programm wählst du mit
   der Umgebungsvariablen `LAPSEWERK_LIGHTCRAFT`. Ist eine XMP-Datei beschädigt oder ohne
   Bearbeitung, steht das über der Liste: Das Bild zählt dann nicht als Keyframe und wird aus den Nachbarn übergeblendet, die
   Datei bleibt, wie sie ist. Speicherst du das Bild selbst als Keyframe, legt Lapsewerk von einer beschädigten Datei vorher eine
   Kopie daneben (`….xmp.bak-…`). Die Bilder in Schritt 3 sind noch ohne Helligkeitsausgleich; wie der Film aussieht, zeigt Schritt 5.
4. **Feinschliff:** Schalter für Flackern (mit Stärke von sanft bis kräftig), Tag ↔ Nacht (bei Sonnenauf-/-untergang schon an – außer
   du hast zwei oder mehr Keyframes bearbeitet, z. B. in einem anderen Raw-Programm: dann bestimmen sie die Helligkeit),
   „Zu dunkle Serie automatisch aufhellen“, „Video nachschärfen“ (an, Stärke 0,3; Regler bis 2: Kanten klarer, Rauschen bleibt; bei Serien von Tag bis Nacht zur Nacht
   hin auf ein Drittel abgeschwächt – Haken „Zur Nacht hin abschwächen“, bei reinen Nachtserien von selbst aus), „Randabdunklung des Objektivs ausgleichen“ (nur mit Objektivprofil; nachts
   lieber aus; die Bildmitte kann danach etwas dunkler wirken, weil die automatische Aufhellung weniger anhebt),
   „Farbflackern glätten“ (an; siehe unten), Verwacklung, Staub,
   Bewegung, Rauschen, Nachthimmel. **Farbprofil** (direkt unter „Flackern entfernen“; nur bei Raws, wenn eine
   Raw-Software auf dem Mac Farbprofile für deine Kamera installiert hat): Standard und empfohlen ist der *Kamera-Look* –
   die Farben wie im JPEG deiner Kamera. Die anderen
   Einträge sind Profile dieser Raw-Software; „Kamera: Standard“, „Kamera: Lebhaft“, „Kamera: Neutral“ usw. sind die
   Bildstile der Kamera, das „Standard-Profil der Raw-Software“ ist deren eigenes Grundprofil. Ein anderes Profil lohnt
   sich, wenn du deine Keyframes mit genau diesem Profil bearbeitet hast und die Farben dazu passen sollen: Nennen
   deine XMP-Dateien ein Profil, sagt Schritt 4 das („Deine Keyframes wurden mit dem Profil … bearbeitet“) und bietet
   es mit *Dieses Profil nehmen* an, wenn es installiert ist – gewählt wird nichts von selbst. Der Weißabgleich
   „wie aufgenommen“ gilt dann so, wie dieses Profil ihn liest (wie in der Raw-Software). Ein Profil kann Helligkeit
   und Farben etwas anders wirken lassen; schwache Farben macht es kräftiger, eine Sternennacht wird dadurch rötlicher
   und rauschiger (so rechnet das Profil selbst). Für Kameras, deren Helligkeit unter dem Grundprofil der Raw-Software
   noch nicht vermessen ist, steht gelb „noch nicht abgeglichen – es kann dunkler wirken“. Nennen deine Keyframes kein Profil,
   im Zweifel beim Kamera-Look bleiben. Wie die Farben im Film wirken, zeigt Schritt 5; den Rest
   erklären „Mehr zum Farbprofil“ und die Hilfe (?). Den Namen aus der Profildatei zeigt der Tooltip.
   Umschalten öffnet die Serie neu; der Flackerausgleich misst immer mit dem Kamera-Look, neu gemessen werden nur Bilder
   mit Weißabgleich „wie aufgenommen“. Ist die gewählte Profildatei nicht mehr da (Raw-Software aktualisiert, anderer
   Mac), steht das gelb unter der Auswahl, und die App rechnet mit dem Kamera-Look; die Wahl bleibt gespeichert, und
   `lapsewerk render … --from-project` bricht dann mit einer Meldung ab (`--camera-profile camera-look` rechnet
   bewusst ohne Profil). Technisches steckt unter *Erweitert*. **Helligkeit von Hand formen**: in die
   Kurve klicken setzt einen Punkt (neben einer Keyframe-Raute rastet er dort ein), ziehen macht dort heller oder
   dunkler, Doppelklick entfernt ihn; die gestrichelte Linie zeigt das Bild für *+ Punkt*.
   Unter **Bildausschnitt und Kamerafahrt** wählst du, welcher Teil des Bildes ins Video kommt, und ob die Kamera
   langsam heranzoomt, wegzoomt oder schwenkt. Das kleine Bild zeigt den Ausschnitt am Anfang (weiß) und am Ende.
   Neu und immer erst aus:
   - **Flugzeuge und Satelliten entfernen:** nimmt Lichtspuren aus dem Nachthimmel und füllt nur die Spur selbst aus den Bildern
     davor und danach. Spuren, die nur in einem Bild zu sehen sind, bleiben, denn das kann eine Sternschnuppe sein. Mit
     dem Haken darunter gehen auch sie weg. Ganz schwache Spuren bleiben manchmal stehen, und selten hält Lapsewerk eine
     Sternschnuppe für einen Satelliten: Sieh dir das Probevideo an.
   - **Vögel und Insekten entfernen** (in Erprobung): nimmt kleine dunkle Punkte aus dem hellen Himmel. Bisher nur mit künstlich
     eingesetzten Vögeln geprüft. Welche Bilder geändert wurden, steht nach dem Export in Schritt 6, bei der Warteschlange
     unter dem fertigen Auftrag.
   - **Ein- und Ausblenden:** Der Film kommt aus dem Schwarz und endet im Schwarz.
   - **Sonne oder Mond ruhig halten** (in Erprobung): für Finsternisse und für Sonne oder Mond mit Teleobjektiv. Lapsewerk sucht
     die Scheibe in jedem Foto, auch als Sichel oder ganz verdeckt mit leuchtendem Kranz, und das Video folgt ihr.
     Verdecken Wolken sie, geht ihr Weg gleichmäßig weiter. Nach dem Export stehen in Schritt 6 diese Bilder und die Stelle, an der
     die Scheibe steht (nicht in der Mitte, wenn ihr Weg dem Fotorand zu nah kommt). Ist sie am Anfang oder Ende nicht ganz im
     Foto, nennt Schritt 4 nach der Vorschau die Bilder und bietet an, sie wegzulassen. Geglättet wird die Helligkeit der Scheibe
     selbst, nicht die des ganzen Bildes; ist sie in den meisten Fotos überstrahlt, geht das nicht, und Lapsewerk sagt es. Je weiter die Scheibe durchs Foto
     wandert, desto kleiner ist der Teil, den das Video zeigt (mindestens ein Drittel, danach driftet sie an den Enden).
     Landschaft und Sterne bewegen sich dann. Deshalb ruhen Verwacklung ausgleichen, Kamerafahrt, Nachthimmel und das Entfernen
     von Flugzeugen und Vögeln. Geprüft mit echten Mondfotos; Finsternisse bisher nur mit künstlichen Bildern.
5. **Vorschau:** abspielen, vorher/nachher mit Schieber, Bild für Bild (Pfeiltasten, Leertaste spielt ab).
   Findet Lapsewerk Sensorstaub, während „Sensorstaub entfernen“ aus ist, steht darunter ein gelber Hinweis mit
   „Einschalten“.
   **Probevideo** rechnet schnell eine kleine Fassung (960 × 540) mit allen Einstellungen, auch Staub, Rauschen,
   Sternen und Kamerafahrt, und legt sie in `Lapsewerk-Export` („… – Probe“: am Mac ein Video, sonst Bilder).
   **Ergebnis nachmessen** misst den fertigen Look einmal nach (wie `--verify`): Restflackern von Bild zu Bild
   (sichtbar ab etwa 0,01 Blenden; gemessen ohne Entrauschen, Überblenden und Himmelsarbeit) und, wenn eine Stelle heraussticht, den unruhigsten Abschnitt, dazu langsame Wellen
   oder Knicke über 10–20 Bilder (ab 0,03 Blenden). Ersetzte Blitzbilder
   und gefüllte Lücken zählen nicht mit. Es dauert etwa doppelt so lange wie der Ausgleich.
6. **Export:** Format wählen (4K, Full HD, Hochkant; am Mac als Video, sonst als Bildfolge) → *Video erstellen* bzw.
   *Bilder erstellen*. Unter *Erweitert*: Größe bis 8K und DCI 4K, Codec (ProRes 422 / 422 HQ / 4444, HEVC),
   Bildfolge als TIFF, DPX oder OpenEXR, NTSC-Bildraten (23,976 / 29,97 / 59,94), Timecode (mit `;` als
   Drop-Frame bei 29,97/59,94), Rec. 709, HDR als PQ (HDR10) oder HLG, bei HEVC die Qualität „Hoch“ (anderthalbfache Datenrate,
   die gewählte Formatkarte sagt es). Unter „Speichern als“ steht, was im Zielordner schon liegt: eine
   fertige Folge mit denselben Einstellungen, ein abgebrochener Export (dann ist *Fortsetzen* der Hauptknopf und
   rechnet nur den Rest) oder Bilder mit anderen Einstellungen (sie werden ersetzt). *In die Warteschlange* rechnet
   im Hintergrund weiter, auch mehrere Projekte nacheinander. Hat sich seit der Vorschau nichts geändert, übernimmt
   der Export ihre Korrekturen und fängt gleich mit dem Rendern an. Neben einer Bildfolge liegt `INFO.txt` mit allen
   Lieferangaben, den Reparaturen und dem Befehl, der genau diese Folge noch einmal erzeugt.
   Ist eine Farbe (meist ein satter Himmel) über mehr als 10 % des Bildes so kräftig, dass feine Abstufungen
   verloren gehen, sagt die Fertig-Anzeige, in welchen Bildern, mit einem Knopf zu den Keyframes (dort die Sättigung
   etwas senken); das Log (`colour clip:`) und `INFO.txt` (`colour`) nennen Abschnitt, Farbe und Anteil. Ebenso
   gemeldet wird ein Farbkanal, der in großen, dunklen, gefärbten Schatten auf 0 fällt (über 15 % des Bildes, z. B. ein
   Wald unter Natriumlicht: „blue at zero“); dort helfen hellere Tiefen oder Schwarzwerte im Keyframe. Halten die
   XMP-Dateien nur den Weißabgleich der Kamera („Wie aufgenommen“), färbt meist dieser die Nacht gelb oder oliv: Das
   Log rät dann zu einem Keyframe mit eigenem, für die Nacht kühlerem Weißabgleich.
   Gezählt wird in den gelieferten Bildern in ihrer Größe, ohne Weiß und Schwarz; ein Scope, das jedes Pixel an der
   Kanalgrenze zählt, zeigt deshalb oft längere Abschnitte.

**Weitere Formate im selben Durchgang** (Schritt 6, *+ Format*): zum Beispiel quer und hochkant, dazu ein Quadrat, jedes als Video oder Bildfolge und mit
eigenem Ausschnitt, den du im kleinen Bild verschiebst. Die Fotos werden dafür nur einmal gelesen, das spart je nach Serie bis etwa ein Drittel der
Zeit. Bei Nachtserien mit aufwendigem Himmel ist es kaum schneller. Jedes Format sieht genau so aus, als wäre es allein exportiert. Alles andere (Look,
Helligkeit, Bildrate) gilt für alle. Abgebrochene Bildfolgen setzt *Fortsetzen* fort, ein Video beginnt neu. Kommandozeile: `--also`.

**Gemeinsamer Film** (Schritt 6, *Zum gemeinsamen Film hinzufügen*): setzt mehrere Projekte zu einem Video zusammen, mit hartem Schnitt oder weichem Übergang. Füge die erste Serie hinzu, öffne die nächste und füge sie dort ebenso hinzu. Jede
Serie behält ihre Einstellungen. Größe, Bildrate und Format gelten für den ganzen Film. Ein weicher Übergang macht den Film
um seine Länge kürzer. Bricht ein gemeinsamer Film ab, beginnt er neu: *Fortsetzen* gibt es dafür nicht.

**Kamera einmessen** (Startseite, einmal je Kamera): Wähle einen oder mehrere Ordner mit vielen deiner RAW-Fotos,
möglichst verschiedene Motive und Farben, mit eingebettetem Kamera-JPEG (Sony, Nikon und Fujifilm speichern es immer
mit). Lapsewerk vergleicht die Rohdaten mit dem JPEG der Kamera und berechnet daraus ein Farbprofil für dein Modell,
z. B. für die A6700, für die LightCraft keins mitbringt; die A7 IV hat eins, ein eigenes aus deinen Fotos ersetzt es.
Das Profil gilt nach einem Neustart in Lapsewerk und LightCraft. Kommandozeile: `lapsewerk calibrate ORDNER …`.

**Objektivprofile** (Startseite, einmal): *Herunterladen* lädt die freie Objektiv-Datenbank lensfun (etwa 5 MB,
CC BY-SA 3.0) aus dem Internet; nur auf deinen Klick. Danach gleicht Lapsewerk die Verzeichnung der Objektive aus, die sie
kennt, sofern die Raw-Datei keine eigene Korrektur mitbringt. Die Randabdunklung bleibt, wie fotografiert; der Haken
„Randabdunklung des Objektivs ausgleichen“ in Schritt 4 (Kommandozeile `--lens-vignette`) gleicht sie auch aus. Auch die
Kommandozeile nutzt die geladene Datenbank; die Zeile `lens:` im Log und „Objektiv“ in Schritt 1 sagen, was gilt. In der App gilt das für neu geöffnete Projekte, auf der Kommandozeile sofort.

**Farbflackern glätten** (Schritt 4, Kommandozeile `--wb-smooth`): Stellt die Kamera den Weißabgleich selbst ein
(automatischer Weißabgleich), wird jedes Foto ein wenig wärmer oder kühler – im Film flackern dann die Farben. Das
zeigt sich nur, wenn jedes Foto eine XMP-Datei mit „Wie aufgenommen“ (oder „Automatisch“) hat, etwa nach dem Speichern
aller Metadaten in einer Raw-Software; ohne solche Dateien nimmt Lapsewerk für alle Bilder den Weißabgleich des ersten
Keyframes, dann flackert nichts. Steht neben „Automatisch“ die ermittelte Farbtemperatur, gilt seit 0.4.4 genau diese: Ist sie in
allen Fotos gleich, bleibt sie unverändert, springt sie von Foto zu Foto, wird sie ebenso geglättet. Unmögliche Werte (0, keine Zahl,
außerhalb von 2000 bis 50000 K) zählen nicht und werden gemeldet; dort gilt der Weißabgleich der Kamera. Steht in einer solchen XMP-Datei nichts außer „Wie aufgenommen“ oder „Automatisch“ ohne Farbtemperatur, gilt das Foto nicht
als bearbeiteter Keyframe: Es legt weder Look noch Helligkeit fest, „Tag ↔ Nacht“, das automatische Aufhellen und der
Grundlook bleiben wie bei einer Serie ohne XMP; nur der Weißabgleich folgt dort der Kamera (und wird geglättet). Lapsewerk gleicht Farbtemperatur und Tönung über etwa zwei Sekunden Film aus (bei
25 Bildern/s etwa 50 Bilder). Ein einzelnes Bild, das stark abweicht, wird zu seinen Nachbarn gezogen; ein langsamer
Wechsel, etwa ein Sonnenuntergang, der wärmer wird, bleibt. Einen Weißabgleich, den du in einem Keyframe selbst
eingestellt hast, behält Lapsewerk genau bei; dazwischen folgt die Glättung. Bleibt der Weißabgleich gleich (die
meisten Serien: fester Weißabgleich an der Kamera), ändert sich nichts – der Film bleibt Bit für Bit derselbe.
Der Schalter ist standardmäßig an; Umschalten misst die Serie neu. Die zwei Sekunden richten sich nach der Bildrate,
die beim Export gilt: Stellst du sie in Schritt 6 um, rechnet Lapsewerk die Glättung dafür neu (und misst die
betroffenen Bilder neu); Zwischenbilder zählen mit, die Glättung reicht also über die Fotos, die in zwei Sekunden Film
vorkommen. Auf der Kommandozeile gilt dasselbe mit `--fps` und `--tween`, auch mit `--from-project`.
Mit `--verify` (oder „Ergebnis messen“) nennt das Protokoll in der Zeile `verified: colour flicker as seen`, wie
stark die Farbe des fertigen Films von Bild zu Bild schwankt (ΔE). Gemessen wird die
Farbe jedes Bildes, wie man sie aus etwas Abstand sieht – dunkle Nachtserien werden dafür nicht aufgehellt, ihr
Rauschen zählt also nicht als Farbflackern. Ändert sich das Licht der Szene stark (Tag in die Nacht), nennt die Zeile den
Wert auch für das helle, dämmrige und dunkle Drittel dieses Lichts (`by the scene's light: bright …, dim …, dark …`): Im Gesamtwert
bestimmt sonst die unruhige Farbe der Nacht das Ergebnis, und die Wirkung der Glättung am Tag und in der Dämmerung geht unter.
Bestimmt das dunkle Drittel den Gesamtwert, sagt die Zeile, ob seine Farbe über viele Bilder schwankt oder vor allem
einzelne Bilder herausspringen (etwa eine von Stadtlicht angestrahlte Wolke), und nennt die auffälligsten Bilder. Ein HEVC-Film zeigt meist etwas weniger, als die Zeile nennt, weil die
Kompression feine Farbschwankungen glättet.

**Farben seit 0.2:** Lapsewerk 0.2 entwickelt mit dem neueren LightCraft (Rechenweg 10 statt 2): weniger
Farbrauschen, etwas satter. Ein Projekt aus 0.1 sieht deshalb beim erneuten Öffnen etwas anders aus; alle Keyframes
einer Serie rechnen mit demselben, dem neuesten Rechenweg, damit es an keinem Keyframe springt.

Wo es dauert, steht unten, was gerade passiert, wie weit es ist und wie lange es noch dauert; *Abbrechen* geht immer.
Die Einstellungen eines Projekts liegen in `lapsewerk.json` bei den Fotos.

| | |
|---|---|
| ![Startseite](screenshots/start.png) | ![Analyse](screenshots/step2.png) |
| ![Keyframes](screenshots/step3.png) | ![Feinschliff](screenshots/step4.png) |
| ![Vorher/Nachher](screenshots/compare.png) | ![Fortschritt](screenshots/progress.png) |

## Mit der Kommandozeile

Alle Befehle laufen im Terminal. `lapsewerk` steht für `target/release/lapsewerk` nach `cargo build --release`.

## Der Ablauf mit der Kommandozeile

1. **Bilder in einen Ordner legen.** Eine Serie gehört in einen Ordner. Hat die Kamera RAW+JPEG aufgenommen, ist das
   kein Problem: Lapsewerk nimmt automatisch die Raw-Dateien. Versteckte `._`-Dateien von SD-Karten werden übersprungen.
2. **Importieren:**
   ```sh
   lapsewerk import ~/Bilder/Sonnenaufgang
   ```
   Lapsewerk liest Aufnahmezeiten und Belichtung und schreibt `lapsewerk.json` in den Ordner. Danach zeigt es das
   Intervall, Lücken (z. B. Kartenwechsel) und die Belichtungssprünge der Kamera.
3. **Analysieren und Keyframes anlegen:**
   ```sh
   lapsewerk analyze ~/Bilder/Sonnenaufgang --write-keyframes
   ```
   Lapsewerk misst Helligkeit und Flackern und schlägt Keyframes vor: Bilder, an denen sich das Licht so weit
   geändert hat, dass du dort nachbearbeiten solltest. Mit `--write-keyframes` bekommt jedes vorgeschlagene Bild ein
   XMP-Sidecar mit den Einstellungen, die das Video dort gerade hätte. Schon vorhandene Sidecars werden nie geändert.
   Die neuen Keyframes sind *automatisch* (Auto-Übergang, wie in der App): bearbeitest du danach nur einige – etwa
   den ersten und den letzten –, folgen die übrigen bei jedem `analyze` und `render` von selbst
   („auto transition: keyframe(s) … follow the edited ones“). Einen einmal bearbeiteten überschreibt Lapsewerk nie.
4. **Keyframes in LightCraft bearbeiten.** Öffne die Bilder mit Sidecar in LightCraft und stelle Belichtung,
   Weißabgleich, Kontrast usw. ein. Zwischen den Keyframes überblendet Lapsewerk die Einstellungen weich, auch die
   Masken (Verläufe, radiale Filter: ihre Regler und ihre Lage; Masken werden nach ihrem Namen zugeordnet).
5. **Rendern:**
   ```sh
   lapsewerk render ~/Bilder/Sonnenaufgang --out sonnenaufgang.mov --verify
   ```
   Das ergibt ein 4K-Video in ProRes 422 HQ mit 25 Bildern/s. `--verify` misst am Ende nach, wie viel Flackern
   übrig ist, und nennt ab 0,03 Blenden auch langsame Wellen oder Knicke über 10–20 Bilder, die das Flackern von Bild
   zu Bild kaum zählt (eine pumpende Rampe, ein vorgezogener Mondaufgang).

**Genau wie in der App, aber von der Kommandozeile** (z. B. über Nacht oder auf einem anderen Rechner):
```sh
lapsewerk render ~/Bilder/Sonnenaufgang --from-project
```
nimmt alle Einstellungen, die die App für den Ordner gespeichert hat (Feinschliff, Kamerafahrt, Format, Ziel). Weitere
Optionen dahinter gelten zusätzlich, z. B. `--movie` für eine Videodatei statt der Bildfolge. Die App zeigt den Befehl
unter Export → *Erweitert* zum Kopieren. Gelesen wird dafür der gespeicherte Befehl (in `lapsewerk.json` unter
`app.render`); die App schreibt ihn bei jedem Speichern aus denselben Einstellungen wie `app.finish`. Wer die Datei
von Hand ändert, ändert also `app.render` (beim Farbprofil sagt Lapsewerk, wenn beide Stellen voneinander abweichen).

Ein Video, das es schon gibt, wird nur mit `--overwrite` ersetzt, und erst, wenn das neue fertig ist. Mit
**Ctrl-C** kannst du jederzeit abbrechen. Die halbfertige Datei wird dann gelöscht.

## Typische Rezepte

**Sonnenaufgang oder -untergang (Tag ↔ Nacht).** Die Kamera hat nachgeregelt, das Video soll aber noch zeigen,
dass es heller oder dunkler wird:
```sh
lapsewerk render ORDNER --out film.mov --keep-light 0.1 --auto-brightness --base-look --verify
```
`--keep-light 0.1` behält 10 % des echten Lichtwechsels (die Vorgabe der App; bis Version 0.2 waren es 15 %). 0 heißt durchgehend gleich hell, 1 heißt
die Nacht so dunkel, wie sie war; ohne den Schalter bleibt es so hell, wie die Kamera belichtet hat (nur ihre Sprünge
geglättet). `--auto-brightness` hebt eine zu dunkel gezeigte Serie einmal für alle Bilder an (ein
zu dunkler Tag auf Tageshelligkeit, eine Sternennacht so, dass der Himmel dunkel bleibt, etwa 30 von 255). Als Tag
gilt dabei nur, was laut Belichtung (EXIF) bei Tageslicht entstand: eine hell belichtete, beleuchtete Nacht (Platz,
Lichtshow im Dunst) wird nicht wie ein Tag angehoben. In der App schaltet „Zu dunkle Serie automatisch aufhellen“
(Schritt 4) das ab. Die Aufhellung richtet sich nach der mittleren Helligkeit des ganzen Bildes. Mit dem Farb-Look
„Schwarzweiß“ ist eine Nachtserie im Mittel oft schon hell genug (die Schwarzweiß-Mischung macht farbige Lampen und
Vordergrund heller, den blauen Himmel dunkler) und bleibt dann, wie sie ist, obwohl der Himmel etwas dunkler wirkt als
in Farbe; wer ihn heller möchte, stellt die Belichtung im Keyframe ein oder zieht die Handkurve.
`--base-look` gibt unbearbeiteten Serien einen Grund-Look: Tiefen auf, Lichter gehalten. Vom Tag in die Nacht werden
die dunklen Töne in der dunkleren Hälfte des Lichtwechsels tiefer, damit die Nacht dunkel und klar bleibt statt grau;
die Farben bleiben dabei, wie sie sind (alle drei Kanäle um denselben Faktor).
Beides macht die App von selbst, solange du keinen Keyframe bearbeitet hast; mit bearbeiteten Keyframes (auch aus
einem anderen Raw-Programm) lässt die Kommandozeile den Grund-Look weg und sagt es.

**Farben:** Lapsewerk entwickelt standardmäßig mit den Farben deiner Kamera (wie ihr JPEG), auch wenn die Keyframes
aus einem anderen Raw-Programm kommen. Dessen Standardprofil zeigt dieselben Regler oft blasser und kühler; Belichtung,
Lichter, Tiefen und Weißabgleich übernimmt Lapsewerk, die Grundfarbe bleibt die der Kamera. Wer es blasser möchte,
senkt die Sättigung im Keyframe. Seit 0.4 lässt sich stattdessen ein installiertes DCP-Farbprofil wählen
(Schritt 4 „Farbprofil“, `--camera-profile NAME`; `lapsewerk --camera-profiles ORDNER` listet die vorhandenen).
Seit 0.4.2 stehen dort auch die Profile der Raw-Software, die als XMP-Datei auf ihrem Standard-Profil aufbauen, etwa
ihr Farb-Look: Lapsewerk rechnet sie wie die Raw-Software als das Standard-Profil der Kamera plus die Farbtabelle und
die Regler aus der XMP-Datei (gelesen, wo die Raw-Software sie installiert hat; nichts wird kopiert). Diese Farb-Looks
rechnet Lapsewerk **ohne eigene Tonkurve – Kontrast wie das Standard-Profil** (die Tonkurve des Profils entfernte das
Ergebnis messbar von der Raw-Software). Der Farb-Look „Farbe“ sieht deshalb dem Standard-Profil sehr ähnlich.
Nennen die XMP-Keyframes ein Profil, meldet das Protokoll es in einer Zeile `colour:`. Das Profil ändert die
Grundfarben aller Bilder, bringt das Ergebnis aber nicht automatisch näher an das andere Programm: Serien von
Kameras, die noch nicht vermessen sind, können damit dunkler werden (Schritt 4 sagt es), und ein fast schwarzer
Sternenhimmel wird rötlicher und rauschiger und flackert leichter – das Profil verstärkt schwache Farben, so rechnet es
selbst. Bei Nachtserien unter dunklem Himmel (Sterne, Mondlicht; nicht bei Dämmerung oder blauer Stunde) empfiehlt
Lapsewerk deshalb den Kamera-Look (Hinweis in Schritt 4 und im Protokoll `hint:`). Sonst steht in Schritt 4
„(empfohlen)“ beim Profil, mit dem die Keyframes bearbeitet wurden, wenn es installiert ist. Eingestellte Kelvin-Werte und „wie aufgenommen“ gelten mit Profil auf
dessen Skala, wie in der Raw-Software. Erst an ein paar Bildern
vergleichen (Probevideo). Regler wie Klarheit und Dunst entfernen wirken in LightCraft etwas schwächer als in manchem
anderen Programm: wer den Tag plastischer möchte, erhöht sie im Keyframe ein wenig. Angehobene Tiefen aus Keyframes
eines anderen Raw-Programms hellen auch die dunkelsten Stellen auf (ein Wald unter hellem Himmel), um höchstens 1,6 Blenden
zusätzlich; negative Tiefen aus solchen Keyframes wirken nur halb so stark. Beides nähert sich dem anderen Programm an, trifft es aber
nicht genau; das Protokoll sagt es in einer Zeile `shadows:`. Mit einem Farbprofil, das eine eigene Tonkurve mitbringt (etwa „Camera
Standard“), entwickelt Lapsewerk solche Keyframes bei eingemessenen Kameras etwas heller (Zeile `profile:`), weil das Profil sonst
zu dunkel wirkt. Eine Landschaftsmaske „Himmel“ aus solchen
Keyframes wirkt als Himmel-Maske, die Lapsewerk selbst findet: Steht die Kamera still, gleicht es sie über etwa zwei Sekunden Film
aus; bewegt sie sich, bekommt jedes Bild seine eigene Maske, mit weichem Übergang dazwischen. Die Zeile `sky mask:` im Protokoll sagt,
was gilt. Bei bewegter Kamera kann die Maske in hellen Wolken Flecken haben: den Himmel in der Vorschau prüfen und sonst einen Verlauf nehmen. Schritt 5
und das Protokoll nennen dazu die Fotos, in denen jedes seine eigene Maske hat (der Bereich reicht etwas über die Bewegung hinaus);
in der App führt ein Knopf zum ersten davon. Andere Teile einer Landschaftsmaske (Berge,
Pflanzen, Wasser) und Punktfarben in einer Maske gibt es hier nicht; die Zeile `masks:` im Protokoll nennt je Keyframe,
welche Masken wirken und was wegbleibt. Kräftige Himmel (blaue Stunde, mit Belichtung angehoben) können dabei im
Blaukanal anschlagen und Zeichnung verlieren; dagegen hilft weniger Sättigung im Keyframe, und wer im Grading
Reserven braucht, liefert als HDR-EXR (`--frames exr --hdr pq`): dort bleibt der Verlauf über Weiß erhalten.

Umsteiger von anderen Zeitraffer-Programmen: Wer die Nacht noch heller möchte, nimmt weniger Licht mit
(`--keep-light 0.05` bis `0.08`, in der App im Feinschliff „Tag ↔ Nacht“); wer sie dunkler möchte, mehr (0,15–0,3).

**Flackern nur im Himmel messen.** Wenn unten Autos, Menschen oder Wasser die Helligkeit verändern:
```sh
lapsewerk render ORDNER --out film.mov --reference 0,0,1,0.4
```
Die vier Zahlen sind X, Y, Breite und Höhe als Anteile des Bildes. `0,0,1,0.4` sind die oberen 40 %.

**Ohne Einstellungen zum fertigen Film** (wie *Automatisch* in der App):
```sh
lapsewerk auto ORDNER
```
Bei mehreren Serien im Ordner listet es sie auf; mit `--series 1` nimmst du eine davon. Optionen von `render` dahinter gelten zusätzlich.
Fotos, Keyframes und Projekt ändert `lapsewerk auto` nicht. Mit `--series` gelten die Einstellungen eines vorhandenen Projekts nicht.
Deutlich sichtbaren Sensorstaub entfernt es und nennt die Zahl der Flecken; `--no-dust` lässt ihn stehen, `--dust` entfernt auch die schwachen.
Der Film bekommt den lebendigen Look; `--no-lively` lässt es beim natürlichen.

**Quer und hochkant in einem Durchgang:**
```sh
lapsewerk render ORDNER --out quer.mov --codec hevc --also size=1080x1920,position=0.4:0.5,codec=hevc,out=hochkant.mov
```

**Sternschnuppen suchen:** In der App in Schritt 4, *Sternschnuppen suchen*, oder:
```sh
lapsewerk analyze ORDNER --meteors --meteor-list LISTE --meteor-image sammelbild.tif
```
Liegt in `LISTE` schon eine frühere Liste, bleibt sie, und die neue kommt nach `LISTE-2`.
Lapsewerk listet kurze Lichtspuren auf, die nur auf einem Foto zu sehen sind, und schätzt, wie wahrscheinlich es eine Sternschnuppe ist. Ganz sicher ist
das nie: Auch ein kurz aufblitzender Satellit sieht so aus. Schau dir die Funde deshalb an. Auf Wunsch setzt es die gewählten auf ein Foto zusammen (Sammelbild) und führt
sie dabei dem drehenden Himmel nach. So waren sie nie gleichzeitig zu sehen; das steht auch in der Datei. Am Film ändert sich nichts.

**Nachthimmel und Milchstraße:**
```sh
lapsewerk render ORDNER --out nacht.mov --denoise 2 --light-pollution 1 --sky 0,0,1,0.6 --reduce-stars 0.4
```
- `--denoise 2` entrauscht über je 2 Bilder davor und danach.
- `--denoise 3 --denoise-stars` (Schritt 4, „Rauschen entfernen“, dann „den Sternen folgen“) legt die Bilder vorher Stern auf Stern. Der Himmel
  wird ruhiger, und schwache Sterne bleiben erhalten, die sonst blasser würden. Wolken und Landschaft verwischen nicht. Wo zu wenige
  Sterne zu sehen sind, bleibt der Himmel, wie er ist; das Protokoll nennt die Bilder. In 4K dauert ein Bild damit knapp doppelt so lange.
- `--light-pollution 1` nimmt die Lichtglocke einer Stadt oder das Mondlicht aus dem Himmel. Lapsewerk sucht den
  Himmel im ersten Bild selbst und korrigiert bis zum Horizont, auch hinter Bergen; das Land behält sein Licht.
  `--sky` legt fest, wo die Lichtglocke gemessen wird (und wo der Himmel ist, falls keiner gefunden wird). Die helle
  Seite wird bis auf die dunkle Seite des Himmels abgesenkt; die dunkle Seite wird nicht angehoben.
- `--reduce-stars 0.4` dunkelt die Sterne um 40 % ab, damit der Himmel ruhiger wirkt (nur im Himmel: Lampen und
  Fenster bleiben).

**Sternspuren:**
```sh
lapsewerk render ORDNER --out spuren.mov --star-trails 0 --sky 0,0,1,0.6     # endlose Spuren im Himmel
lapsewerk render ORDNER --out kometen.mov --star-trails 30 --sky 0,0,1,0.6   # Spuren, die nach 30 Bildern verblassen
```
Die Spuren entstehen nur im Himmel, den Lapsewerk im ersten Bild findet (dem Horizont entlang, auch hinter Bergen);
findet es keinen (etwa wenn eine Stadt das Land so hell und glatt macht wie den Himmel), im Rechteck von `--sky` oder
im ganzen Bild. Die Zeile „frame stage“ sagt, welches. Schwenkt die Kamera oder wird sie den Sternen nachgeführt,
liegt der Himmel in späteren Bildern woanders, und der Vordergrund wandert in den Himmel des ersten Bildes. Lapsewerk
erkennt das vor dem Rendern: Die Spuren bleiben dann zusätzlich innerhalb von `--sky` (in der App: Regler „Himmel
(Anteil oben)“, der dafür freigegeben wird). Ohne `--sky` warnt das Protokoll. Im Vordergrund sieht man jedes Bild, wie es ist. In die
Spur kommt nur, was deutlich über dem Himmel steht und im Bild davor nah dabei schon ähnlich hell war: das Rauschen
hebt den Himmel nicht an, und Flugzeuge oder Scheinwerfer, die von Bild zu Bild weit springen, ziehen keine Striche.

**Verwackelt, z. B. bei Wind:** `--stabilize`. Das Bild wird 4 % größer gerendert und gegen das Wackeln verschoben. Bei Videos unter 2160 px an der langen Seite verschiebt Lapsewerk dabei von selbst um Bruchteile eines Pixels, damit kein halber Pixel Ruck stehen bleibt.

**Lebendiger Look:** `--lively` (in der App Schritt 4, bei *Automatisch* von selbst an). Lapsewerk sieht sich die Serie klein an und passt Tiefen, Lichter, Kontrast und Farbe an das Licht der Aufnahme an, wo es geht Himmel und Landschaft getrennt. Die Werte wandern weich mit, wenn es Abend oder Morgen wird. Wolken und Lampen, die dadurch ausbrennen würden, nimmt es zurück, und in dunklen Nächten glättet es die bunten Rauschpunkte. Der Look gilt nur, solange kein Keyframe von Hand bearbeitet ist, und nicht in HDR. Zu sehen ist er in der Vorschau des Films und im Export, nicht in den Reglern der Keyframes. Wer mehr will, bearbeitet die Keyframes selbst; dann gilt nur das.

**Sensorstaub (dunkle Flecken im Himmel):** `--dust`. Das entfernt alle gefundenen Flecken, auch schwache. Mit `--clear-dust` (in der App: „Nur deutlich sichtbare Flecken“) bleiben alle stehen, die im Film kaum auffallen oder zum Motiv gehören könnten, etwa ein dunkler Stein im Schnee. Die App sucht auch bei ausgeschaltetem Schalter einmal nach Staub und meldet deutlich sichtbare Flecken schon in Schritt 2 unter „Hinweise“ und wieder unter der Vorschau. „Einschalten“ entfernt genau diese.

**Blitz, Scheinwerfer, fehlende Bilder:** `--replace-outliers` ersetzt Einzelbilder, die heller oder dunkler als
ihre Nachbarn sind, `--fill-gaps` füllt Pausen der Aufnahme (bis 12 Bilder) mit Überblendungen. `lapsewerk analyze`
zeigt unter `quality:`, was es gefunden hat, auch ausgebrannte Lichter.

**Zwischenbilder (flüssiger oder Zeitlupe):** `--tween 1` (bis 3) rechnet zwischen je zwei Aufnahmen Bilder entlang der
Bewegung (optischer Fluss). Das Video wird doppelt (bis viermal) so lang, oder bei doppelter Bildrate gleich lang und
flüssiger. Wo die Bewegung nicht eindeutig ist, wird weich überblendet. Auch Lücken in der Aufnahme (`--fill-gaps`)
und ersetzte Einzelbilder werden so gefüllt. In der App: Feinschliff → *Zwischenbilder*.

**Weichere Bewegung (Wolken, Autos):** `--blend 3` mischt jedes Bild mit seinen Nachbarn. Das ergibt Bewegungsunschärfe.

**Hochkant für Handy und Social Media:** Bei Hochkant-Bildern wird das Video automatisch hochkant (in der App zeigen
die Format-Karten dann gleich die gedrehten Maße). Den Ausschnitt verschiebst du mit `--position 0.5,1`, das zeigt den
unteren Teil. In der Kommandozeile dreht `--fit-orientation` eine quer angegebene Größe; ohne sagt Lapsewerk, wie viel
der Höhe bleibt.

**Zuschnitt aus der XMP:** Wie in verbreiteten Zeitraffer-Programmen wandert der Zuschnitt von einem Keyframe zum nächsten (Kanten und
Begradigung, Bild für Bild), und jedes Bild wird mittig auf die Form des Videos zugeschnitten. Auch ein im Raw-Programm
ausgeschalteter Zuschnitt (`HasCrop` aus, Werte noch in der XMP) zählt dabei, wie dort üblich.

**Kamerafahrt:** `--move-from X,Y,ZOOM --move-to X,Y,ZOOM` fährt vom ersten zum letzten Bild weich von einem Ausschnitt
zum anderen. X und Y wie bei `--position`, ZOOM von 1 (ganzes Bild) bis 2 (halb so breit). Beispiel, langsam auf die
rechte obere Ecke zu: `--move-from 0.5,0.5,1 --move-to 0.8,0.3,1.5`. Gerendert wird entsprechend größer, damit nichts
unscharf wird.

**Bildfolge statt Videodatei (jedes System, Schnittprogramme):** `--sequence --out ORDNER` schreibt jedes Videobild als
16-Bit-TIFF (`ORDNER/ORDNER_000001.tif` …; mit `--name SHOT010_v001`, in der App „Name der Bilder“, heißen sie
`SHOT010_v001_000001.tif`; Fortsetzen, Ersetzen und `lapsewerk verify` behalten den Namen, ein anderer Name über
vorhandenen Bildern wird abgelehnt), mit derselben Kennlinie wie das Video (sRGB, Rec. 709 oder HDR). Das geht
auch unter Windows und Linux und lässt sich in DaVinci Resolve, Premiere oder After Effects als Sequenz importieren.
Bricht ein langer Render ab, macht `--resume` nach dem letzten fertigen Bild weiter (ohne Entrauschen, Überblenden,
Stern-Werkzeuge, Reparaturen und Zwischenbilder, die Nachbarbilder brauchen). In der App: Export → *Erweitert* →
*Als Bildfolge*.

TIFF-Bildfolgen tragen ein Farbprofil (sRGB oder Rec. 709 mit Gamma 2,4); HDR-TIFF (PQ/HLG) ein Rec.-2020-Profil
mit CICP-Kennung (ICC 4.4), an der HDR-fähige Programme die Kennlinie erkennen. Programme ohne HDR zeigen sie mit
SDR-Weiß als Weiß und abgeschnittenen Spitzlichtern. Schnittprogramme lesen solche Profile meist nicht: dort die
Kennlinie beim Import selbst wählen. Ein Fortsetzen
(`--resume`) prüft, ob die Bilder im Ordner mit denselben Einstellungen entstanden sind, und rechnet beschädigte letzte
Bilder neu; `--overwrite` löscht vorher die alten Bilder der Folge.

**DPX und OpenEXR fürs Grading:** `--frames dpx` schreibt 10-Bit-DPX mit der Kennlinie des Videos (Rec. 709 ist im
Kopf vermerkt), `--frames exr` OpenEXR in Halbgleitkomma und linearem Licht (SDR-Weiß = 1,0; bei HDR liegen die
Lichter darüber, Primärfarben Rec. 2020, sonst Rec. 709). Das lineare Licht der EXR ist *Display-Licht*: die
fertig entwickelten Bilder mit ihrer Kennlinie zurückgerechnet, kein Szenenlicht wie aus einer Kamera; SDR-EXR
reichen deshalb nur bis 1,0 und sind dort abgeschnitten wie das 16-Bit-TIFF – sie haben also nicht mehr Reserve fürs
Grading als TIFF (für Reserven über Weiß, z. B. einen satten Himmel: `--hdr pq`). Beide liest ffmpeg zurück; in der App: Export → *Erweitert* → *Dateiformat* (DPX und
EXR dort standardmäßig in Rec. 709). Neben jeder fertigen Bildfolge liegt `INFO.txt` mit Dateien, Format, Größe,
Bildrate, Timecode von–bis, Kennlinie, Primärfarben und Wertebereich – fürs Schnitt- oder Grading-Team. Dazu
nennt sie Reparaturen, jeden Lauf, dessen Bilder darin stecken (nach einem Fortsetzen auch den früheren), Objektiv
und Korrektur (`lens`), den Grund-Look, die Ausgabeschärfung (`sharpen`), Farben am Anschlag (`colour`) und den
Befehl zum Nachrendern; die Zeile `program` nennt Lapsewerk- und LightCraft-Stand. Daneben liegt `SHA256SUMS.txt` mit der Prüfsumme jedes Bildes (beim Schreiben berechnet);
der Empfänger prüft die Lieferung mit `sha256sum -c SHA256SUMS.txt` (macOS: `shasum -a 256 -c SHA256SUMS.txt`) oder
`lapsewerk verify ORDNER`, das jedes abweichende Bild beim Namen nennt. `verify` endet mit 0, wenn alles stimmt, und
mit 1 bei einer Abweichung oder einer Folge, die nicht zu Ende geschrieben ist (abgebrochen, oder INFO.txt fehlt):
dann schließt `render … --resume` sie ab. In der App macht dasselbe **„Lieferung
prüfen“** in Schritt 6 (auch vor einem neuen Export und bei einem abgebrochenen, dann mit den beim Schreiben
notierten Prüfsummen). Geänderte, gekürzte oder fehlende Bilder macht **„Fortsetzen“** neu; die heilen Bilder danach
bleiben. Ein Bild, das jemand bearbeitet hat (etwa eine Retusche), wird dabei nicht überschrieben, sondern als
`NAME.tif.kept` beiseitegelegt: Es gehört nicht zur Lieferung, INFO.txt und `verify` nennen es („set aside“), die App sagt es gelb in Schritt 6, und
wer die Retusche behalten will, nimmt sie von dort.

**Korn beim starken Aufhellen:** Wer im Grading eine Blende und mehr aufhellt, sieht feines Korn in glatten Flächen
(Himmel, Wasser). `--denoise 2` beim Export glättet es (nicht zusammen mit `--resume`).

Die Kommandozeile endet mit **0**, wenn alles gelungen ist, mit **1** bei einem Fehler (die Meldung steht davor)
und mit **130**, wenn sie mit Strg-C oder `kill` abgebrochen wurde; die Bilder bis dahin bleiben, `--resume`
setzt fort.

**Helligkeit von Hand formen:** In Schritt 4 unter „Helligkeit von Hand formen“
zeigt die orange Kurve, wie hell das Video wird. Ein Klick setzt einen Punkt, Ziehen macht das Video dort heller
oder dunkler, ein Doppelklick entfernt den Punkt; dazwischen geht es weich über. Kommandozeile:
`--brightness 1:0,300:+0.8,600:+0.3` (Bild:Blenden, Bilder ab 1). Die Form kommt nach Deflicker und Tag↔Nacht
dazu, wird also nicht weggeglättet.

**Schwarz bleibt schwarz:** Wird ein Bild heller gezeigt als aufgenommen (Tag↔Nacht, ausgeglichene
Belichtungssprünge), nimmt Lapsewerk die Anhebung des Schwarz wieder zurück (`--no-hold-blacks` schaltet das ab).
Eine Aufhellung, die du mit der Handkurve selbst ziehst, bleibt dabei unangetastet: Sie hellt auch die Schatten auf.

**Ordner mit mehreren Serien:**
```sh
lapsewerk series ORDNER                          # welche Serien liegen darin?
lapsewerk render ORDNER --series 2 --out b.mov   # nur die zweite
```

**Mehrere Serien in einem Film:** Optionen vor dem ersten `--scene` gelten für den ganzen Film, die danach für diese Serie.
```sh
lapsewerk film --out film.mov --transition 1 --fade-in 1 --fade-out 2 --scene ABEND --from-project --scene NACHT --denoise 2
```

**Finsternis, Mond oder Sonne mit Teleobjektiv** (in Erprobung):
```sh
lapsewerk render ORDNER --hold-disc --out mond.mov
```

**Speicherplatz:** Vor dem Export schätzt Lapsewerk den Platzbedarf und bricht ab, wenn er am Ziel nicht reicht
(Kommandozeile sofort, vor dem Messen; `--no-space-check` rendert trotzdem).

**Warteschlange (App):** Im Export „In die Warteschlange“ reiht den Export mit den Einstellungen von jetzt ein. Die
Exporte laufen im Hintergrund nacheinander (über das Programm `lapsewerk` neben der App), während man an diesem oder
einem anderen Projekt weiterarbeitet; Fortschritt, Abbrechen und „Im Ordner zeigen“ stehen im Export und auf der
Startseite. Schließt man die App, wird der laufende Export abgebrochen. Beim nächsten Start stehen die nicht fertigen
Exporte wieder da: der abgebrochene mit *Fortsetzen* (Bildfolge) oder *Neu rendern (ersetzt)*, die wartenden als „vom letzten
Mal“ mit *Starten*. Von selbst startet keiner.

**Timecode:** `--timecode 01:00:00:00` legt in Videodateien (Mac) eine Timecode-Spur an, die dort beginnt (mit `;`
als Drop-Frame bei 29,97/59,94), und schreibt bei DPX- und EXR-Bildfolgen den Timecode jedes Bildes und die Bildrate in den Dateikopf
(für den Conform in Resolve). TIFF kennt keinen Timecode. Am Ende steht im Protokoll eine Zeile `delivery:` mit Codec,
Größe, Bildrate, Timecode vom ersten bis zum letzten Bild (Drop-Frame oder nicht) und Kennlinie; die App zeigt
dasselbe nach dem Export unter „Lieferangaben“. Mit Timecode und sRGB weisen beide darauf hin, dass Schnitt und
Sender meist Rec. 709 erwarten (`--transfer rec709`, in der App „Rec. 709“ unter *Erweitert*).

**HDR10-Lichtwerte:** Bei PQ misst Lapsewerk beim Rendern MaxCLL (hellster Bildpunkt) und MaxFALL (hellstes
Bilddurchschnitt) und gibt sie am Ende aus. In HEVC-Videos (Mac) werden sie in die Datei geschrieben (`clli`-Box);
bei Bildfolgen gibt man sie im Grading- oder Ausspielprogramm ein.

**Klein zum Teilen:** `--codec hevc --size 1920x1080`.

**HDR-Video:**
```sh
lapsewerk render ORDNER --out hdr.mov --hdr pq --codec hevc     # HDR10, z. B. für YouTube oder Apple TV
lapsewerk render ORDNER --out hlg.mov --hdr hlg                 # HLG, sieht auch auf normalen Bildschirmen gut aus
```
`--hdr-peak 3` legt fest, wie viele Blendenstufen die Lichter über Weiß reichen dürfen. Für PQ sind höchstens 5
möglich, für HLG höchstens 2,3. HEVC mit PQ bekommt HDR10-Metadaten, an denen Fernseher und YouTube die Lichter
ausrichten. Ein heller blauer Himmel kann in HDR deutlich blauer aussehen als in der normalen Fassung, weil Blau dort nicht
am Anschlag endet. Wer beide Fassungen abgibt, vergleicht sie am besten vorher.

## Alle Optionen

| Option | Wirkung |
|---|---|
| `--csv DATEI.csv` | alle Messwerte je Bild als Tabelle (Excel, Numbers) |
| `--look N` / `--per-frame-look` | ein Kamera-Look (von Bild N) für alle Bilder / jedes Bild mit eigenem Look |
| `--keep-hot-pixels` | Hotpixel nicht reparieren (sonst werden sie gefunden und entfernt) |
| `--sharpen F` | das fertige Video in seiner Größe nachschärfen (0–2; die App nimmt 0,3) – nur Kanten, an den Nachbarpixeln begrenzt: Rauschen, Himmel und Sterne bleiben ruhig |
| `--sharpen-night F` | mit `--sharpen`: die Stärke im dunkelsten Bild; dazwischen folgt die Schärfung dem Licht der Szene (Tag bis Nacht: `--sharpen 0.3 --sharpen-night 0.1`, wie die App) |
| `--lens-vignette` | mit Objektivprofil aus der Datenbank auch die Randabdunklung ausgleichen (sonst nur die Verzeichnung) |
| `--wb-smooth on\|off\|auto` | Farbflackern glätten: springt der Weißabgleich von Bild zu Bild (automatischer Weißabgleich der Kamera), werden Farbtemperatur und Tönung über etwa 2 s Film ausgeglichen. `auto` (Standard): nur wenn er springt; `off`: jedes Bild mit seinem eigenen Weißabgleich. Das Protokoll sagt es in der Zeile `white balance:`; ohne XMP-Dateien gilt der Weißabgleich des ersten Fotos für alle Bilder („fixed, nothing to smooth“) |
| `--camera-profile NAME` | alle Bilder mit einem installierten Farbprofil entwickeln statt mit dem Kamera-Look (ein DCP-Profil oder ein XMP-Profil der Raw-Software, das auf einem DCP-Profil aufbaut): der Name wie in der Liste (Groß-/Kleinschreibung egal) oder der Pfad einer `.dcp`- bzw. Profil-`.xmp`-Datei; `camera-look`: der Kamera-Look (auch gegen das Profil eines Projekts bei `--from-project`) |
| `--camera-profiles` | die für die Kamera der Serie installierten Farbprofile auflisten und enden, ohne zu rendern: `lapsewerk --camera-profiles ORDNER` (oder `lapsewerk analyze ORDNER --camera-profiles`) |
| `--skip-foreign on\|off\|auto` | fremde Fotos in der Serie: aufgenommen zu einer anderen Zeit (anderer Tag, eine andere Aufnahme mit denselben Dateinummern) oder mit einer anderen Kamera oder einem anderen Objektiv. `auto` (Standard): die zeitlich unpassenden werden weggelassen und im Protokoll genannt (`foreign photos: …`), die nur mit anderer Kamera oder anderem Objektiv (ihre Zeit passt, vielleicht gewollt) genannt und behalten; `on`: alle gefundenen weglassen; `off`: alle behalten, nur nennen. Ein weggelassenes Foto zählt nirgends mit (Entflackern, Keyframes, Weißabgleich, Filmlänge), Bildnummern zählen ohne es. `--from-project` übernimmt die Wahl aus der App; ein Projekt aus 0.4.2 oder älter behält sie (`off`, mit Hinweis), weil seine Bildnummern mit ihnen zählen. Hat nur `lapsewerk import` aus 0.4.2 das Projekt angelegt (mit ihnen in der Bildliste), lässt `auto` sie weg und das Protokoll sagt, ab welchem Bild die Nummern kleiner sind als in dieser Liste: Ein Skript aus der Zeit mit `--replace-frames` oder `--brightness` braucht dann `--skip-foreign off`. Als fremd gilt höchstens jedes 20. Foto (mindestens 3); mehr, die abweichen, gelten als zweite Serie: genannt, nie weggelassen. Auch `lapsewerk import` nennt sie und nimmt die weggelassenen nicht ins Projekt auf. Die Originale bleiben unverändert |
| `--skip-first N` / `--skip-last N` | die ersten / letzten N Fotos des Ordners weglassen (Probeaufnahmen); Bildnummern zählen dann ab dem ersten behaltenen Foto. Lapsewerk schlägt das vor („tip: … test shots?“), wenn Fotos am Anfang oder Ende durch eine lange Pause vom Rest getrennt sind; die App bietet in Schritt 1 „Weglassen“ an |
| `--reference X,Y,B,H` | Deflicker misst nur in diesem Bildteil |
| `--size BxH` | Videogröße (Standard 3840×2160) |
| `--position X,Y` | wo der Ausschnitt im Bild sitzt (0,5,0,5 = Mitte) |
| `--move-from X,Y,Z`, `--move-to X,Y,Z` | Kamerafahrt: Ausschnitt und Zoom (1–2) am Anfang und am Ende |
| `--from-project` | die Einstellungen der App für diesen Ordner (weitere Optionen gelten zusätzlich) |
| `--fit-orientation` | mit `--size`: bei Hochkant-Bildern die Größe hochkant drehen |
| `--replace-frames 13,20` | diese Bilder durch ihre Nachbarn ersetzen (wie von Hand in der App markiert) |
| `--subpixel` | mit `--stabilize`: um Bruchteile eines Pixels verschieben (ruhiger, minimal weicher); unter 2160 px an der langen Seite von selbst |
| `--fps 25` | Bildrate (auch 29.97, 30000/1001) |
| `--codec …` | prores422hq (Standard), prores422, prores4444, hevc |
| `--transfer srgb\|rec709` | Kennlinie: rec709 = Sendemaster (Gamma 2,4, Standard bei ProRes), srgb = Web und Apple (Standard bei HEVC) |
| `--hdr pq\|hlg`, `--hdr-peak EV` | HDR-Video |
| `--deflicker N` | Glättung des Deflickers in Bildern (Standard 8, mehr = ruhiger, 0 = aus) |
| `--passes 1\|2` | 2 (Standard): ein zweiter Messdurchgang am fertig korrigierten Bild |
| `--verify` | am Ende nachmessen, wie viel Flackern übrig ist (ohne Entrauschen, Überblenden und Himmelsarbeit; das steht dann dabei) |
| `--regional 6x4` | regionaler Deflicker in Kacheln (experimentell; glättet auch echte Bewegung wie Wolken) |
| `--replace-outliers` | auffällige Einzelbilder (Blitz, Scheinwerfer) durch ihre Nachbarn ersetzen |
| `--fill-gaps` | Pausen der Aufnahme mit Zwischenbildern füllen |
| `--keep-light F` | Anteil des echten Lichtwechsels, der bleibt (Tag ↔ Nacht; die App nimmt 0,1) |
| `--auto-brightness` | zu dunkel gezeigte Serie einmal anheben (Tag auf Tageshelligkeit, Sternennacht mit dunklem Himmel) |
| `--base-look` | Grund-Look für unbearbeitete Keyframes (Tiefen auf, Lichter gehalten, nachts tiefere Schwarztöne) |
| `--lively` | lebendiger Look: Tiefe und Farbe passend zum Licht der Aufnahme (schließt `--base-look` ein) |
| `--no-lively` | mit `auto`: beim natürlichen Look bleiben |
| `--fit-orientation` | mit `--size`: quer angegebene Größe bei Hochkant-Bildern hochkant drehen |
| `--stabilize` | Verwacklung ausgleichen |
| `--hold-disc` | Sonne oder Mond suchen und im Video ruhig halten, so nah an `--position`, wie ihr Weg es zulässt (in Erprobung). Das Protokoll nennt die Stelle und die Bilder, in denen die Scheibe nicht ganz im Foto ist (`--skip-first` / `--skip-last` lässt sie weg). Nicht zusammen mit `--stabilize`, Kamerafahrt, Nachthimmel-Optionen und `--remove-…` |
| `--dust` | Sensorstaub entfernen, alle gefundenen Flecken |
| `--clear-dust` | nur Staubflecken entfernen, die im Film deutlich zu sehen sind (so macht es `lapsewerk auto`) |
| `--no-dust` | mit `auto`: keinen Staub entfernen |
| `--remove-trails moving\|all` | Spuren von Flugzeugen und Satelliten aus dem Nachthimmel nehmen; `moving`: nur, was im Bild davor oder danach weitergeht (eine Sternschnuppe bleibt), `all`: jede |
| `--remove-birds` | kleine dunkle Punkte (Vögel, Insekten) aus dem hellen Himmel nehmen (in Erprobung) |
| `--fade-in S`, `--fade-out S` | in S Sekunden aus dem Schwarz kommen, am Ende ins Schwarz gehen |
| `--series N\|FOTO` | nur eine Serie des Ordners: ihre Nummer aus `lapsewerk series` oder der Name eines Fotos daraus |
| `--denoise R` | zeitliches Entrauschen über R Bilder je Seite (1–4; 2 ist ein guter Anfang) |
| `--denoise-stars` | mit `--denoise`: dem drehenden Sternenhimmel folgen, bevor gemittelt wird (3 Bilder je Seite sind ein guter Anfang) |
| `--also ANGABEN` | eine weitere Ausgabe im selben Durchgang, mehrfach möglich: `size=BxH,position=X:Y,codec=C,bitrate=BPS,curve=srgb\|709,out=PFAD`; `out` steht am Ende, der Rest ist freiwillig; `codec=tiff`, `dpx` oder `exr` schreibt eine Bildfolge |
| `--tween N` | N Zwischenbilder entlang der Bewegung (1–3) |
| `--blend N` | Bewegungsunschärfe aus N Bildern (2–8) |
| `--light-pollution F`, `--sky X,Y,B,H` | Lichtverschmutzung entfernen |
| `--reduce-stars F` | Sterne abdunkeln |
| `--star-trails N` | Sternspuren (0 = endlos), nur im gefundenen Himmel |
| `--render-jobs N` | Bilder, die gleichzeitig entwickelt werden (Standard 2; jedes braucht etwa 2,5 GB) |
| `--sequence`, `--out ORDNER` | Bildfolge statt Videodatei (auf jedem System); der Ordner darf nicht der Fotoordner sein |
| `--name NAME` | Name der Bilder einer Bildfolge statt des Ordnernamens (A–Z, Ziffern, `-`, `_`, `.`) |
| `--frames tiff\|dpx\|exr` | Bildfolge als 16-Bit-TIFF (Standard), 10-Bit-DPX oder OpenEXR (linear, Halbgleitkomma) |
| `--resume` | abgebrochene Bildfolge mit denselben Einstellungen fortsetzen (bitgleich). Folgen eines anderen Programm- oder LightCraft-Stands (Zeile `program` in `INFO.txt`) werden nicht fortgesetzt: mit dem Programm von dort zu Ende rechnen oder überschreiben. |
| `--overwrite` | ein vorhandenes Video oder die Bilder eines früheren Exports ersetzen (fremde Dateien nie) |
| `--movie` | doch eine Videodatei (wenn das Projekt eine Bildfolge vorsieht) |
| `--timecode HH:MM:SS:FF` | Timecode des ersten Bildes (Videodatei am Mac, DPX/EXR); `HH:MM:SS;FF` = Drop-Frame bei 29,97/59,94 |
| `--brightness F:S,…` | Helligkeit von Hand formen: bei Bild F (ab 1) S Blenden heller (negativ: dunkler) |
| `--bitrate BPS` | HEVC-Datenrate (Standard 0,3 Bit je Pixel bei Full HD, 0,2 ab 4K, darunter bis 0,45) |
| `--denoise-tolerance T` | was beim Entrauschen als Rauschen gilt, in Vielfachen davon (Standard 1; 2 glättet mehr) |
| `--edge PX` | Größe der Messbilder (Standard 768) |
| `--jobs N` | Messungen gleichzeitig |
| `--no-space-check` | auch rendern, wenn das Ziel zu voll aussieht |

Grenzen: `--size` höchstens 16384 je Seite, 67 Megapixel und 8:1; `--fps` 1 bis 240.

## Wenn etwas nicht klappt

| Meldung | Bedeutung und Lösung |
|---|---|
| `exists (use --overwrite to replace it)` | Das Video gibt es schon. Anderen Namen wählen oder `--overwrite` anhängen. |
| `the same file as …` | Ein Bild liegt doppelt im Ordner (Kopie). Eine der beiden Dateien entfernen. |
| `frames of another shape …` | Einige Bilder sind anders zugeschnitten oder gedreht. In LightCraft gleich zuschneiden oder die Bilder herausnehmen. |
| `not in the project (added since the import)` | Seit dem Import kamen Bilder dazu. `lapsewerk import` noch einmal ausführen. |
| `is the photo folder itself` / `photos of a series` | Das Ziel einer Bildfolge ist ein Fotoordner. Einen eigenen Ordner wählen (z. B. `Lapsewerk-Export/Name`). |
| `files named like frames that Lapsewerk did not make` | Im Ziel liegen fremde Dateien mit Bildnamen. Sie bleiben unangetastet; einen leeren Ordner wählen. |
| `rendered with other settings` | Fortsetzen geht nur mit denselben Einstellungen, denselben Fotos (`--skip-first`/`--skip-last`, „Weglassen“) und denselben Objektivprofilen; die Meldung nennt, was sich unterscheidet. `--overwrite` statt `--resume`. |
| `another render (process N on this computer, since …) is writing into it` | Ein anderer Export schreibt gerade dorthin; genannt werden Prozess, Rechner und Startzeit. Warten. Die Sperre gilt vom Start an (auch während des Messens) und wird alle paar Minuten erneuert; die eines anderen Rechners, die 30 Minuten nicht erneuert wurde, gilt als liegengeblieben. Liegt sie nach einem Absturz noch da, die versteckte Datei `.lapsewerk-lock` im Zielordner löschen. |
| `more than fits in memory` | Die Videogröße passt nicht zur Form der Fotos und würde zu groß gerechnet. Eine Größe näher an der Fotoform wählen. |
| `is a system or home folder` | Das Ziel ist `/`, ein Systemordner oder der Benutzerordner selbst. Einen eigenen Ordner wählen. |
| `… is left from an earlier render that was killed` | Ein früheres Rendern wurde hart abgebrochen. Die genannte versteckte Datei löschen, wenn kein anderes Rendern läuft. |
| `video encoder helper: lapsewerk-encode is missing beside the program` | Am Mac: Das Hilfsprogramm zum Video-Schreiben fehlt neben `lapsewerk` (unvollständige oder beschädigte Installation). Lapsewerk neu installieren; auch über einen Link (Homebrew) findet `lapsewerk` es im App-Paket. `--sequence` (TIFF-Bildfolge) geht auch ohne. |
| `video encoder helper: movies are written on a Mac only` | Videodateien schreibt Lapsewerk nur am Mac (AVFoundation). Überall geht `--sequence` (TIFF-Bildfolge). |
| `foreign photos: … do not fit the series in time` | Fotos aus einer anderen Aufnahme liegen im Ordner (z. B. gleiche Dateinummern aus einer anderen Nacht). Sie werden weggelassen; `--skip-foreign off` behält sie, besser ist, sie aus dem Ordner zu nehmen. |
| `foreign photos: N of the M photos … too many to be stray photos` | Mehr als jedes 20. Foto weicht ab (anderer Tag, andere Kamera, anderes Objektiv): eher eine zweite Serie. Sie bleiben im Film; ist das nicht gewollt, die Fotos aus dem Ordner nehmen. |
| `the project holds N photo(s) that do not belong to the series … saved before Lapsewerk 0.4.3` | `--from-project` mit einem älteren Projekt: die fremden Fotos bleiben drin wie in dessen Video, damit Bildnummern (`--replace-frames`, `--brightness`) dieselben Fotos treffen. Zum Auslassen in der App *Auslassen* wählen (sie rechnet die Nummern um). |
| `JPEG/TIFF/HEIC beside their raws left out` | Kein Fehler: Bei RAW+JPEG werden nur die Raw-Dateien verwendet. |

## Für Entwickler: Dateileser prüfen

Der Fuzzer füttert die Dateileser mit beschädigten Dateien und meldet Abstürze. Mit eigenen Raw-Dateien prüft er auch
den Raw-Decoder:
```sh
mkdir ~/fuzz-seeds && cp ~/Bilder/Sequenz/DSC0001.ARW ~/fuzz-seeds/
cargo run --release -p lapsewerk-develop --example fuzz_readers -- 2000 1 --seeds ~/fuzz-seeds
```
Am Ende muss „0 panics“ stehen. Findet er etwas, legt er die auslösende Datei in den temporären Ordner und nennt den Pfad.
