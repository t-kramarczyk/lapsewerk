# Änderungen

## 0.4.8 (31.12.2026)

**Bitte vor dem Update lesen:** Einen angefangenen Bilderordner aus 0.4.7 setzt 0.4.8 nicht fort. Stell ihn noch mit 0.4.7 fertig oder beginne in einem
neuen Ordner neu. Deine Projekte bleiben erhalten.

- **Automatisch: Lebendiger Look.** Filme aus der Automatik wirken nicht mehr flach. Lapsewerk passt Tiefen, Lichter, Kontrast und Farbe an das Licht
  der Aufnahme an, Himmel und Landschaft getrennt, bei Tag anders als in der Dämmerung oder bei Sternen. Helle Wolken und Lampen
  behält es im Blick, damit sie nicht ausbrennen. Ein dunkler Sternenhimmel wird heller gezeigt, ohne dass bunte Rauschpunkte
  dazukommen; das feine Korn sieht man dadurch etwas mehr. *Natürlicher Look* am Ende macht den Film ohne den Look neu, *Lebendiger Look* wieder mit. Du findest
  den Schalter auch in Schritt 4. Hast du Fotos selbst bearbeitet, gilt nur deine Bearbeitung. In HDR gibt es den Look nicht. Eine
  Handbearbeitung kann mehr; der Look soll ein Ergebnis sein, das du gleich zeigen kannst. Die Automatik braucht damit etwas länger.
  Kommandozeile: `lapsewerk auto` macht es genauso, `--no-lively` schaltet es ab, `render --lively` schaltet es ein.
- **Automatisch: Staubflecken verschwinden.** Dunkle Flecken vom Staub auf dem Sensor, die im Film deutlich zu sehen sind, entfernt die Automatik jetzt
  selbst. Am Ende steht da, wie viele es waren, und *Staub nicht entfernen* macht den Film ohne diesen Eingriff neu. Schwache oder fragliche Flecken
  bleiben stehen. Serien, an denen du schon gearbeitet hast, behalten ihre Einstellungen. Die Suche dauert meist einige Sekunden.
  Kommandozeile: `lapsewerk auto` macht es genauso, `--no-dust` schaltet es ab.
- **Sensorstaub entfernen** (Schritt 4) hat dazu die Wahl „Nur deutlich sichtbare Flecken“ (`--clear-dust`). Der Schalter allein entfernt wie bisher alle
  gefundenen Flecken.
- **Ehrlicherer Staubhinweis:** Er zählt nur noch Flecken, die man im Film deutlich sieht. Bisher zählte er auch dunkle Stellen im Motiv mit, etwa in
  Mauern oder Felsen.
- **Behoben:** `lapsewerk auto --resume` setzt einen angefangenen Bilderordner jetzt fort. Bisher lehnte es ihn immer ab.
- **Behoben:** Hatte Lapsewerk selbst Keyframes angelegt und du hast sie danach bearbeitet, legte `lapsewerk auto` trotzdem den Grundlook darüber. Jetzt gilt
  deine Bearbeitung.
- **Abbrechen endet immer:** Reagiert das Schreibprogramm für den Film nicht mehr, wartet Lapsewerk nicht endlos, sondern beendet es, räumt die
  angefangene Datei weg und sagt es.

## 0.4.7 (31.12.2026)

Fünf neue Funktionen. Ohne sie bleibt jeder Film, wie er mit 0.4.6 war.

**Bitte vor dem Update lesen:** Einen angefangenen Bilderordner aus 0.4.6 setzt 0.4.7 nicht fort. Stell ihn noch mit 0.4.6 fertig oder beginne in einem
neuen Ordner neu. Deine Projekte bleiben erhalten.

- **Automatisch zum fertigen Film** (Startseite und Schritt 1, `lapsewerk auto`): Ordner wählen, und Lapsewerk macht den Rest. Es erkennt, ob die Serie bei
  Tag, bei Nacht oder über den Wechsel dazwischen entstand, und zeigt am Ende, was es gewählt hat. Danach kannst du alles ändern.
  Frühere Filme bleiben. Ersetzt wird ein Foto nur, wenn es sicher ein Blitz oder Scheinwerfer ist; die App nennt die Nummern und
  nimmt es auf Klick zurück. Von deinem Projekt übernimmt die App alle Einstellungen und merkt sich dort den neuen Filmnamen.
  `lapsewerk auto` ändert an Fotos, Keyframes und Projekt gar nichts.
- **Mehrere Formate in einem Durchgang** (Schritt 6 „+ Format“, `--also`): zum Beispiel quer und hochkant, jedes mit eigenem Ausschnitt. Die Fotos werden nur
  einmal gelesen. Das spart je nach Serie bis etwa ein Drittel der Zeit; bei aufwendigen Nachtserien kaum. Jedes Format ist genau so gut wie allein
  exportiert.
- **Ruhiger Sternenhimmel** (Schritt 4 „Rauschen entfernen“, dann „den Sternen folgen“, `--denoise-stars`): Lapsewerk legt die Bilder Stern auf Stern,
  bevor es das Rauschen mittelt. Schwache Sterne bleiben erhalten, Wolken und Landschaft verwischen nicht. Flackert der Himmel als
  Ganzes, wird auch das geglättet. Um helle Wolken kann ein leicht körniger Rand bleiben. Der Export dauert damit knapp doppelt so lange.
- **Sternschnuppen finden** (Schritt 4, `lapsewerk analyze --meteors`): listet mögliche Sternschnuppen mit Bild und Uhrzeit auf und setzt sie auf Wunsch zu
  einem Bild zusammen. Bitte ansehen: Manchmal ist es ein Satellit oder ein Flugzeug, und sehr schwache werden übersehen.
- **Hinweise zur Aufnahme** (Schritt 2): Lapsewerk sagt, wenn die Schärfe verrutscht, das Stativ angestoßen wurde oder einzelne Fotos
  unscharf sind. In Erprobung ist der Hinweis auf eine beschlagene Linse: Er ist nur mit künstlichem Beschlag geprüft, übersieht einen Teil und
  schweigt beim Wechsel zwischen Tag und Nacht. Am Film ändert sich dadurch nichts.
- **Behoben:** `--resume` rechnete bei einer Einblendung fertige schwarze Bilder noch einmal. Fehlt ein Bild in einem Ordner, neben dem ein
  Film mit entstand, ergänzt `--resume` jetzt nur das Bild und lässt den Film stehen.

## 0.4.6 (29.12.2026)

Vier neue Funktionen. Alle sind zuerst aus: Wer nichts einschaltet, bekommt denselben Film wie mit 0.4.5.

**Bitte vor dem Update lesen:** Einen angefangenen Bilderordner aus 0.4.5 setzt 0.4.6 nicht fort. Stell ihn noch mit 0.4.5 fertig oder beginne in einem
neuen Ordner neu. Deine Projekte bleiben erhalten.

- **Flugzeuge und Satelliten entfernen** (Schritt 4, `--remove-trails`): nimmt Lichtspuren aus dem Nachthimmel. Ersetzt wird nur die Spur
  selbst, aus den Bildern davor und danach. Was nur in einem Bild aufleuchtet, bleibt stehen, denn das kann eine Sternschnuppe sein.
  Sehr schwache Spuren können übrig bleiben. Dazu **Vögel und Insekten entfernen** (`--remove-birds`, in Erprobung) für kleine dunkle Punkte im
  hellen Himmel, bisher nur mit künstlich eingesetzten Vögeln geprüft.
- **Mehrere Serien in einem Film** (Schritt 6 „Zum gemeinsamen Film hinzufügen“, `lapsewerk film`): Projekte hintereinander, mit hartem Schnitt oder
  weichem Übergang. Jede Serie behält ihre Einstellungen. Auch ein einzelner Film kann jetzt aus dem Schwarz kommen und im
  Schwarz enden.
- **Ordner mit mehreren Serien** (Schritt 1, `lapsewerk series`): Lapsewerk zeigt, welche Serien in einem gemischten Ordner liegen, und du
  wählst eine (oder ausdrücklich alle Fotos). Keine Datei wird verschoben.
- **Sonne oder Mond ruhig halten** (Schritt 4, `--hold-disc`, in Erprobung): Die Scheibe bleibt im Video an ihrem Platz, auch als
  Sichel, bei Belichtungssprüngen und hinter kurzen Wolken. Auch die Helligkeit der Scheibe wird geglättet. Ist sie am Anfang
  oder Ende nicht ganz im Foto, nennt Lapsewerk die Bilder und lässt sie auf Klick weg. Geprüft mit echten Mondfotos. Finsternisse sind bisher nur mit
  künstlichen Bildern geprüft.
