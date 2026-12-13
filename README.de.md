<!-- markdownlint-disable MD013 MD033 MD041 -->

<div align="center">

[English](README.md) | [Deutsch](README.de.md) | [Español](README.es.md) |
[Français](README.fr.md) | [日本語](README.ja.md) |
[Português do Brasil](README.pt-BR.md) | [简体中文](README.zh-CN.md)

</div>

<!-- markdownlint-enable MD013 MD033 MD041 -->

# 🧵 Netsuke

[![Ask DeepWiki](https://deepwiki.com/badge.svg)](
https://deepwiki.com/leynos/netsuke)

*Ein freundlicher Build-System-Compiler: YAML und Jinja hinein, Ninja hinaus.*

Netsuke verwandelt ein lesbares `Netsukefile` in einen validierten, statischen
Ninja-Build-Graph. Es hält die dynamische Arbeit in einem höherstufigen
Manifest und überlässt [Ninja](https://ninja-build.org/) die schnelle,
inkrementelle Ausführung.

Website: <https://df12.studio/netsuke>

______________________________________________________________________

## Warum Netsuke?

- **Lesbare Manifeste**: Beschreiben Sie Regeln, Ziele, Abhängigkeiten und
  Vorgaben in YAML statt in einer einrückungsempfindlichen Sprache.
- **Dynamische Planung**: Verwenden Sie Jinja-Variablen, Makros, `foreach`,
  `when` und Glob-Muster, bevor Netsuke den Build-Graph erstellt.
- **Statische Ausführung**: Prüfen Sie die erzeugte Ninja-Datei oder rendern
  Sie den Graphen, bevor Sie einen Build-Befehl ausführen.
- **Nützliche Diagnosen**: Erhalten Sie quellenbezogene Fehlermeldungen,
  lokalisierte Ausgaben, Fortschrittsanzeigen und maschinenlesbare, kanonische
  `--json`-Befehlsausgaben.
- **Keine bevorzugte Toolchain**: Verwenden Sie dasselbe Manifestmodell für
  Rust, C, Python, Webprojekte oder alles andere, das ein Befehl erzeugen kann.

______________________________________________________________________

## Schnellstart

### Voraussetzungen

Netsuke benötigt [Ninja](https://ninja-build.org/) im `PATH`. Die unten
genannten Linux-Pakete installieren es gleich mit.

Wer Netsuke aus dem Quellcode baut, benötigt zusätzlich die datierte
Rust-Nightly-Toolchain, die in [`rust-toolchain.toml`](rust-toolchain.toml)
festgelegt ist; `rustup` installiert sie in einem Checkout automatisch. Netsuke
wird mit dem Polonius-Borrow-Checker gebaut, der bis zur Stabilisierung
nightly-exklusiv bleibt; siehe
[ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md).
Eine vorgefertigte Binärdatei oder ein Paket benötigt gar keine Rust-Toolchain.

### Installation

Netsuke v0.1.0 ist über crates.io verfügbar. Wo
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) verfügbar ist,
sollte es bevorzugt werden: Es lädt eine vorgefertigte Release-Binärdatei
herunter und vermeidet die unten genannte Toolchain-Anforderung.

```sh
cargo binstall netsuke-build
```

Die Installation über die Registry erfolgt außerhalb eines
Repository-Checkouts, sodass die festgelegte Toolchain nicht automatisch
übernommen wird; wählen Sie sie explizit aus:

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Vorgefertigte Installationsprogramme sind über das
[v0.1.0-GitHub-Release](https://github.com/leynos/netsuke/releases/tag/v0.1.0)
verfügbar:

| Plattform | Architekturen                        | Pakete                           |
| --------- | ------------------------------------ | -------------------------------- |
| Linux     | x86-64 (`amd64`) und Arm64 (`arm64`) | Debian (`.deb`) und RPM (`.rpm`) |
| macOS     | Intel x86-64 und Apple Silicon Arm64 | Installationspaket (`.pkg`)      |
| Windows   | x64 und Arm64                        | Windows Installer (`.msi`)       |

Die Linux- und macOS-Pakete installieren die `netsuke`-Handbuchseite sowie
Shell-Vervollständigungen für Bash, Zsh und Fish. Die Linux-Pakete deklarieren
außerdem `ninja-build` als Abhängigkeit; bei Verwendung des macOS- oder
Windows-Installationsprogramms muss Ninja separat installiert werden.

Die Windows-MSI installiert nach `C:\Program Files\netsuke`, enthält
PowerShell-Hilfe und -Vervollständigung und aktualisiert `PATH` nicht. Sie
aktualisiert eine v0.1.0-beta4-Installation an Ort und Stelle und verschiebt
sie aus `C:\Program Files (x86)\netsuke`; entfernen Sie jeden `PATH`-Eintrag,
der noch auf das alte Verzeichnis verweist.

Installationspakete verfügen nicht über begleitende Prüfsummendateien; die
`cargo binstall`-Archive schon. Siehe das
[Benutzerhandbuch](docs/users-guide.md#install-netsuke) für
plattformspezifische Befehle, die Einrichtung der Shell-Vervollständigung und
die [Windows-Einrichtung](docs/users-guide.md#complete-windows-setup).

So installieren Sie den aktuellen Quell-Checkout mit Cargo:

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

Unter Linux linkt ein Checkout-Build mit
[`mold`](https://github.com/rui314/mold); installieren Sie es daher zuerst:
`make install-build-tools` entpackt das festgelegte Release nach
`~/.local/bin`, das anschließend im `PATH` liegen muss. macOS und Windows
benötigen nichts Zusätzliches. Das
[Benutzerhandbuch](docs/users-guide.md#build-from-a-source-checkout) erläutert
den Build-Standard und wie man ihn abwählt.

### Ihr erster Build

Erstellen Sie ein neues Verzeichnis und fügen Sie eine Datei namens
`Netsukefile` hinzu:

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Führen Sie Netsuke aus und prüfen Sie anschließend das Ergebnis:

```sh
netsuke
cat hello.txt
```

Der zweite Befehl gibt `Hello from Netsuke!` aus. Siehe das
[Schnellstart-Handbuch](docs/quickstart.md) für Variablen, Vorlagen und
`foreach`, und verwenden Sie danach den
[Leitfaden zur Vorlagen-Standardbibliothek](docs/stdlib-yaml-and-jinja-guide.md)
für jeden Pfad-, Sammlungs-, Dateisystem-, Zeit-, Befehls-, Umgebungs-, Glob-
und Netzwerk-Helfer.

______________________________________________________________________

## Netsukefiles aus der Praxis

Die Release-Admission-Canaries von Netsuke sind drei gepflegte
Downstream-Repositories, deren eigene `Netsukefile`-Manifeste echte
Qualitäts-Gates ausführen. Sie zeigen, wie Netsuke bestehende Rust-, Python-,
Dokumentations- und plattformübergreifende Workflows orchestriert, nicht nur
kleine synthetische Manifeste.

| Downstream-Beispiel | Fixiertes Manifest                                                                                                     | Was es demonstriert                                                                                                                                     |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Repovec Appliance   | [`Netsukefile`](https://github.com/leynos/repovec-appliance/blob/e8f9d709a53f504344230ef52298aeb20b5b7721/Netsukefile) | Serielles `all`-Aggregat; Formatierung, Linting und Tests für den gesamten Workspace; Paketerstellung für `repovec-core` ohne Cargos Verifikationsbuild |
| MXD                 | [`Netsukefile`](https://github.com/leynos/mxd/blob/737048017901868a885ae23dcd4c0473242eb765/Netsukefile)               | Von `MXD_BACKEND` ausgewählte Lanes für PostgreSQL, SQLite und `wireframe-only`, ohne Beeinflussung zwischen den Feature-Lanes                          |
| OrthoConfig         | [`Netsukefile`](https://github.com/leynos/ortho-config/blob/2e5c291a53720057d539fb4773efdbf25232f59f/Netsukefile)      | Gemischte Gates für Rust, Python, Markdown und generierte Konfiguration, einschließlich nativer Windows- und PowerShell-Validierung                     |

Die Links fixieren jedes Manifest auf die Revision, die sein Canary ausführt,
nicht auf den aktuellen Standardbranch des Repositories. Die
[Dokumentation der Release-Admission-Migrationscanaries](docs/release-admission-canaries.md)
erklärt die fixierten Revisionen, die Ausführung der Canaries, ihre bewussten
Migrationsgrenzen und ihre Beziehung zur Release-Zulassung
([#598](https://github.com/leynos/netsuke/issues/598), [PR #780](https://github.com/leynos/netsuke/pull/780)).

Dieselben Canaries laufen bei Pull Requests nur, wenn der Pull Request zur
Überprüfung freigegeben oder erneut geöffnet wird. Sie sind unverbindliche
Prüfungen, die einen Merge nie blockieren; ein einzelner Canary-Job kann daher
fehlschlagen, während der aggregierte Workflow Erfolg meldet. Die
Veröffentlichung ist fail-closed: Eine Release wird nur zugelassen, wenn jeder
Canary auf dem Release-Commit bestanden hat. Diese Manifeste sind gepflegte
Beispiele echter Orchestrierung und kein Beleg dafür, dass ein bestimmter Lauf
grün ist; das Verhalten der unverbindlichen Prüfungen beschreibt die
[CI-Untersuchung](https://github.com/leynos/netsuke/issues/1248).

______________________________________________________________________

## Funktionen

Netsuke v0.1.0 bietet:

- YAML-1.2-Manifest-Parsing mit Prüfung auf doppelte Schlüssel und
  Schemavalidierung;
- Jinja-Variablen, Makros, `foreach`, `when`, Glob-Muster,
  Umgebungs-Helfer, Erkennung ausführbarer Dateien und optionale
  Netzwerk-Helfer;
- wiederverwendbare Regeln, Ziele, Aktionen, Vorgaben sowie explizite,
  implizite und Ordnungsabhängigkeiten, einschließlich reiner
  Abhängigkeits-Aggregate, die kein Rezept benötigen;
- Ziel- und Aktionserkennung über `netsuke help targets`, einschließlich
  bedingter Einträge ohne Rezept-Rendering;
- einen deterministischen Zwischen-Build-Graph mit Prüfungen auf doppelte
  Ausgaben, fehlende Regeln und Zyklen;
- Ausführung veralteter Windows-Rezepte standardmäßig über Windows
  PowerShell, mit einem expliziten Git-Bash- oder MSYS2-Kompatibilitätspfad;
- Ninja-Erzeugung und -Ausführung sowie `clean` und eigenständige
  Manifesterzeugung;
- optionale `console: true`-Ziele, die lang laufende Ausgaben sofort
  anzeigen, sowie `dependency_order: serial` für Schritte, die der Reihe nach
  laufen müssen;
- reproduzierbare Abhängigkeitsgraphen als Graphviz-DOT oder
  eigenständiges, barrierefreies HTML;
- geschichtete Konfiguration, lokalisierte Ausgaben,
  Barrierefreiheitseinstellungen, Fortschrittsanzeigen, Phasenzeiten sowie
  versionierte JSON-Ergebnisse oder -Diagnosen;
- Shell-Vervollständigungen, eine Handbuchseite und PowerShell-Hilfe in den
  Release-Paketen;
- begrenzte Manifest-Auswertung, betreiberkontrollierte Richtlinien für
  Netzwerk- und `env()`-Zugriff sowie begrenzte Dateilesefilter;
- Unit-, Verhaltens-, Integrations-, Property-, Snapshot- und erste
  Kani-Verifikationsabdeckung.

Deterministische Emission ist eine zugesicherte Eigenschaft: Bei festem
Manifest, fester Umgebung, fester Plattform, fester Rezept-Shell-Auswahl und
fester Netsuke-Version erzeugt `netsuke generate` byte-identische Ausgabe,
einschließlich aller Dyndep-Begleitdateien. Byte-Stabilität über
Netsuke-Versionen, über Plattformen oder über Shell-Auswahlen hinweg wird
**nicht** zugesichert. Der
[Determinismus-Vertrag](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)
nennt die Zusicherung, ihre Vorbedingungen und ihre Ausnahmen.

______________________________________________________________________

## Sicherheit und Befehlsinterpolation

Ein `Netsukefile` führt Befehle aus und kann unreine Vorlagen-Helfer verwenden.
Behandeln Sie es wie ein `Makefile`: Prüfen Sie nicht vertrauenswürdige
Manifeste vor der Ausführung. Netsuke verringert einige Zitierfehler, ist aber
keine Sandbox. Auf POSIX-Shell-Routen führt die Shell selbst geschriebene
Backtick-Paare aus, wenn sie als Befehlssubstitution verwendet werden.

**Wovor Netsuke Sie nicht schützt.** Selbst geschriebene Backticks und `$( … )`
können Befehle ausführen. Unter Unix übergibt Ninja den Befehlstext an `sh -c`;
Netsuke bereinigt diesen Text nicht.

**Eingesetzte Werte werden nicht zitiert.** Beliebige Jinja-Werte, `raw`-
Blöcke und selbst geschriebene Shell-Fragmente werden zu gewöhnlichem
Rezepttext. Setzen Sie keine nicht vertrauenswürdigen Werte in Shell-Befehle
ein: Das Zitieren von Pfadplatzhaltern schützt diese Werte nicht.

**Was Netsuke umschreibt.** Nur `{{ ins }}` und `{{ outs }}` sind
Netsuke-Marker. Diese Menge ist in `command:`- und `script:`-Rezepten
identisch. Alle Dollarformen unten sowie `$PATH` bleiben in beiden Rezeptarten
Shell-Variablen. Netsuke verdoppelt ihre Dollarzeichen für Ninja, damit die
ausgewählte Shell sie unverändert erhält; Ninjas eigene Regelvariablen `$in` und
`$out` werden dadurch nicht verfügbar.

Tabelle 1: Zu Eingabe- oder Ausgabepfaden umgeschriebene Formen (`yes`
bedeutet: wird im aktiven Rezepttext umgeschrieben; siehe Hinweis unten).

| Form                                                | `command:`  | `script:`   |
| --------------------------------------------------- | ----------- | ----------- |
| `{{ ins }}`                                         | yes[^inert] | yes[^inert] |
| `{{ outs }}`                                        | yes[^inert] | yes[^inert] |
| `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` | no          | no          |

[^inert]: Auf POSIX- und Bash-Routen kopiert Netsuke Marker in Kommentaren und
    in Heredoc-Körpern als interne Token, statt sie zu expandieren; Marker in
    Heredoc-Begrenzern werden expandiert. Die Regeln für Heredoc-Begrenzer und
    -Körper, einschließlich der abgelehnten Formen, stehen unter
    [Sicherheitsgrenze im Benutzerhandbuch](docs/users-guide.md#review-the-safety-boundary).
    PowerShell-`command:`- und
    `script:`-Rezepte weisen Marker in einfachen und doppelten
    Anführungszeichen, Here-Strings, `$()` sowie direkt nach einem Backtick
    zurück. Ein Marker direkt neben einem von PowerShell erkannten einfachen
    Anführungszeichen (einschließlich typografischer Varianten) oder einem
    weiteren Marker wird ebenfalls zurückgewiesen:
    eigenständige einfach zitierte Literale könnten mit angrenzendem String- oder
    Argumenttext verschmelzen. PowerShell-Skripte behandeln Kommentare nicht als
    inerte Bereiche:
    gewöhnlicher Kommentartext lässt spätere ungequotete Marker zur
    Interpolation zu, aber scannerempfindliche Syntax nach einer Kommentargrenze
    oder einem `#` innerhalb eines Tokens kann spätere Marker vorsichtshalber
    zurückweisen. Dazu zählen Blockkommentar-Anfänge, Anführungszeichen,
    Backticks und Substitutionssyntax.
    Typografische PowerShell-Anführungszeichen führen ebenfalls dazu, dass
    spätere Marker vorsichtshalber scheitern. Im rohen nativen Befehlsbereich
    nach dem Stop-Parsing-Token `--%` werden Marker bis zum nächsten
    Zeilenumbruch oder Pipe-Zeichen abgelehnt; danach wird die Prüfung
    fortgesetzt. Ein Semikolon beendet diesen Bereich nicht. Marker gehören
    nicht in POSIX- und Bash-Kommentare oder Heredoc-Körper: Interne Token
    können dort im generierten Rezept verbleiben.

Mit einer vorhandenen Datei `input.txt` kopiert dieses POSIX-Manifest deren
Inhalt nach `output.txt` und prüft, ob die `PATH`-Variable der Shell nicht leer
ist:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

**Was Netsuke zitiert.** Automatisches Shell-Quoting erhalten nur Netsukes
eigene Pfadersetzungen. POSIX und Bash verwenden `shell-quote` und eine
kontextgerechte Kodierung; PowerShell kodiert Pfade nur an unzitierten
Einfügestellen als einfach zitierte Literale. Diese Kodierung ist innerhalb
einer bestehenden PowerShell-Zeichenfolge unsicher. Bei einer vorhandenen Datei
`input file.txt` übergibt dieses POSIX-Beispiel den Pfad als ein Argument und
erzeugt `output.txt`:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

**Backticks und Befehlssubstitution.** Netsuke weist Marker innerhalb von
Backtick-Befehlssubstitutionen auf POSIX und Bash sowie innerhalb von `$( … )`
auf allen Shell-Routen zurück, in beiden Rezeptarten. PowerShell verwendet
Backticks als Escapezeichen; Marker direkt nach einem Backtick und innerhalb von
`$( … )` werden in beiden Rezeptarten zurückgewiesen. Diese Markergrenze ist
eine zugesicherte Invariante.

Unabhängig davon weisen POSIX- und Bash-`command:`-Rezepte derzeit eine
ungerade Gesamtzahl von Backticks nach der Ersetzung zurück. Die konservative
Zählung umfasst auch Backticks in einfachen Anführungszeichen; sie ist kein
Shell-Parser. `script:`-Rezepte und PowerShell führen diese Zählung nicht aus.
Eine künftige Version kann ohne inkompatible Änderung mehr akzeptieren.
Ausgewogene, vom Autor geschriebene Befehlssubstitutionen bleiben aktiv.

Dieses POSIX-Manifest wird zurückgewiesen, bevor Ninja ausgeführt wird, weil
seine Marker in einer Backtick-Befehlssubstitution stehen. Führen Sie
`netsuke --locale en-GB generate` aus, um die Ursache zu sehen: Die
menschenlesbare Standardfehlerausgabe nennt `Invalid command interpolation:`
gefolgt von `recipe marker inside a protected shell region`. Die Diagnose
wiederholt niemals das Rezept, dessen gerenderter Text bereits einen aus der
Umgebung aufgelösten Wert enthalten kann.

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

**Die `shlex`-Prüfung.** POSIX- und Bash-`command:`-Rezepte müssen nach der
Ersetzung `shlex::split` bestehen oder erhalten beim Überführen in die
Zwischendarstellung dieselbe lokalisierte Diagnose. `script:`-Rezepte und
PowerShell umgehen diese Prüfung. Netsuke führt die zurückgegebenen Tokens
nicht aus. `shlex` nimmt keine Expansion vor und behandelt Backticks als
gewöhnliche Zeichen: Das Bestehen macht einen Befehl nicht sicher. Verwenden
Sie es nicht als Einschleusungsprüfung.

Zurückweisungen gehören zum beobachtbaren Vertrag, doch die genaue Menge
akzeptierter Eingaben ist keine Stabilitätszusage: Sie hängt von der beim
Erstellen von Netsuke aufgelösten `shlex`-Version ab. Wenn eine künftige
Version zuvor zurückgewiesenen Text akzeptiert, ist das keine inkompatible
Änderung; wenn sie zuvor akzeptierten Text zurückweist, ist das ein im
Changelog festzuhaltender Fehler, keine Richtlinienänderung.

**Stabilität und weiterführende Informationen.** Netsuke ist vor Version 1.0;
Schnittstellen können sich noch ändern. Die begrenzten Garantien oben machen
beliebige Rezepte nicht sicher. Shell-Routen werden in der
[Sicherheitsgrenze im Benutzerhandbuch](docs/users-guide.md#review-the-safety-boundary)
erläutert; die Entscheidungen stehen in
[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md).

______________________________________________________________________

## Release- und Entwicklungsstatus

Netsuke v0.1.0 ist das erste vollständige Release und für alltägliche lokale
Builds gut nutzbar. Es ist keine Erklärung, dass Netsuke fertig ist oder jede
Schnittstelle stabil ist: Die Compiler-Pipeline und der gewöhnliche lokale
Build-Workflow sind umfangreich, während die Kommandozeilenschnittstelle, das
Konfigurationsvokabular und das erweiterte Rezeptmodell vorläufig bleiben.

Legen Sie die Netsuke-Version in der Automatisierung fest und rechnen Sie
damit, dass sich einige Befehlsnamen, Flags, Diagnoseschemata und
Manifestdetails vor 1.0 ändern.

Bekannte Einschränkungen in v0.1.0:

- Rezepte bleiben Shell-Zeichenketten: Unix-Skripte verwenden
  `/bin/sh -e`, veraltete Windows-Rezepte verwenden standardmäßig Windows
  PowerShell, und der Windows-Bash-Kompatibilitätspfad ist ein ausdrückliches
  Opt-in; strukturierte ausführbare Argumente und Umgebungszuordnungen für
  Rezepte sind noch nicht implementiert;
- vom Compiler erzeugte Abhängigkeitsimporte wie GCC-Depfiles sind geplant,
  aber noch nicht Teil des Manifestmodells;
- `--json` gibt für jeden Befehl genau ein versioniertes Ergebnis- oder
  Diagnosedokument aus, aber das Schema kann sich vor 1.0 noch ändern;
- die Barrierefreiheit erfordert noch eine Überprüfung mit assistiven
  Technologien.

Sie aktualisieren von einer v0.1.0-Beta? Der
[Migrationsleitfaden](docs/v0-1-0-migration-guide.md) führt auf, was zu ändern
ist, geordnet nach der Beta, von der Sie kommen. Die Änderung, die die meisten
Manifeste betrifft: `$in` und `$out` sind jetzt in jedem Rezept gewöhnliche
Shell-Variablen; verwenden Sie `{{ ins }}` und `{{ outs }}` für die
Pfadersetzung von Netsuke.

Weitere Einzelheiten finden Sie unter
[Sicherheit und Befehlsinterpolation](#sicherheit-und-befehlsinterpolation)
sowie in der
[Sicherheitsgrenze im Benutzerhandbuch](docs/users-guide.md#review-the-safety-boundary).

______________________________________________________________________

## Der weitere Weg

Die Arbeit nach v0.1.0 ist um drei Prioritäten herum organisiert:

1. **Den Kommandozeilenvertrag stabilisieren**: die kanonischen Befehls-
   und Flag-Namen, nicht interaktive Sicherungen, stabile Exit-Codes, begrenzte
   Ausgaben und versionierte `--json`-Dokumente festigen.
2. **Rezepte sicherer und klarer machen**: strukturierte ausführbare
   Argumente, Umgebungszuordnungen, Compiler-Abhängigkeitsimporte und bessere
   Rückmeldungen zu bedingten Aktionen hinzufügen.
3. **Vertrauen stärken**: die Kani- und Property-Test-Abdeckung
   erweitern, die Barrierefreiheit mit assistiven Technologien überprüfen und
   Regressionsabdeckung für das Terminal-Rendering hinzufügen.

Langfristige Arbeiten untersuchen maschinenlesbaren Kontext, Profile,
Verlaufsdaten, Artefaktauslieferung und lokal-first-Rückmeldungen für
menschliche und agentenbasierte Workflows. Die [Roadmap](docs/roadmap.md)
verfolgt die detaillierte Reihenfolge und den aktuellen Fortschritt.

______________________________________________________________________

## Mehr erfahren

- [Schnellstart-Handbuch](docs/quickstart.md) — bauen Sie in fünf Minuten
  etwas.
- [Benutzerhandbuch](docs/users-guide.md) — Manifest- und
  Befehlsreferenz.
- [Template-Standardbibliothek](docs/stdlib-yaml-and-jinja-guide.md) —
  jeder Jinja-Helfer, mit Beispielen.
- [Migrationsleitfaden](docs/v0-1-0-migration-guide.md) — Umstieg von einer
  v0.1.0-Beta.
- [Design-Dokument](docs/netsuke-design.md) — Architektur und
  Design-Begründung.
- [Entwicklerhandbuch](docs/developers-guide.md) — Entwicklungsworkflow
  und Qualitätsprüfungen.
- [Roadmap](docs/roadmap.md) — abgeschlossene Grundlagen und geplante
  Arbeiten.

______________________________________________________________________

## Lizenz

ISC — siehe [LICENSE](LICENSE) für Einzelheiten.

______________________________________________________________________

## Mitwirken

Beiträge sind willkommen. Beginnen Sie mit dem
[Entwicklerhandbuch](docs/developers-guide.md); automatisierte Mitwirkende
sollten außerdem [AGENTS.md](AGENTS.md) befolgen.