- **Behoben:** Wer in der App „Verwacklung ausgleichen“ erst nach der Analyse einschaltete, bekam den Film ohne
  Ausgleich, bis das Projekt neu geöffnet wurde. Jetzt misst Lapsewerk die Bewegung vor dem Rechnen nach.
- **Behoben:** Entstand während des Exports eine andere Datei mit demselben Namen, ersetzte die App sie ungefragt. Jetzt bleibt sie, dein Film
  bekommt einen freien Namen, und die App sagt dir welchen.

## 0.4.5 (27.12.2026)

Der Film zeigt jetzt das ganze Foto bis an den Rand, und einige Tagserien mit Farbprofil werden heller.

**Bitte vor dem Update lesen:** Der Bildausschnitt ändert sich ein wenig. Stell einen angefangenen Film deshalb am besten mit 0.4.4 fertig.
Einen angefangenen Bilderordner aus 0.4.4 setzt 0.4.5 nicht fort, damit keine zwei Ausschnitte in einem Film landen. Willst du mit 0.4.5
weitermachen, beginne in einem neuen Ordner neu. Die App sagt es dir jetzt in Schritt 6.

- **Kein abgeschnittener Rand mehr:** Bisher fehlte im Film rundum ein schmaler Streifen des Fotos, bei 4K knapp 1 % der Bildbreite, bei kleinen
  Filmen bis 1,7 %. Jetzt reicht der Film bis an den Fotorand; nur was für das Seitenverhältnis weg muss, fällt weg. Mit
  Stabilisierung und bei einer Kamerafahrt mit Zoom bleibt es wie bisher, weil Lapsewerk dort Platz zum Verschieben braucht.
- **Tagserien mit Farbprofil heller:** Bringt ein Farbprofil seine eigene Helligkeitskurve mit (zum Beispiel „Camera Standard“), kamen Keyframes aus
  einem anderen Raw-Programm zu dunkel heraus. Für die Sony A6100, A6400, A6600 und ZV-E10 entwickelt Lapsewerk sie jetzt etwas
  heller (eine Achtelblende). In zwei Tagserien liegt der Film damit näher am fertigen Vergleichsbild (Farbabstand ΔE gegenüber 0.4.4:
  6,1 auf 4,2 und 10,6 auf 9,6; kleiner ist besser, ein Teil davon kommt vom neuen Rand). Die Farben schwanken von Bild zu Bild dafür um
  etwa 4 % mehr, nach den Messwerten zu wenig, um es zu sehen. Andere Kameras und andere Profile bleiben unverändert.
- **Schneller:** Filme mit 4K werden auf dem Testrechner (Mac) etwa doppelt so schnell fertig (0,7 statt 1,4 Sekunden je Bild, gemessen an 60 Fotos
  mit Keyframe; ohne Keyframes ist der Gewinn kleiner). Dahinter steckt ein neuer Stand von LightCraft, das die Fotos entwickelt. Die Bilder
  bleiben gleich; nur in einer von 16 Testserien, vor Sonnenaufgang, werden einzelne Fotos etwas dunkler.
- **Himmelmaske bei bewegter Kamera:** Der Hinweis in Schritt 5 nennt jetzt die Fotos, in denen du den Himmel ansehen solltest, und Knöpfe führen
  direkt dorthin. Geh den ganzen Bereich durch, er reicht etwas über die Bewegung hinaus. Im Protokoll stehen dieselben Bildnummern.

## 0.4.4 (26.12.2026)

Wer seine Keyframes in einem anderen Raw-Programm bearbeitet, bekommt jetzt einen Film, der dessen Bild näher kommt, am
deutlichsten mit dem Farbprofil deiner Keyframes (Schritt 4, „Dieses Profil nehmen“; bei Nachtserien bleibt der Kamera-Look empfohlen). Himmel und
Wolken behalten in fast allen Serien eher die Farbe, die du eingestellt hast, und ein maskierter Himmel springt bei stehender
Kamera nicht mehr. Ändern kann sich ein Film außerdem mit einem gewählten Farbprofil oder einer Himmelmaske, sonst
sieht er in aller Regel aus wie bisher.

**Bitte vor dem Update lesen:** Bestehende Projekte mit Keyframes aus einem anderen Raw-Programm sehen mit 0.4.4 etwas anders aus.
Stell eine laufende Lieferung deshalb am besten mit 0.4.3 fertig. App und Kommandozeile sagen es beim ersten Öffnen einmal. Am
deutlichsten ist der Unterschied bei HDR-Filmen: Mit angehobenen Tiefen werden die dunkelsten Bereiche dort um eine bis
mehrere Blenden heller. Das ist richtig so, 0.4.3 zeigte sie zu dunkel.

**Nicht alles wird besser:** In einer Serie wird der Wald nach Sonnenaufgang etwas dunkler, und in einer Tagserie bekommt der Himmel
einen leichten Türkiston.

- **Farben näher an anderen Raw-Programmen:** Gemessen an Einzelbildern aus 16 Serien, deren Keyframes aus einem anderen
  Raw-Programm stammen, im Vergleich mit dessen fertigen Bildern. Der Farbabstand (ΔE, kleiner ist besser) sank im Mittel von
  9,3 auf 8,0. Am meisten gewinnen eine Nachtserie mit Weißabgleich „Automatisch“ (12,5 auf 7,8) und eine Tagserie mit weit
  verstelltem Weißabgleich (17,5 auf 10,6; sie bleibt damit deutlich entfernt). Zwei Serien liegen etwas weiter weg
  als vorher: eine bei Tag (6,1 statt 5,8), eine bei Nacht (13,5 statt 13,2). Behoben sind:
  - **Weißabgleich „Automatisch“:** Steht in der XMP-Datei neben „Automatisch“ die ermittelte Farbtemperatur, nimmt
    Lapsewerk jetzt genau diese. Vorher zählte sie nicht, und die Farben sprangen mit dem Weißabgleich der Kamera – Wolken
    wurden in einzelnen Bildern grünlich statt warm. Steht in jedem Foto eine andere Temperatur, gleicht Lapsewerk sie wie bisher
    über etwa zwei Sekunden Film aus, damit die Farben nicht flackern.
  - **Aufhellende Vignette:** Eine positive Vignette legte einen weißlichen Schleier über dunkle Ecken. Jetzt hellt sie auf,
    ohne Schwarz anzuheben.
  - **Negative Tiefen** verdunkelten sehr dunkle Nachtbilder zu stark und wirken dort jetzt halb so stark.
  - **Positive Tiefen** hoben die dunkelsten Bereiche um bis zu 2 Blenden zusätzlich an; das war an nur einer Serie
    eingestellt und für andere Nachtserien zu viel. Jetzt sind es bis zu 1,6 Blenden.
  - **Kameraprofil und Weißabgleich:** Ein Kameraprofil verschiebt einzelne Farbtöne nach einer Tabelle. Lapsewerk wandte
    sie bisher auf die Farben an, wie die Kamera sie aufgenommen hatte, und stellte den gewünschten Weißabgleich erst danach
    ein. Lagen beide weit auseinander, konnte blauer Himmel lila werden. Jetzt kommt zuerst der Weißabgleich, dann die Tabelle –
    für ein gewähltes Profil und für das Profil, das eine DNG-Datei selbst mitbringt.
- **Himmelmaske ohne Farbsprünge:** Lapsewerk suchte den Himmel bisher in jedem Bild für sich. Eine dunkle
  Wolkenbank über dem Horizont zählte dann mal als Himmel, im nächsten Bild als Land, und die Bearbeitung der Maske
  sprang dort an und aus. Steht die Kamera still, mittelt Lapsewerk den Himmel jetzt über rund zwei Sekunden Film; das
  Farbflackern einer Testserie mit Himmelmaske sank dadurch in der Dämmerung von 0,53 auf 0,45 ΔE. Bewegt sich die Kamera,
  behält jedes Bild seinen eigenen Himmel wie bisher; die Maske kann dann in hellen Wolken Flecken haben. App und Protokoll raten
  in diesem Fall, den Himmel zu prüfen und sonst einen Verlauf zu nehmen. Beginnt oder endet eine Bewegung mitten in der Serie,
  geht das eine allmählich in das andere über.
- **Vorschau so hell wie der Film:** Bei Keyframes aus einer anderen Raw-Software zeigte die Vorschau dunkle Bereiche
  mit angehobenen Tiefen zu dunkel. Der normale Film war richtig. HDR-Filme hatten denselben Fehler: Die dunkelsten
  Bereiche waren dort 1 bis etwa 4 Blenden dunkler als im normalen Film und sind jetzt gleich hell.
- **Unlesbare XMP-Dateien:** Eine beschädigte oder leere XMP-Datei zählte als Keyframe mit Standardwerten, und das Bild sprang im
  Film heraus. Jetzt zählt sie nicht: Das Bild wird aus den Nachbar-Keyframes übergeblendet. App und Protokoll nennen es, die
  Datei bleibt unverändert.
- **Unmögliche Farbtemperatur:** Steht in einer XMP-Datei eine Temperatur, die es nicht gibt (0, keine Zahl, außerhalb von 2000 bis
  50000 K), wurde das Bild blau. Jetzt gilt dort der Weißabgleich der Kamera, *Farbflackern
  glätten* gleicht ihn an die Nachbarbilder an, und Lapsewerk meldet es.
- **Klarere Texte in der App:** Schritt 4 widerspricht sich beim Farbprofil nicht mehr, Schritt 3 sagt, dass die Bilder dort noch
  ohne Helligkeitsausgleich zu sehen sind, und Schritt 1 zählt eingefügte Bilder überall gleich.

## 0.4.3 (24.12.2026)

- **Fremde Fotos in der Serie:** Lagen Fotos einer anderen Aufnahme im Ordner – etwa aus einer anderen Nacht mit
  denselben Dateinummern –, blitzten sie im Film als fremde Bilder auf. Lapsewerk erkennt sie jetzt beim Öffnen an
  der Aufnahmezeit, die nicht in den Ablauf der Serie passt (anderer Tag, weit außerhalb, ein Sprung zurück und wieder
  vor; gemessen am typischen Intervall, sodass Pausen, ein geändertes Intervall, Serien über Mitternacht, nach dem
  Überlauf der Dateinummern vertauschte Fotos und mehrere ganze Nächte in einem Ordner nicht stören), sowie an einer
  anderen Kamera oder einem anderen Objektiv – nie an der Belichtung. Die App sagt es in Schritt 1 mit Datum und
  Dateinamen („3 Fotos passen zeitlich nicht in die Serie (aufgenommen am 12.09.2024)“). Die Kommandozeile nennt sie
  in der Zeile `foreign photos:` und lässt die zeitlich unpassenden standardmäßig weg (`--skip-foreign on|off|auto`):
  Ein Export soll keinen Film mit fremden Bildern liefern, das Protokoll nennt jedes ausgelassene Foto, und
  `--skip-foreign off` holt sie zurück; Fotos, deren Zeit passt und die nur von einer anderen Kamera oder mit einem
  anderen Objektiv stammen, nennt `auto` nur. Die App macht es genauso, solange in Schritt 1 nichts gewählt ist: Der
  Hinweis bleibt stehen, *Behalten* holt die Fotos zurück, und Schritt 6 sagt beim Export noch einmal, wie viele
  fremde Fotos ausgelassen oder behalten sind; App, gespeicherter Befehl und `--from-project` rechnen dieselben
  Bilder. Ein Projekt aus 0.4.2 oder älter hatte die fremden Fotos im Film, und was es nach Bildnummer festlegt
  (`--replace-frames`, `--brightness`, automatische Keyframes) zählt mit ihnen: App und `--from-project` behalten
  sie dort deshalb (`off`) und sagen es, statt die Nummern still auf andere Fotos rutschen zu lassen; *Auslassen* in
  der App lässt diese Angaben mit ihrem Foto wandern. `lapsewerk import` erkennt die fremden Fotos jetzt ebenso und
  nimmt die weggelassenen nicht ins Projekt auf (vorher meldete es sie nur als „out of order“). Als fremd gilt
  höchstens jedes 20. Foto (mindestens 3); weichen mehr ab – etwa 20 Fotos von einem anderen Tag oder mit einem
  anderen Objektiv –, ist das eher eine zweite Serie: Protokoll und Schritt 1 nennen sie und fragen, ob das gewollt
  ist, lassen sie aber nie weg. Behaltene fremde Fotos zählen nicht mehr für den Rat `--skip-last`/`--skip-first`
  (ein Foto aus einer früheren Nacht vor den letzten Bildern ließ diese vorher wie spätere Probeaufnahmen aussehen).
  Ein ausgelassenes
  Foto zählt nirgends mit – nicht beim Entflackern, bei den Keyframes, beim Glätten des Weißabgleichs und nicht bei der
  Filmlänge –, die Originale bleiben unverändert. In einer echten Sternenserie (234 Fotos, drei davon aus einer Nacht
  vier Monate früher) verschwanden die drei Blitzer: der größte Helligkeitssprung im Film sank von 5,3 auf 1,0 L*,
  der größte Farbsprung von 17,6 auf 8,5 (b*), das Farbflackern über den ganzen Film von 3,0 auf 1,9 ΔE. In den
  Vergleichsserien wird nichts als fremd gemeldet; ihre Filme bleiben Bit für Bit gleich. Ein beschädigtes Foto, das
  `import` als unlesbar ausgelassen hat, meldet ein späterer Lauf nicht mehr als „added since the import“.
- **Farbflackern glätten:** Stellt die Kamera den Weißabgleich selbst ein und hat jedes Foto eine XMP-Datei mit „Wie
  aufgenommen“, wurde jedes Bild mit dem Weißabgleich seines Fotos entwickelt – im Film flackerten die Farben. Lapsewerk
  gleicht Farbtemperatur und Tönung jetzt über etwa zwei Sekunden Film aus (robust gegen einzelne Ausreißer); ein
  langsamer Wechsel wie ein wärmer werdender Sonnenuntergang bleibt, ein von Hand gesetzter Weißabgleich in einem
  Keyframe bleibt genau. Standardmäßig an, wirkt aber nur, wenn der Weißabgleich von Bild zu Bild springt; Serien mit
  festem Weißabgleich bleiben Bit für Bit gleich. Schalter „Farbflackern glätten“ in Schritt 4, auf der Kommandozeile
  `--wb-smooth on|off|auto`; das Protokoll nennt in der Zeile `white balance:`, wie stark der Weißabgleich vorher und
  nachher von Bild zu Bild schwankt. Eine XMP-Datei, die nichts außer dem Weißabgleich „Wie aufgenommen“ (oder
  „Automatisch“) enthält, gilt nicht als bearbeiteter Keyframe: Sie legt weder Look noch Helligkeit fest, „Tag ↔
  Nacht“, das automatische Aufhellen und der Grundlook bleiben an, und Protokoll und `--verify` schreiben die
  Farbwechsel dort nicht mehr den Keyframes zu; nur die Glättung zählt sie (der Weißabgleich folgt der Kamera).
  Lange Bildlisten im Protokoll sind gekürzt (`[1-230] (230 in all)`). Nach dem Umschalten der Glättung sagt das
  Protokoll „the development changed …, not the keyframes“ statt „keyframes changed“. In einer Testserie mit simuliertem automatischem Weißabgleich sank das gemessene
  Farbflackern im Film von 2,8 auf 0,10 ΔE – so wenig wie bei derselben Serie mit festem Weißabgleich –, der
  langsame Farbwechsel blieb (Anfang und Ende auf 0,1 ΔE gleich). Die zwei Sekunden gelten für die Bildrate des
  Exports: Wird sie in der App nach dem Öffnen umgestellt, rechnet Lapsewerk die Glättung dafür neu; Zwischenbilder
  (`--tween`) zählen mit, App, Kommandozeile und `--from-project` rechnen gleich. In Schritt 4 steht der Schalter
  jetzt oben beim Farbprofil (auch bei 1440×900 ohne Scrollen sichtbar), als Schalter wie seine Nachbarn. `--verify` misst das Farbflackern
  im fertigen Film jetzt mit (Zeile `verified: colour flicker as seen`): die Farbe jedes Bildes, wie man sie aus
  etwas Abstand sieht (das Bild verkleinert, fast schwarze und ausgebrannte Stellen ausgeblendet), ohne dunkle Bilder
  hochzurechnen. Eine dunkle, fast farblose Nachtserie zeigte vorher 0,83 ΔE, weil ihr Rauschen hochgerechnet wurde;
  jetzt 0,37, wie eine unabhängige Messung am selben Film als ProRes 4444 (0,32). Ein HEVC-Film zeigt etwas weniger,
  weil die Kompression feine Farbschwankungen glättet. Ändert sich die Helligkeit stark (Tag in die Nacht), nennt die
  Zeile zusätzlich den Wert für das helle, dämmrige und dunkle Drittel des Lichts der Szene (`by the scene's light: …`): Im Gesamtwert bestimmt
  sonst die Nacht das Ergebnis – in einer echten Sternenserie (Weißabgleich der Kamera, Standardeinstellungen) sank er durch die
  Glättung nur von 3,46 auf 3,35 ΔE, im hellen Drittel aber von 1,03 auf 0,75; im dunklen Drittel (4,32 → 4,20) schwankt die
  Farbe der Nacht von Bild zu Bild, das dämmrige blieb bei 0,35.
- **Anzeige und Protokoll** (die Bilder bleiben Bit für Bit gleich):
  - Schritt 1 nennt dieselbe Videolänge wie Schritt 6: Die Bilder, die der Export in Zeitlücken einfügt
    (Feinschliff → *Lücken füllen*), zählen schon vor der Analyse mit (vorher z. B. 9,2 s mit 1 eingefügten Bild in
    Schritt 1, 9,4 s mit 6 in Schritt 6). Sprünge in der Aufnahmezeit an behaltenen fremden Fotos nennt Schritt 1
    getrennt von den Lücken („2 Zeitsprünge an fremden Fotos (keine Lücken)“), dort wird nichts eingefügt. Die Hinweise
    zu fremden Fotos und Probeaufnahmen stehen jetzt rechts unter den Bildern, sodass *Analyse starten* auch bei zwei
    Hinweisen bei 1440×900 sichtbar bleibt. Ein großer Block von einem anderen Tag zählt nicht mehr zusätzlich als
    „Probeaufnahmen am Rand“ bzw. für den Rat `--skip-last`. In einem alten Projekt, das die fremden Fotos schon
    behält, fehlt der überflüssige Knopf *Behalten*.
  - Alte Projekte: Behält `--skip-foreign off` die fremden Fotos eines Projekts aus 0.4.2, warnt auch die Zeile
    `foreign photos:`, dass `auto` die Bildnummern des Projekts verschiebt. Ein Projekt, das nur `lapsewerk import`
    aus 0.4.2 angelegt hat, wird nicht als altes Projekt behandelt: Keyframes und ihre Markierung „automatisch“ stehen
    in den XMP-Dateien bei ihrem Foto, und der Film soll nicht aufblitzen. Das Protokoll sagt aber, ab
    welchem Bild die Nummern kleiner sind als in seiner Bildliste. **Wer Skripte mit `--replace-frames` oder
    `--brightness` aus 0.4.2 weiterverwendet, setzt `--skip-foreign off`**, sonst treffen die Nummern ab dem ersten
    fremden Foto andere Bilder.
  - `lapsewerk import` kürzt die Keyframe-Liste wie `render` (`[1-230] (230 in all)`) und sagt, wenn XMP-Dateien
    nur den Weißabgleich der Kamera enthalten.
  - Ohne XMP-Dateien nennt das Protokoll den Weißabgleich (`white balance: the first photo's as shot on every frame …
    fixed, nothing to smooth`).
  - `colour clip:` rät bei XMP-Dateien nur mit dem Weißabgleich der Kamera zu einem Keyframe mit eigenem (für die
    Nacht kühlerem) Weißabgleich statt zu weniger Sättigung. `--verify` schreibt den Wert des dunklen Drittels nicht
    mehr dem Rauschen zu (das ein Mittelwert über das ganze Bild fast wegmittelt): Die Zeile sagt, dass die Farbe dort
    von Bild zu Bild schwankt, und nennt die auffälligsten Bilder; stammt der Wert vor allem von einzelnen Bildern, die
    farblich herausspringen, sagt sie das.
  - `lapsewerk-app --help`: `--snapshot … --export` startet einen echten Export im Format und Ziel des Projekts.

- **HEVC-Filme bitgleich, auch wenn der Mac beschäftigt ist:** Lief beim Export noch anderes (ein zweiter Export, ein
  großes Programm), kam derselbe Film ab etwa Bild 240 anders heraus: sichtbar nur als anderes Kompressionsrauschen,
  aber nicht Bit für Bit gleich. Ursache war der Hardware-Encoder des Macs, der seine Vorausschau danach wählt, wie
  schnell die Bilder ankommen. Lapsewerk gibt sie jetzt fest vor; damit ist der Film gleich, wie viel nebenher läuft
  (geprüft mit zwei Exporten gleichzeitig auf demselben Ordner und voller CPU-Last). Bei gleicher Einstellung werden
  die Dateien dadurch je nach Serie etwas anders groß: in den neun Vergleichsfilmen +6 bis +7 % bei einer Stadtserie,
  +11 % bei einer dunklen Nachtserie, ±0 % bei einer Nacht-zu-Tag-Serie und −2 % bei einer Bergserie; sichtbar ändert
  sich nichts (die Filme weichen von
  denen aus 0.4.2 nur im Kompressionsrauschen ab, 47–52 dB). Die berechneten Bilder selbst waren schon vorher gleich;
  ProRes und Einzelbilder betraf es nicht. HEVC-Filme aus 0.4.3 unterscheiden sich deshalb im Rauschen einmalig von
  denen aus 0.4.2.
- **Anleitung:** erklärt, warum die automatische Aufhellung eine Nachtserie mit dem Farb-Look „Schwarzweiß“ oft nicht
  anhebt: Im Mittel ist das Bild dort schon so hell wie die aufgehellte Farbversion, nur der Himmel wirkt dunkler.
- **LightCraft-Webversion:** Ihre Hintergrund-Renderer verkleinern jetzt mit demselben Filter wie die Engine
  (LightCraft-Patch; Lapsewerk selbst betrifft das nicht).

## 0.4.2 (23.12.2026)

- **Farb-Look der Raw-Software als Farbprofil:** Schritt 4 („Farbprofil“) und `--camera-profile` bieten jetzt auch
  die Profile der Raw-Software an, die als XMP-Datei auf ihrem Standard-Profil aufbauen – vor allem ihren Farb-Look,
  mit dem viele Keyframes bearbeitet sind, dazu ihre Profile für Landschaft, Lebhaft, Neutral, Porträt und
  Schwarzweiß. Lapsewerk rechnet sie wie die Raw-Software: das Standard-Profil der Kamera und danach die Farbtabelle
  aus der XMP-Datei, dazu deren Regler (etwa Klarheit). Die Tonkurve des Profils bleibt vorerst weg: So angewendet,
  wie Lapsewerk Gradationskurven rechnet, entfernte sie das Ergebnis messbar von der Raw-Software. Die Dateien werden
  zur Laufzeit dort gelesen, wo die Raw-Software sie installiert hat; nichts wird kopiert oder mitgeliefert.
  In der App heißen alle sechs einheitlich „Farb-Look der Raw-Software: …“ (etwa „Farb-Look der Raw-Software: Lebhaft“), der
  Name aus der Datei steht im Tooltip. Schritt 4, Tooltip und Anleitung sagen dazu: ohne eigene Tonkurve – Kontrast
  wie das Standard-Profil.
- **Profil der Keyframes richtig erkannt:** Keyframes, die mit dem Farb-Look bearbeitet wurden, nennen in ihrer
  XMP-Datei das Standard-Profil als Grundlage und den Farb-Look dazu. Schritt 4 und das Protokoll nannten deshalb das
  Standard-Profil; jetzt nennen und bieten sie den Farb-Look an.
- **Dunkler Vordergrund so hell wie in der Raw-Software:** Bei Keyframes aus einer anderen Raw-Software mit
  „Tiefen“ im Plus blieben sehr dunkle Bildteile – ein Wald unter hellem Himmel, in der Nacht, in der Dämmerung und
  am Tag – 2 bis 3 Blenden dunkler als dort, der Vordergrund wirkte flach. Lapsewerk hellt jetzt nur diese tiefsten
  Bereiche weiter auf, wie es die Raw-Software tut; Mitteltöne, Himmel und Sterne bleiben, wie sie waren. In der
  gemessenen Serie sank die Abweichung des Vordergrunds in der Dämmerung um gut die Hälfte (LightCraft-Patch).
- **Himmelmaske aus einer Landschaftsmaske:** Eine Landschaftsmaske der Raw-Software mit dem Bereich „Himmel“ wurde
  bisher übergangen. Jetzt wirkt sie wie eine Himmelmaske; der Nachthimmel bekommt damit nicht mehr zu viel Rot und
  Gelb. Die übrigen Bereiche einer Landschaftsmaske (Berge, Pflanzen, Wasser …) bleiben weiter ohne Wirkung
  (LightCraft-Patch). Punktfarben in einer Maske gibt es in LightCraft nicht; sie bleiben weg und werden jetzt gemeldet.
- **Protokoll sagt mehr:** Eine Zeile `shadows:` nennt, wenn die tiefsten Schatten weiter aufgehellt werden (mit dem
  Wert), eine Zeile `masks:` je Keyframe, welche Masken der anderen Raw-Software wirken und was wegbleibt. Die Zeile
  `look:` nennt bei einem Farb-Look „the profile's colours“ (bei Schwarzweiß „black and white“) statt der Farben
  eines DCP-Profils.
- **Hinweis bei Nachtserien:** Ist für eine Nacht- oder Sternserie ein Farbprofil gewählt, empfehlen Schritt 4 und das
  Protokoll (`hint:`) den Kamera-Look: Mit den Farb-Looks flackert und rauscht der Nachthimmel deutlich mehr.
- **Aufhellen je Farbprofil:** Ohne `--verify` nahm ein neuer Lauf mit einem anderen Farb-Look die gespeicherten
  Korrekturen des vorigen (auch dessen automatische Aufhellung), weil das Profil nicht zu ihrem Schlüssel gehörte.
  Jetzt gehört es dazu; Serien ohne Profil behalten ihre gespeicherten Korrekturen.
- **Kleinigkeiten:** Eine leere Profildatei heißt jetzt „leer oder beschädigt“ statt „ein Preset“.
  `render --from-project` sagt es auch, wenn nur der gespeicherte Befehl ein Profil nennt und die Einstellungen den
  Kamera-Look. Im DMG heißt der Programme-Link jetzt „Applications“ (macOS zeigt ihn in der Sprache des Macs), und die
  App im DMG trägt ihr eigenes Notarisierungs-Ticket (erster Start auch ohne Netz).
- **Nach der letzten Testrunde:**
  - Der Nacht-Hinweis kommt nur noch bei Nächten unter dunklem Himmel (Sterne, Mondlicht), nicht mehr bei
    Dämmerung oder blauer Stunde, und spricht von „Farbprofil“ statt „Farb-Look“ (gilt für alle Profile).
  - Schritt 4 zeigt unter dem Farbprofil höchstens zwei Hinweise, den wichtigsten zuerst; die übrigen stehen unter
    „Mehr zum Farbprofil“. Der Satz zur Tonkurve heißt jetzt „Wirkt im Kontrast wie das Standard-Profil.“ (Details im
    Tooltip). Ist das Profil der Keyframes installiert, steht „(empfohlen)“ bei ihm statt beim Kamera-Look
    (außer bei Nachtserien).
  - Protokoll: In der Zeile `masks:` bekommen gleichnamige Masken den Namen ihrer Teilmaske dazu (etwa
    „Maske 1 / Berge“) oder eine Nummer; die interne Belichtungsmaske eines Zeitraffer-Programms heißt neutral
    „the time-lapse tool's own exposure correction“. Ein Lauf mit gespeicherter Analyse oder gespeicherten
    Korrekturen schreibt die Zeilen `keyframes:` und `auto bright:` wie ein frischer Lauf.
  - Eine leere oder beschädigte Profildatei meldet Lapsewerk jetzt, bevor die Bilder geöffnet werden, für `.dcp` und
    `.xmp` gleich („is empty or damaged“).
  - `render --from-project` löst einen Profilnamen (statt eines Pfads) im gespeicherten Projekt wie
    `--camera-profile NAME` auf, statt das Profil als fehlend zu melden.
  - Anleitung: Mit dem Farb-Look „Schwarzweiß“ hellt die automatische Aufhellung derzeit nicht auf.
  - Die Bilder bleiben unverändert (dekodiert bitgleich zum vorigen Stand).

## 0.4.1 (22.12.2026)

- **Kräftige Farben laufen weich aus:** Sehr gesättigte Flächen – ein türkiser Bergsee, ein heller blauer Himmel –
  wurden seit 0.4.0 am Rand des Farbraums hart abgeschnitten (ein Farbkanal stand flächig auf 0 oder Weiß). Jetzt
  werden diese Farben kurz vor dem Rand sanft zurückgenommen; normale Farben bleiben unverändert (LightCraft-Patch).
- **DCP-Profil so hell wie in der Raw-Software (Sony ZV-E10, A7 IV, a6100, a6400, a6600):** Mit `--camera-profile` bzw.
  dem Profil aus Schritt 4 wurden Serien dieser Kameras etwa 5 L* dunkler als in der Raw-Software, mit der die
  Keyframes bearbeitet wurden. Die Belichtungs-Anpassung je Kamera ist jetzt nachgemessen eingetragen (ZV-E10 an
  bearbeiteten Keyframes, A7 IV am ganzen Film, weil der mit dem Keyframe-Wert gut 4 L* zu dunkel blieb); a6100, a6400 und a6600 haben denselben Sensor wie die ZV-E10 und bekommen ihren Wert. Für eine Kamera,
  die noch nicht vermessen ist (etwa die A6700), sagt Schritt 4 gelb „Für deine Kamera ist dieses Profil noch nicht
  abgeglichen – es kann dunkler wirken“, das Protokoll eine Zeile `colour:`. Profile mit eigener Tonkurve (die
  Bildstile „Kamera: …“) betrifft das nicht.
- **Farbprofil: „Wie aufgenommen“ stimmt:** Keyframes mit Weißabgleich „Wie aufgenommen“ – und Serien ganz ohne
  Keyframes – bekamen mit einem DCP-Profil die Farbtemperatur, die der Kamera-Look misst, nicht die des Profils. Bei
  der Sony A7 IV waren das gut 500 K zu kühl und grünlicher, bei der ZV-E10 und A6700 wenig. Jetzt liest Lapsewerk
  „wie aufgenommen“ mit dem Profil, wie die Raw-Software es tut. Eingestellte Kelvin-Werte galten schon vorher auf
  der Skala des Profils. Ein mit Profil rötlicherer Sternenhimmel ist kein Fehler: Das Profil verstärkt schwache Farben.

- **Kommandozeile über Homebrew schreibt wieder Filme:** `lapsewerk` fand sein Hilfsprogramm zum Video-Schreiben
  nicht, wenn es über einen Link gestartet wurde (so legt Homebrew es an). Jetzt sucht es neben der echten Datei im
  App-Paket. Fehlt das Hilfsprogramm am Mac wirklich, sagt Lapsewerk das klar („neu installieren“) statt „nur am Mac“.
- **Farbprofil verständlicher (Schritt 4):** Die Profile heißen in der App, was sie sind – „Kamera: Standard“,
  „Kamera: Lebhaft“, „Kamera: Neutral“, „Standard-Profil der Raw-Software“ – statt Kürzeln wie „Camera VV“; der Name
  aus der Profildatei steht im Tooltip. Die Auswahl steht jetzt direkt unter „Flackern entfernen“, der Standard heißt
  „Kamera-Look (empfohlen)“. Sichtbar ist nur ein kurzer Rat („Im Zweifel beim Kamera-Look bleiben …“), der Rest
  steht unter „Mehr zum Farbprofil“ und in der Hilfe (?) zu Schritt 4 – auch, dass ein Sternenhimmel mit Profil
  rötlicher und rauschiger wird. Die Kommandozeile zeigt weiter die Originalnamen.
- **Profil wechseln misst nicht mehr alles neu:** Der Flackerausgleich misst immer mit dem Kamera-Look. Nach einem
  Profilwechsel misst Lapsewerk deshalb nur die Bilder neu, deren Weißabgleich „wie aufgenommen“ das Profil anders
  liest; Serien mit eingestelltem Weißabgleich (Kelvin) behalten ihre Analyse ganz. Das Ergebnis ist bitgleich zu
  einer frischen Messung.
- **Profil der Keyframes wird genannt:** Wurden deine XMP-Keyframes mit einem bestimmten Profil bearbeitet, sagt
  Schritt 4 das und bietet es mit einem Klick an, wenn es installiert ist (gewählt wird nichts von selbst). Das
  Protokoll der Kommandozeile nennt es in einer Zeile `colour:`.
- **Verschwundenes Profil:** Ist die gewählte Profildatei nicht mehr da (Raw-Software aktualisiert, anderer Mac),
  zeigt Schritt 4 das gelb an, statt das Profil weiter als gewählt anzuzeigen; die App rechnet mit dem Kamera-Look.
  Die Wahl bleibt im Projekt und im gespeicherten Befehl erhalten. `lapsewerk render ORDNER --from-project` rechnet
  dann nicht still mit anderen Farben, sondern bricht mit einer klaren Meldung ab: Profil wieder installieren, ein
  anderes wählen oder bewusst `--camera-profile camera-look` angeben.
  Während die Serie geöffnet oder gemessen wird, ist die Auswahl gesperrt (ein Klick ging dort bisher verloren).
- **`--camera-profiles` ohne `--out`:** Die Liste der Profile geht jetzt auch als `lapsewerk --camera-profiles ORDNER`
  und mit `render` ohne Zieldatei. Ohne Ordner kommt eine kurze Meldung statt der ganzen Hilfe.
- **Protokoll:** Bei Nachschärfung „zur Nacht hin abschwächen“ nennt die Zeile `sharpen:`, ab welchem Bild sie
  schwächer wird und wo sie am schwächsten ist. Raws ohne `--keep-light` bekommen immer eine Zeile `exposure:`.
- **`verify` unterscheidet Retusche und Schaden:** Ein Bild, das jemand bearbeitet und kleiner gespeichert hat (etwa als
  8-Bit-TIFF), heißt jetzt „changed“, nicht mehr „cut short“; „cut short“ bleibt Bildern, die nicht vollständig lesbar
  sind – wie beim Fortsetzen.
- **Klarere Texte:** Die EXR-Hilfe sagt ehrlich, dass SDR-EXR wie das 16-Bit-TIFF bei 1,0 abgeschnitten sind (nicht mehr
  Reserve fürs Grading). Nach einem Fortsetzen nennt `INFO.txt` bei den Farben, welche Bilder dieser Lauf gezählt hat.
- **Für Entwickler:** Ein normaler `cargo build --release` legt `lapsewerk-encode` neben die Programme in
  `target/release`, auch nach einem Paketbau in denselben Ordner.
- **Lizenzliste vollständig:** `THIRD-PARTY-LICENSES.txt` stand noch auf dem Stand von 0.2.0 (LightCraft 0.21.1) und
  nannte 178 der Bausteine im Programm nicht. Sie ist neu erzeugt (alle 735 Bausteine für macOS und Linux mit ihren
  Lizenztexten), und eine automatische Prüfung schlägt jetzt fehl, wenn sie nicht mehr zu den Abhängigkeiten passt.
- **Kleinigkeiten:** `lapsewerk --camera-profiles ORDNER` markiert Profile, deren Helligkeit für die Kamera noch nicht
  abgeglichen ist; `lapsewerk render --camera-profiles` ohne Ordner gibt die kurze Meldung statt der ganzen Hilfe. Im
  Protokoll steht der Hinweis „nicht abgeglichen“ nach der Zeile mit dem Profil, und `--camera-profile camera-look`
  sagt, dass ein Profil bewusst weggelassen wurde. Schritt 4 nennt ein verschwundenes Profil mit demselben Namen wie
  die Auswahl. Weichen in `lapsewerk.json` die Einstellungen und der gespeicherte Befehl beim Profil voneinander ab
  (nur nach Hand-Bearbeitung), sagt `--from-project` das; es gilt der gespeicherte Befehl (`app.render`).
- Anleitung und README: Farbprofil in Schritt 4, im Abschnitt „Farben“ und in den Optionen; Status 0.4.

## 0.4.0 (21.12.2026)

**Für Umsteiger von 0.3:** Lapsewerk rechnet mit dem LightCraft-Stand vom Dezember. Bestehende Projekte öffnen wie
gewohnt, die Analyse wird einmal neu gemessen. Bildfolgen, die mit 0.3 begonnen wurden, lassen sich nicht mit 0.4
fortsetzen (anderes Programm, andere Bilder): neu exportieren. Serien mit bearbeiteten Keyframes können etwas anders
aussehen als mit 0.3 (siehe unten).

- **Keyframes aus dem Raw-Programm näher am Original:** Lichter, Weiß, Gradationskurven, HSL und Color Grading aus
  XMP-Dateien (crs-Werte) wirken so, wie LightCraft sie an Vergleichsbildern gemessen hat; Tiefen wirken wieder voll.
  Eine Serie mit kräftigen Keyframe-Einstellungen kann dadurch dunkler und satter werden (in unserer Messung: ein
  Abendhimmel 1,9 L* dunkler, etwas blauer).
- **Lichter-Regler ohne Flackern:** Wie stark „Lichter“ wirkt, hängt jetzt vom Helligkeitsumfang des Bildes ab. In
  einem Zeitraffer mit ziehenden Wolken schwankt der von Bild zu Bild; Lapsewerk misst ihn für jedes Bild und glättet
  ihn über etwa zwei Sekunden Film, an den Keyframes gilt der eigene Wert. Eine Dämmerungsserie flackert dadurch sogar
  weniger als mit 0.3 (0,0153 → 0,0137 Blenden).
- **Farbprofil wählbar (Schritt 4, `--camera-profile`):** Liegen auf dem Mac DCP-Kameraprofile einer installierten
  Raw-Software, kann eines davon für alle Bilder gelten; `--camera-profiles` listet die passenden. Standard bleibt der
  Kamera-Look. Der Ausgleich misst weiter mit dem Kamera-Look, damit tiefe Schatten des Profils nicht flackern.
- **Sauberere Schatten:** Die Rauschminderung arbeitet in den tiefsten Schatten, bevor Schwarz abgeschnitten wird, und
  der Weißabgleich kommt vor dem Entmosaiken: weniger Farbrauschen und Farbsäume in dunklen Bereichen.
- **Nachtserien wie bisher:** Den Kamera-Look passt Lapsewerk nicht an fast schwarze Kamerabilder an (ein Sternenhimmel
  wurde sonst rötlich); dann gelten wie in 0.3 die Farben der Raws.
- **Objektive:** Kein Absturz mehr bei Objektivnamen mit Halbgeviertstrich (24–70mm); starke Verzeichnung wird besser
  entzerrt.
- **Schneller:** In unseren Messungen rechnen dieselben Serien 10 bis 50 % schneller.
- Der Regler für KI-Farbsäume aus LightCraft ist ausgeblendet (er braucht ein Modell, das Lapsewerk nicht mitbringt).

## 0.3.2 (29.11.2026)

- Grund-Look: Vom Tag in die Nacht werden die dunklen Töne mit der Nacht tiefer. Die Nacht blieb seit 0.3 grau
  (eine Stadt vom Tag in die Nacht, letztes Bild: Himmel 54 von 255, jetzt 38; Schwarz 27, jetzt 15). Die Farben bleiben, ein blauer
  Nachthimmel behält sein Rot. Tag und Dämmerung sind unverändert, ebenso reine Nacht- und Tagserien.
- Stabilisieren verschiebt bei Videos unter 2160 px an der langen Seite von selbst um Bruchteile eines Pixels: Ein
  kurzer Ruck (Wind am Stativ) blieb dort sonst bis zu einem halben Pixel stehen und war sichtbar.

## 0.3.1 (28.11.2026)

- Sensorstaub wird schon in Schritt 2 unter „Hinweise“ gemeldet (mit „Einschalten“), nicht erst in der Vorschau.
- Die Log-Zeile zu Farben an der Grenze sagt genau, was gezählt wird (gelieferte Bilder in ihrer Größe, ohne Weiß und
  Schwarz) und warum ein Scope längere Abschnitte zeigen kann.
- Neue Bildschirmfotos in README und Anleitung (Stand 0.3).

## 0.3.0 (28.11.2026)

**Für Umsteiger von 0.2:** Bestehende Projekte bleiben ohne Nachschärfen und behalten ihren Tag ↔ Nacht-Wert; neue
Projekte schärfen leicht nach (0,3; von Tag bis Nacht zur Nacht hin auf 0,1 abgeschwächt, reine Nachtserien gar nicht)
und nehmen 10 %. Bildfolgen, die mit 0.2 begonnen wurden, lassen sich nicht mit 0.3 fortsetzen (anderes Programm,
andere Bilder): neu exportieren.

### App und Kommandozeile
- **Eigene Lieferung erkannt** auch nach automatischer Aufhellung; beiseitegelegte, bearbeitete Bilder (`.kept`) in
  einer fertigen Bildfolge nennt Schritt 6 gelb (nicht Teil der Lieferung).
- **Behoben: Holy Grail ohne Tag ↔ Nacht wurde schwarz.** Zeigen die Bilder die Belichtungsschritte der Kamera (etwa
  exportierte JPEGs), folgte das Video ohne `--keep-light` dem ganzen Lichtwechsel der Szene bis ins Schwarze. Jetzt
  gilt, was der Schalter verspricht: so hell, wie die Kamera belichtet hat, nur die Sprünge geglättet.
- **Sensorstaub wird gemeldet:** Ist „Sensorstaub entfernen“ aus, sucht die App beim ersten Berechnen der Vorschau
  trotzdem nach Flecken an immer derselben Stelle (wenige Sekunden; das Ergebnis bleibt bei den Korrekturen
  gespeichert). Findet sie welche, sagt die Vorschau es mit einem Knopf „Einschalten“; der Schalter in Schritt 4 und
  der Export-Schritt tragen den Hinweis, auch nach dem Wiederöffnen.
- **Kleinigkeiten aus den Tests:** Die Legende der Helligkeitskurve bricht in schmalen Fenstern um statt links
  abgeschnitten zu werden; starkes Flackern in Schritt 2 steht gelb statt rot da (es wird ausgeglichen, ziehende
  Wolken zählen mit); Schritt 3 erklärt die schon gesetzten Lichter und Tiefen des Grund-Looks.
- **Prüfurteil bei einem Blitz:** liegt in einem gemeldeten Abschnitt ein einzelnes Bild weit neben seinen Nachbarn,
  nennt die Prüfung dieses Bild und `--replace-outliers` statt einer langsamen Welle.
- **Probeaufnahmen weglassen:** Fotos am Anfang oder Ende, die durch eine lange Pause (mindestens 4 Intervalle und 30
  s) vom Rest getrennt sind, erkennt Lapsewerk als Probeaufnahmen. Die App bietet in Schritt 1 „Weglassen“ an (und
  „Doch verwenden“), die Kommandozeile nennt `--skip-first N` / `--skip-last N`. Gezeichnete Helligkeit und zum
  Ersetzen markierte Bilder wandern mit.
- **Automatische Aufhellung:** eine hell belichtete, beleuchtete Nacht (Lichtshow im Dunst) wurde wie ein zu dunkler
  Tag angehoben und wirkte milchig. Als Tag zählt jetzt nur, was laut Belichtung (EXIF, Lichtwert ab etwa 8–11; eine
  Dämmerung liegt darunter) bei Tageslicht entstand. In der App ist die Aufhellung sichtbar und abschaltbar (Schritt
  4).
- **Grund-Look:** nur noch Lichter −66 und Tiefen +80 (vorher dazu Kontrast +40 und Dynamik +15). Kontrast und Dynamik
  wirken in LightCraft je Farbkanal; ein aufgehellter Nachthimmel (Tag ↔ Nacht, Auto-Aufhellung) verlor damit den
  Rotkanal ganz – am Ende einer Stadt-Serie Tag → Nacht in über der Hälfte des Himmels (flaches Petrol, im Grade nicht
  zurückzuholen). Jetzt nirgends; dazu weniger übersättigt und mit offeneren Tiefen.
- Die Kommandozeile sagt bei `--auto-brightness`, welche Regel gegriffen hat (Nacht oder zu dunkler Tag).
- **Bearbeitete Keyframes legen die Helligkeit fest:** Mit zwei oder mehr bearbeiteten Keyframes (etwa aus einem
  anderen Raw-Programm) schaltet die App „Tag ↔ Nacht“ nicht mehr von selbst ein; Schritt 4 sagt es. Vorher wurde ein
  so bearbeiteter Sonnenaufgang am Anfang bis zu 1,9 Blenden dunkler als die Keyframes.
- App: Schritt 2 zeigt das Bild neben der Kurve (auch bei Querformat), die Legende erklärt die Keyframe-Rauten; die
  Fertig-Karte nach dem Export ohne doppelte Knöpfe; beschädigte Fotos am Serienrand stehen in Schritt 2 und in der
  Videolänge; lange Angaben in Schritt 1 brechen um; Export → Erweitert → Größe „Ganzes Foto“ (3:2 ohne Beschnitt);
  die Warteschlange schätzt die Restzeit nach dem Tempo der letzten Bilder.
- `import` sichert eine kaputte `lapsewerk.json` als `.damaged` (wie die App), statt sie zu ersetzen.
- Bildfolgen: Lieferzeile mit Größe und Bildzahl; HDR-EXR tragen `whiteLuminance` (203 cd/m²). Platzangaben unter 1 MB
  in KB.
- `--resume` vergleicht auch die Fotos (Anzahl, erstes, letztes): Ein Fortsetzen mit anderen weggelassenen
  Probeaufnahmen wird abgelehnt, statt zwei Bereiche zu mischen.
- XMP-Dateien, die schon beim Öffnen beschädigt sind, heißen nicht mehr „gerade beschädigt gespeichert“.
- **Objektivprofile:** Die Startseite bietet einmal an, die freie Objektiv-Datenbank lensfun (etwa 5 MB, CC BY-SA 3.0)
  herunterzuladen – nur auf Klick, nichts wird mitgeliefert, LightCraft nutzt dieselbe. Danach werden Objektive ohne
  eigene Korrektur in der Datei (z. B. Viltrox 25 mm an der a6400) bei der Verzeichnung ausgeglichen (die
  Randabdunklung bleibt, wie fotografiert). Raws, die eine eigene Verzeichnungskorrektur mitbringen und für die
  LightCraft sie anwendet (etwa E 11 mm an der ZV-E10), bleiben bei ihrer; Schritt 1 und das Log sagen, welche
  Korrektur gilt.
- LightCraft (öffentlich 61bce64): mit einem Objektivprofil aus der Datenbank wurde das Bild dunkler (der Abgleich mit
  dem Kamera-JPEG scheiterte); jetzt gleich hell wie ohne. a6100, a6600 und ZV-E10 bekommen die Farbmatrizen der a6400
  (gleicher Sensor): Weißabgleich in Kelvin statt eines Platzhalters.
- `INFO.txt` nennt Objektiv, Korrektur, Objektivprofile und den Grund-Look.
- Hinweis in App und Anleitung: Auch mit Keyframes aus einem anderen Raw-Programm bleiben die Farben die der Kamera.
- **Schärfer verkleinert, ohne schwarze Ringe:** LightCraft (öffentlich 61bce64) verkleinert jetzt mit einem
  Flächenmittel (Box). Vorher machte ein Filter mit negativen Ausläufern Pixel neben Stadtlichtern und hellen Planeten
  schwarz (Stadt bei Nacht: 204 Schwarzpixel in 10 Bildern, Ring um Jupiter); jetzt keine. Statt eines doppelt so
  breiten Zeltfilters: doppelt so viel Detail (eine Stadt-Serie in 540 × 960: 136 → 265, andere Zeitraffer-Programme
  255; ein See in 1620 × 1080: 237 → 511), fast doppelt so viele sichtbare Sterne, weiterhin keine dunklen Ringe an
  Lichtern, Flackern unverändert.
- **Objektivkorrektur ohne Weichzeichnen:** Mit Verzeichnungskorrektur (Objektivprofil) ging die Hälfte des
  Feindetails verloren, weil jedes Pixel zwischen zwei Pixeln der verkleinerten Zwischenstufe abgetastet wurde. Die
  Zwischenstufe liegt jetzt in doppelter Größe: eine Stadt-Serie in 540 × 960 hat 297 statt 237 (ohne Korrektur 397),
  ohne Moiré.
- **Video nachschärfen:** Ausgabeschärfung am fertigen Bild in Videogröße (App: an, Stärke 0,3, Regler bis 2;
  Kommandozeile `--sharpen F`). Nur Helligkeit, mit Schwelle gegen Rauschen und an den Nachbarpixeln begrenzt: keine
  dunklen Ringe um Sterne und Lichter, Flackern unverändert. Log und `INFO.txt` nennen sie.
- **Warnung bei Farben am Anschlag:** Der Export zählt, wo eine kräftige Farbe (meist ein satter Himmel) über mehr als
  10 % des Bildes an ihre Grenze stößt, und nennt je Abschnitt Bilder und Farbe samt Abhilfe (Sättigung in den
  Keyframes senken, fürs Grading HDR) – im Log (`colour clip:`), in der `INFO.txt` einer Bildfolge (`colour`) und in
  der Fertig-Anzeige der App. Nur SDR; weiße Lichter zählen nicht mit. `INFO.txt` nennt auch die Ausgabeschärfung
  (`sharpen`).
- Die Fertig-Anzeige nennt Farbe und Anteil („Bild 216–322 (Blau, bis 52 % des Bildes)“); ein Kanal auf 0 wird ab 15 %
  des Bildes gemeldet (nur dunkle, gefärbte Schatten; ein Abschnitt reicht so weit, wie seine Nachbarbilder knapp
  darunter liegen). Unter „Video nachschärfen“ erklärt die App bei Nachtserien, warum die Schärfung aus oder
  abgeschwächt ist (halb so viele feine dunkle Säume an Stadtlichtern und Sternen); bei einem neuen Projekt schärft
  die App eine Serie von Tag bis Nacht am Tag wie eingestellt, durch die erste Hälfte des Lichtwechsels voll, und
  schwächt sie in der zweiten zur Nacht hin auf ein Drittel ab (Kommandozeile `--sharpen-night 0.1`), eine reine
  Nachtserie (erkannt an der Belichtung, z. B. ein Sternenhimmel) gar nicht.
- Ein altes Projekt übernimmt die Schärfestärke seines letzten Exports.
- Fortsetzen mit einem anderen Programm- oder LightCraft-Stand wird abgelehnt („finish them with that one, or
  overwrite instead“); `INFO.txt` nennt beide in der Zeile `program`.
- **HEVC-Filme schärfer:** ohne eigene Bitrate richtet sich die Rate nach der Größe: Full HD 0,3 statt 0,2 Bit je
  Pixel (+7 % Detail, an einem Tagbild +13 %), 4K weiter 0,2, kleinere Filme bis 0,45 (540 × 960, bei 0,4 gemessen: 89
  % statt 83 % des Details eines halbierten 1080er-Films, wie ProRes). Die Dateien werden entsprechend größer. In der
  App gibt es unter Export → Erweitert die Qualität „Hoch“ (anderthalbfache Rate) für ein Master oder eine vorgegebene
  Rate.
- Abgelehntes Fortsetzen sagt jetzt auch: mit den Einstellungen von dort fortsetzen oder überschreiben.
- **Letztes Bild ohne Helligkeitssprung:** Wurde eine Szene am Ende von selbst ruhiger (eine Nacht erreicht), lief die
  Glättung mit dem früheren Gefälle weiter und das letzte Bild sprang (eine Stadt-Serie: −0,026 statt −0,01 Blenden).
  Am Rand folgt die Glättung jetzt einer engeren Linie, soweit der Unterschied über dem Rauschen der Serie liegt.
- **Fortsetzen mit automatischer Aufhellung:** wurde abgelehnt, wenn die gespeicherten Korrekturen wiederverwendet
  wurden (`brightness: … here none`); die Aufhellung wird jetzt mit ihnen gespeichert.
- **Tag ↔ Nacht:** Vorgabe der App 10 % statt 15 % des echten Lichtwechsels: die Nacht etwas heller, näher an anderen
  Zeitraffer-Programmen (bestehende Projekte behalten ihren Wert).
- **Randabdunklung ausgleichen:** neuer Haken in Schritt 4 (nur mit Objektivprofil aus der Datenbank), standardmäßig
  aus; Kommandozeile `--lens-vignette`. Aus bleibt nur die Verzeichnung korrigiert (in Nachtserien hellte die
  Vignettenkorrektur das Rauschen der Ecken mit auf).
- Wird der Video-Helfer von außen beendet (SIGKILL, meist Speichermangel), sagt die Meldung das und was hilft.

## 0.2.0 (22.11.2026)

### LightCraft auf dem Stand vom 22.11.2026
- Entwickelt mit dem aktuellen LightCraft (Rechenweg 10 statt 2): deutlich weniger Farbrauschen in Nachtserien,
  schonendere Lichter, bessere Lichter-/Tiefen-Regler ohne Blockartefakte, Korrekturen bei Objektiven und
  einzelnen Kameras, schnelleres Lesen von Fuji-Dateien. Neue Projekte und Keyframes aus `crs:`-Werten sehen
  dadurch sauberer und etwas satter aus als mit 0.1.0; Keyframes mit gespeicherten LightCraft-Einstellungen behalten
  ihren Rechenweg.
- Alle Keyframes einer Serie rechnen mit demselben Rechenweg (dem neuesten unter ihnen): kein Sprung an einem
  Keyframe, der aus einer anderen Quelle stammt.

### App
- Regler bleiben beim Scrollen ruhig (Bildlaufleiste immer sichtbar, feste Breite), Oberfläche immer dunkel.
- Restzeit aus dem Tempo der letzten 45 Sekunden statt aus dem Durchschnitt des ganzen Laufs.

## 0.1.0 (10.11.2026)

Erste vollständige Fassung, in dreißig Testrunden mit Amateur-, Hobby-, Profi-, Astro-, Postproduktions- und
Release-Prüfern geschliffen.

### App
- Projektverwaltung, sechs Schritte (Bilder → Analyse → Keyframes → Feinschliff → Vorschau → Export), Deutsch und
  Englisch, Einführung beim ersten Start und Hilfe zu jedem Schritt.
- Keyframes: Vorschläge an den Lichtwechseln, alle Regler von LightCraft, Masken (Verlauf, Radial, Himmel,
  Helligkeit, Pinsel), Übertragen, Rückgängig, „In LightCraft öffnen“ mit automatischem Neuladen.
- Auto-Übergang: nie bearbeitete Keyframes folgen den bearbeiteten; einer, der irgendwo
  bearbeitet wurde (App, LightCraft, von Hand), wird nie überschrieben. „Wieder automatisch“ für einzelne.
- Tag ↔ Nacht mit Anteil des echten Lichtwechsels (Vorgabe 15 %, im fertigen Look nachgemessen), Schwarz halten,
  Helligkeit von Hand formen (Holy-Grail-Kurve).
- Unbearbeitete Serien: Auto-Helligkeit (zu dunkler Tag auf Tageshelligkeit, Sternennacht mit dunklem Himmel) und
  ein Grund-Look, bis ein Keyframe bearbeitet ist.
- Zuschnitt aus der XMP wie in verbreiteten Zeitraffer-Programmen: wandert von Keyframe zu Keyframe, mittig auf die Videoform; Hochkant-
  Serien zeigen die gedrehten Maße schon auf den Format-Karten (dazu „Quer 4K“), Bild und Kurve nebeneinander.
- Deflicker in zwei Durchgängen mit selbstprüfendem Prüfdurchgang, Referenzbereich, regional (experimentell).
- Kamerafahrt (Zoom, Schwenk), Stabilisieren, Zwischenbilder, Entrauschen, Sensorflecken, Astro-Werkzeuge
  (Sterne abdunkeln, Lichtverschmutzung bis auf die dunkle Himmelsseite, Sternspuren nur im Himmel und in `--sky`,
  Warnung bei bewegter Kamera).
- Warnungen vor Blitzen, ausgebrannten Lichtern und Lücken, mit Reparatur (Ersetzen, Auffüllen).
- Export als Video (Mac; NTSC-Raten mit gleichmäßigem Bildtakt) oder Bildfolge (16-Bit-TIFF, 10-Bit-DPX, OpenEXR;
  HDR PQ/HLG), Timecode mit Drop-Frame in beiden (Timecode-Spur so lang wie der Film, Lieferzeile im Protokoll),
  fortsetzbar, mit INFO.txt (Lieferangaben, Reparaturen, alle Läufe, Befehl zum Nachrendern), SHA256SUMS.txt und
  HDR10-Werten.
- Render-Warteschlange; Schritt 6 sagt, was im Zielordner liegt (fertig, abgebrochen, andere Einstellungen mit
  „dort / hier“), und „Lieferung prüfen“ vergleicht jedes Bild mit seiner Prüfsumme; „Fortsetzen“ macht nur
  geänderte, gekürzte oder fehlende Bilder neu.
- Analyse und Ausgleich werden neben den Fotos gespeichert: Wiederöffnen ohne neue Messung.

### Kommandozeile `lapsewerk`
- `import`, `analyze` (mit `--write-keyframes`), `render` (alle Optionen der App, `--from-project`), `bench`,
  `calibrate` (Farbprofil der eigenen Kamera).
- App und Kommandozeile rechnen bitgleich und setzen gegenseitig fort.

### Sicherheit der Daten
- Originalfotos werden nie verändert. Eine Bildfolge geht nie in den Fotoordner; Dateien, die wie Bilder heißen,
  aber keine Bilddatei sind oder ohne Lapsewerks Manifest daneben liegen, werden nie überschrieben oder gelöscht.
- Abgeschnittene Raws (abgebrochene Kartenkopie) werden erkannt, ausgelassen und genannt, nicht als schwarzes Bild
  gerendert.
- Kaputte Fotos, Sidecars, Caches und Projektdateien führen zu einer Meldung, nie zu einem Absturz; eine kaputte
  `lapsewerk.json` bleibt als `lapsewerk.json.damaged` erhalten.

### Bekannt offen
- Videodateien (`.mov`) nur auf dem Mac; unter Linux die Bildfolge exportieren.
- Bleibende Lichtwechsel (Mondaufgang, Laternen) werden vom Deflicker etwas vorgezogen; die Handkurve hilft.
- Farbe weicht bei echten Raws von verbreiteten Raw-Entwicklern ab (A7 IV leicht lila, A6700 ohne Kamera-Matrix).

In eigenen Messungen an zwei Serien zeigte Lapsewerk 3–4× weniger Restflackern als Filme derselben Raws aus einem
anderen verbreiteten Zeitraffer-Ablauf (mit den damaligen Einstellungen).
