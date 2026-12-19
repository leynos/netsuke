# Lokalisierungsressourcen für die Netsuke-CLI.

runner.io.dyndep.retention = Die Aufbewahrung der generierten dyndep unter { $path } konnte nicht angewendet werden.
runner.io.dyndep.alias = Der generierte dyndep-Pfad { $path } ist ein symbolischer Link, ein Junction-Punkt oder kein Verzeichnis; ersetzen Sie ihn durch ein echtes Verzeichnis.
runner.io.dyndep.open = Das generierte dyndep-Verzeichnis { $path } konnte nicht geöffnet werden.
runner.io.phony.inspect = Der reservierte phony-Status unter { $path } konnte nicht geprüft werden.
runner.io.phony.reset = Der reservierte phony-Status unter { $path } konnte nicht bereinigt werden.
cli.about = Netsuke übersetzt YAML- + Jinja-Manifeste in Ninja-Build-Pläne.
cli.long_about = Netsuke wandelt YAML- + Jinja-Manifeste in reproduzierbare Ninja-Graphen um und führt Ninja mit sicheren Voreinstellungen aus.
cli.usage = { $usage }

# Hilfetext für globale Optionen.
cli.flag.file.help = Pfad zur zu verwendenden Netsuke-Manifestdatei.
cli.flag.directory.help = So ausführen, als wäre in diesem Verzeichnis gestartet worden.
cli.flag.config.help = Pfad zu einer Konfigurationsdatei; überspringt die automatische Suche.
cli.flag.jobs.help = Anzahl der parallelen Build-Jobs festlegen.
cli.flag.verbose.help = Ausführliche Diagnoseprotokolle und Zeitübersichten nach Abschluss aktivieren.
cli.flag.locale.help = Sprachkennung für CLI-Texte (zum Beispiel: en-US, de).
cli.flag.fetch_allow_scheme.help = Zusätzliche URL-Schemata, die der fetch-Helfer verwenden darf.
cli.flag.fetch_allow_host.help = Hostnamen, die bei aktivierter Standardsperre zugelassen sind.
cli.flag.fetch_block_host.help = Hostnamen, die immer blockiert werden, auch wenn sie anderweitig erlaubt sind.
cli.flag.fetch_default_deny.help = Alle Hosts standardmäßig sperren; nur die deklarierte Positivliste zulassen.
cli.flag.trust_project_fetch_policy.help = Der Projektkonfiguration erlauben, die Berechtigungen der fetch-Richtlinie zu erweitern.

cli.flag.manifest_evaluation_fuel.help = MiniJinja-Anweisungen für jede Manifest-Auswertung begrenzen.
cli.flag.manifest_fuel.help = MiniJinja-Anweisungen innerhalb eines Manifests begrenzen.
cli.flag.manifest_rendered_value_bytes.help = Die in einen einzelnen Manifestwert geschriebenen Bytes begrenzen.
cli.flag.manifest_rendered_manifest_bytes.help = Die insgesamt in ein Manifest geschriebenen Bytes begrenzen.
cli.flag.manifest_source_bytes.help = Die pro Manifest verbrauchten Bytes aus Template- und Makroquellen begrenzen.
cli.flag.manifest_foreach_cardinality.help = Die von einer foreach-Erweiterung verarbeiteten Werte begrenzen.
cli.flag.manifest_expanded_entries.help = Die aus einem Manifest erweiterten Ziele und Aktionen begrenzen.
cli.flag.manifest_expanded_bytes.help = Die von erweiterten foreach-Einträgen belegten Bytes begrenzen.
cli.flag.json.help = Maschinenlesbare JSON-Ausgabe erzeugen.
cli.flag.no_input.help = Niemals interaktive Eingaben lesen.
cli.flag.color.help = Richtlinie für Farbausgabe (auto, always, never).
cli.flag.emoji.help = Emoji-Richtlinie (auto, always, never).
cli.flag.progress.help = Richtlinie für Fortschrittsanzeige (auto, always, never).
cli.flag.accessibility.help = Richtlinie für barrierefreie Ausgabe (auto, on, off).
cli.flag.default_targets.help = Standard-Build-Ziele, wenn keine angegeben werden.

# Beschreibungen der Unterbefehle.
cli.subcommand.build.about = Im Manifest definierte Ziele bauen (Standard).
cli.subcommand.build.long_about = Die angeforderten Ziele bauen; ohne Angabe werden die Standardziele des Manifests verwendet.
cli.subcommand.clean.about = Build-Artefakte über Ninja entfernen.
cli.subcommand.clean.long_about = Eine temporäre Ninja-Datei erzeugen und anschließend `ninja -t clean` ausführen.
cli.subcommand.graph.about = Den Build-Abhängigkeitsgraphen ausgeben. Standardformat ist DOT.
cli.subcommand.graph.long_about = Das eingelesene Netsuke-Manifest in einen kanonischen Build-Graphen überführen und als Graphviz-DOT ausgeben oder mit `--html` als eigenständige HTML-Seite. Mit `--output <DATEI>` in eine Datei schreiben; `-` schreibt nach stdout.
cli.subcommand.generate.about = Das Ninja-Manifest erzeugen, ohne Ninja auszuführen.
cli.subcommand.generate.long_about = Das erzeugte Ninja-Manifest nach stdout schreiben oder in eine mit `--output` gewählte Datei.
cli.subcommand.help.about = Die Hilfe auf oberster Ebene oder die Hilfe für ein benanntes Thema anzeigen.
cli.subcommand.help.long_about = Ohne Thema entspricht dies `--help`. Verwenden Sie `help targets`, um den Ziel- und Aktionskatalog für die ausgewählte Datei anzuzeigen.

# Help catalogue headings and markers.
cli.help.actions_heading = Aktionen:
cli.help.targets_heading = Ziele:
cli.help.targets.about = Ziele und Aktionen im ausgewählten Manifest auflisten.
cli.help.targets.flag.edges.help = Abhängigkeitskanten und unverarbeitete Rezepte in die JSON-Ausgabe aufnehmen.
cli.help.default_marker = Standard
cli.help.conditional_marker = bedingt

# Hilfetext für Optionen des Unterbefehls build.
cli.subcommand.build.flag.targets.help = Zu bauende Ziele (ohne Angabe gelten die Standardziele des Manifests).

# Hilfetext für Optionen des Unterbefehls graph.
cli.subcommand.graph.flag.html.help = Den Graphen statt als DOT als eigenständige HTML-Seite rendern.
cli.subcommand.graph.flag.output.help = Das Graph-Artefakt in DATEI schreiben; `-` für stdout verwenden.

# Hilfetext für Optionen des Unterbefehls generate.
cli.subcommand.generate.flag.output.help = Das erzeugte Ninja-Manifest statt nach stdout in DATEI schreiben.

# Validierungsfehler der CLI.
cli.validation.jobs.invalid_number = { $value } ist keine gültige Zahl.
cli.validation.jobs.out_of_range = Die Job-Anzahl muss zwischen { $min } und { $max } liegen.
cli.validation.scheme.empty = Das Schema darf nicht leer sein.
cli.validation.scheme.invalid_start = Das Schema „{ $scheme }“ muss mit einem ASCII-Buchstaben beginnen.
cli.validation.scheme.invalid = Ungültiges Schema „{ $scheme }“.
cli.validation.locale.empty = Die Sprachkennung darf nicht leer sein.
cli.validation.locale.invalid = Ungültige Sprachkennung „{ $locale }“.
cli.validation.color.invalid = Ungültige Farbrichtlinie „{ $value }“. Gültige Optionen: auto, always, never.
cli.validation.emoji.invalid = Ungültige Emoji-Richtlinie „{ $value }“. Gültige Optionen: auto, always, never.
cli.validation.progress.invalid = Ungültige Fortschrittsrichtlinie „{ $value }“. Gültige Optionen: auto, always, never.
cli.validation.accessibility.invalid = Ungültige Barrierefreiheitsrichtlinie „{ $value }“. Gültige Optionen: auto, on, off.
cli.validation.config.expected_object = Die eingelesenen CLI-Werte sollten als Objekt serialisiert werden, erhalten wurde { $value }.

# Fehlermeldungen von Clap.
clap-error-missing-argument = Erforderliches Argument fehlt: { $argument }
clap-error-missing-subcommand = Unterbefehl fehlt. Verfügbare Optionen: { $valid_subcommands }
clap-error-unknown-argument = Unbekanntes Argument: { $argument }
clap-error-invalid-value = Ungültiger Wert für { $argument }: { $value }
clap-error-too-many-values = Unerwarteter Wert für { $argument }: { $value }
clap-error-invalid-subcommand = Unbekannter Unterbefehl: { $subcommand }
# Hinweis: value-validation ist bewusst anders formuliert als invalid-value, um
# Fehler eigener Validierer (ErrorKind::ValueValidation) von Typkonflikten
# (ErrorKind::InvalidValue) zu unterscheiden.
clap-error-value-validation = Validierung fehlgeschlagen für { $argument }: { $value }
clap-error-invalid-utf8 = In einem oder mehreren Argumenten wurde ungültiges UTF-8 gefunden.

# Fehler und Kontexte des Runners.
runner.manifest.not_found = Manifest „{ $manifest_name }“ wurde in { $directory } nicht gefunden.
runner.manifest.not_found.help = Stellen Sie sicher, dass das Manifest existiert, oder geben Sie `--file` mit dem richtigen Pfad an.
runner.manifest.path_missing_name = Der Manifestpfad „{ $path }“ enthält keinen Dateinamen.
cli.file.non_utf8 = Der Manifestpfad „{ $path }“ ist kein gültiges UTF-8.
runner.manifest.directory_label = Verzeichnis `{ $directory }`
runner.manifest.current_directory_label = das aktuelle Verzeichnis
runner.manifest.default_not_declared = Der Manifest-Standardwert '{ $default }' bezeichnet keine deklarierte Aktion oder kein Ziel.
runner.context.network_policy = Die Netzwerkrichtlinie konnte nicht erstellt werden.
runner.context.load_manifest = Das Manifest unter { $path } konnte nicht geladen werden.
runner.context.build_graph = Aus dem Manifest konnte kein Graph erstellt werden.
runner.context.generate_ninja = Das Ninja-Manifest konnte nicht erzeugt werden.
runner.context.render_graph = Das Graph-Artefakt konnte nicht gerendert werden.
runner.help.targets_edges_require_json = Die Option --edges erfordert --json auf oberster Ebene.
runner.ninja.spawn_failed = Das Ninja-Programm `{ $program }` konnte nicht gestartet werden.
runner.ninja.spawn_failed.help = Installieren Sie Ninja und stellen Sie sicher, dass `{ $program }` ausführbar ist, oder setzen Sie NETSUKE_NINJA auf den Pfad einer ausführbaren Ninja-Datei.
runner.ninja.build_failed = Ninja hat einen Build-Fehler gemeldet { $status }.
runner.ninja.tool_failed = Das Ninja-Werkzeug `{ $tool }` hat einen Fehler gemeldet { $status }.

runner.io.create_temp_file = Die temporäre Ninja-Datei konnte nicht erstellt werden.
runner.io.write_temp_ninja = Die temporäre Ninja-Datei konnte nicht geschrieben werden.
runner.io.flush_temp_ninja = Die temporäre Ninja-Datei konnte nicht geleert werden.
runner.io.sync_temp_ninja = Die temporäre Ninja-Datei konnte nicht synchronisiert werden.
runner.io.create_parent_dir = Das übergeordnete Verzeichnis { $path } konnte nicht erstellt werden.
runner.io.create_ninja_file = Die Ninja-Datei unter { $path } konnte nicht erstellt werden.
runner.io.write_ninja_file = Die Ninja-Datei unter { $path } konnte nicht geschrieben werden.
runner.io.flush_ninja_file = Die Ninja-Datei unter { $path } konnte nicht geleert werden.
runner.io.sync_ninja_file = Die Ninja-Datei unter { $path } konnte nicht synchronisiert werden.
runner.io.open_ambient_dir = Das umgebende Verzeichnis konnte nicht geöffnet werden.
cli.directory.non_utf8 = Der Pfad des Arbeitsverzeichnisses ist kein gültiges UTF-8. ({ $path })
runner.io.no_existing_ancestor = Für { $path } existiert kein übergeordnetes Verzeichnis.
runner.io.derive_relative_path = Der relative Ninja-Pfad konnte nicht abgeleitet werden.
runner.io.non_utf8_path = Pfade ohne gültiges UTF-8 werden nicht unterstützt (Pfad: { $path }).
runner.io.write_stdout = Das Ninja-Manifest konnte nicht nach stdout geschrieben werden.
runner.io.flush_stdout = stdout konnte nicht geleert werden.
runner.io.dyndep.create_dir = Das dyndep-Verzeichnis { $path } konnte nicht erstellt werden.
runner.io.dyndep.read = Die generierte dyndep-Datei unter { $path } konnte nicht gelesen werden.
runner.io.dyndep.write = Die generierte dyndep-Datei unter { $path } konnte nicht geschrieben werden.
runner.io.dyndep.rename = Die generierte dyndep-Datei unter { $path } konnte nicht finalisiert werden.
runner.io.dyndep.corrupt = Die generierte dyndep-Datei unter { $path } stimmt nicht mit dem erwarteten Inhalt überein; entfernen Sie nur diese Datei und versuchen Sie es erneut.
runner.io.dyndep.temp_collisions = Nach wiederholten Namenskollisionen konnte keine eindeutige temporäre dyndep-Datei für { $path } erstellt werden.
runner.io.dyndep.too_large = Die generierte dyndep-Datei unter { $path } überschreitet die Prüfgrenze von { $limit } Byte.

# Manifest-Diagnosen.
manifest.parse = Das Parsen des Manifests ist fehlgeschlagen.
manifest.schema_version.missing = [netsuke::manifest::schema_version] Das Manifest muss 'netsuke_version' angeben.
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' muss eine semantische Versionsfreigabe im Format MAJOR.MINOR.0 sein.
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } deklariert das Manifest-Schema { $declared }, aber Netsuke unterstützt Schema { $supported }.
manifest.schema_version.help = Geben Sie die exakt unterstützte Schema-Version im Format MAJOR.MINOR.0 ohne Vorabversions- oder Build-Metadaten an.
manifest.structure_error = Strukturfehler im Manifest bei { $name }: { $details }
manifest.yaml.parse = YAML-Fehler in Zeile { $line }, Spalte { $column }: { $details }
manifest.yaml.label = ungültiges YAML
manifest.yaml.hint.tabs = YAML erlaubt keine Tabulatoren; verwenden Sie Leerzeichen zur Einrückung.
manifest.yaml.hint.list_item = YAML-Listeneinträge müssen mit „-“ beginnen und korrekt eingerückt sein.
manifest.yaml.hint.expected_colon = Das sieht nach einem Mapping-Eintrag aus; nach dem Schlüssel fehlt ein „:“.
manifest.yaml.hint.mapping_values = YAML-Mappings benötigen nach „:“ einen Wert (oder einen eingerückten Block).
manifest.yaml.hint.invalid_token = Das YAML-Token ist ungültig oder unerwartet.
manifest.yaml.hint.escape = Maskieren Sie Backslashes oder entfernen Sie ungültige Escape-Sequenzen.
manifest.env.missing = Eine erforderliche Umgebungsvariable ist nicht gesetzt.
manifest.env.invalid_utf8 = Eine Umgebungsvariable enthält ungültiges UTF-8.
manifest.env.blocked = Der Zugriff auf eine Umgebungsvariable ist gesperrt.
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = Der default von env muss eine Zeichenkette sein, empfangen wurde { $kind }.
manifest.vars.not_object = `vars` im Manifest muss eine Zuordnung bzw. ein Objekt sein.
manifest.vars.reserved_name = Der `vars`-Schlüssel '{ $name }' im Manifest ist für eine integrierte Vorlagenfunktion reserviert; benennen Sie die Variable um.
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] Die Vorlagenüberlagerung '{ $name }' kollidiert mit dem Namensraum { $kind }; benennen Sie die Überlagerung um.
manifest.read_failed = Das Manifest unter { $path } konnte nicht gelesen werden.
manifest.resolve_workspace_root = Das Wurzelverzeichnis des Arbeitsbereichs konnte nicht ermittelt werden.
manifest.workspace_non_utf8 = Der Wurzelpfad des Arbeitsbereichs „{ $path }“ ist kein gültiges UTF-8.
manifest.path_non_utf8 = Der Pfad des Manifests „{ $manifest }“ ist kein gültiges UTF-8: { $path }.
manifest.path_missing_name = Der Manifestpfad „{ $path }“ enthält keinen Dateinamen.
manifest.open_workspace_failed = Der Arbeitsbereich { $workspace } konnte für das Manifest { $manifest } nicht geöffnet werden.
manifest.foreach.not_iterable = Der Ausdruck `foreach` ist nicht iterierbar.
manifest.foreach.serialise_item = Das foreach-Element konnte nicht serialisiert werden.
manifest.when.empty = Der Ausdruck `when` darf nicht leer sein.
manifest.when.eval_error = Der Ausdruck `when` „{ $expr }“ konnte nicht ausgewertet werden.
manifest.when.template_error = Die Vorlage `when` „{ $expr }“ konnte nicht gerendert werden.
manifest.target.vars_not_object = `vars` des Ziels muss ein Objekt sein, erhalten wurde { $value }.
manifest.vars.entry_not_object = Ein `vars`-Eintrag des Manifests muss ein Objekt sein.
manifest.field_not_string = Das Feld „{ $field }“ muss eine Zeichenkette sein.
manifest.expression.parse_error = Der Ausdruck { $name } konnte nicht geparst werden.
manifest.expression.eval_error = Der Ausdruck { $name } konnte nicht ausgewertet werden.

# Diagnosen zu Manifest-Makros.
manifest.macro.signature_missing_identifier = Der Makro-Signatur fehlt ein Bezeichner.
manifest.macro.signature_missing_params = Der Makro-Signatur fehlen Parameter.
manifest.macro.compile_failed = Das Makro { $name } konnte nicht kompiliert werden.
manifest.macro.sequence_invalid = Makros müssen als Zuordnung von Namen zu Vorlagen definiert werden.
manifest.macro.register_failed = Die Manifest-Makros konnten nicht registriert werden.
manifest.macro.not_initialised = Die Makro-Umgebung ist nicht initialisiert.
manifest.macro.caller_invalid = Der Makro-Aufrufer muss eine Zeichenkette sein.
manifest.macro.template_load_failed = Die Makro-Vorlage konnte nicht geladen werden.
manifest.macro.init_failed = Die Makro-Umgebung konnte nicht initialisiert werden.
manifest.macro.missing = Das Makro { $name } fehlt.
manifest.macro.call_block_order_hint = Ein Aufrufblock hat den globalen Makro-Fallback erreicht. Verschieben Sie ein später definiertes aufgerufenes Makro vor das aufrufende Makro. Eine Umordnung kann einen Aufrufblock, der aus einem `when`-Ausdruck erreicht wird, nicht beheben; vermeiden Sie ihn auf diesem Pfad.

# Glob-Fehler im Manifest.
manifest.glob.unmatched_brace = Ungültiges Glob-Muster „{ $pattern }“: „{ $character }“ ohne Gegenstück an Position { $position }.
manifest.glob.invalid_pattern = Ungültiges Glob-Muster „{ $pattern }“: { $detail }.
manifest.glob.unknown_pattern_error = unbekannter Musterfehler.
manifest.glob.io_failed = Glob für „{ $pattern }“ fehlgeschlagen: { $detail }.
manifest.glob.unknown_io_error = unbekannter E/A-Fehler.
manifest.command_list_empty = Das Feld „command“ darf nicht leer sein: Geben Sie eine Befehlszeichenkette oder eine nicht leere Liste an.
manifest.command_isolation_recipe = Das Feld „command_isolation“ erfordert ein Rezept mit einer Befehlsliste.
manifest.command_isolation_scalar = „command_isolation: isolated“ erfordert eine Befehlsliste.
manifest.console_dependency_only = Einträge, die nur Abhängigkeiten angeben, können den Konsolen-Pool nicht auswählen.

# Fehler der Zwischendarstellung.
ir.rule_not_found = Die vom Ziel „{ $target }“ referenzierte Regel „{ $rule }“ wurde nicht gefunden.
ir.multiple_rules = Das Ziel „{ $target }“ muss genau eine Regel referenzieren, erhalten wurde { $rules }.
ir.multiple_rules_truncated = Das Ziel „{ $target }“ muss genau eine Regel referenzieren, erhalten wurde { $rules } und { $omitted ->
    [one] { $omitted } weiterer Name.
   *[other] { $omitted } weitere Namen.
}
ir.empty_rule = Das Ziel „{ $target }“ muss eine Regel referenzieren.
ir.duplicate_outputs = Doppelte Ausgaben erkannt: { $outputs }.
ir.circular_dependency = Zyklische Abhängigkeit erkannt: { $cycle }.
ir.action_serialisation = Die Aktion konnte nicht serialisiert werden: { $details }.
ir.invalid_command = Ungültige Befehlsinterpolation: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = Rezeptmarkierung in einem geschützten Shell-Bereich
ir.invalid_command_reason.marker_in_here_string = Rezeptmarkierung in einem PowerShell-Here-String
ir.invalid_command_reason.marker_in_raw_argument = Rezeptmarkierung in unverarbeiteten Argumenten eines nativen Befehls
ir.invalid_command_reason.escape_before_marker = Escape-Sequenz vor einer Rezeptmarkierung
ir.invalid_command_reason.unsupported_marker_position = Rezeptmarkierung an einer nicht unterstützten Quelltextposition
ir.invalid_command_reason.unmatched_backtick = nicht gepaartes Graviszeichen
ir.invalid_command_reason.unparseable_command = nicht analysierbare Shell-Syntax
ir.invalid_command_reason.ambiguous_ansi_c_quote = ANSI-C-Zeichenkette mit Escape-Sequenz
ir.heredoc_delimiter_reason.missing_delimiter = nicht unterstützte Heredoc-Begrenzersyntax: fehlender Begrenzer
ir.heredoc_delimiter_reason.unclosed_quote = nicht unterstützte Heredoc-Begrenzersyntax: nicht geschlossenes Anführungszeichen
ir.heredoc_delimiter_reason.trailing_backslash = nicht unterstützte Heredoc-Begrenzersyntax: abschließender umgekehrter Schrägstrich
ir.heredoc_delimiter_reason.line_continuation = nicht unterstützte Heredoc-Begrenzersyntax: Zeilenfortsetzung
ir.heredoc_delimiter_reason.unsupported_expansion = nicht unterstützte Heredoc-Begrenzersyntax: Expansion
ir.heredoc_delimiter_reason.unsupported_command_substitution = nicht unterstützte Heredoc-Begrenzersyntax: Befehlssubstitution
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = nicht unterstützte Heredoc-Begrenzersyntax: gerenderter Begrenzer
ir.heredoc_boundary_reason.foreign_frame = nicht unterstützte Heredoc-Grenze: Deklaration und Befehlszeile liegen in verschiedenen Bereichen
ir.heredoc_boundary_reason.backtick_newline = nicht unterstützte Heredoc-Grenze: Zeilenumbruch in einer Befehlssubstitution
ir.heredoc_boundary_reason.arithmetic_newline = nicht unterstützte Heredoc-Grenze: Zeilenumbruch in einer arithmetischen Expansion
ir.heredoc_boundary_reason.parameter_expansion_newline = nicht unterstützte Heredoc-Grenze: Zeilenumbruch in einer Parameterexpansion
ir.unplaced_case = Nicht unterstützte Befehlsersetzung: 'case' außerhalb einer erkannten Befehlsposition (schreiben Sie es zuerst in der Ersetzung, nach einem Trennzeichen oder am Anfang einer Klammergruppe).
ir.ambiguous_substitution_boundary = Mehrdeutige Grenze der Befehlsersetzung bei Zeichen { $position }; trennen Sie die schließende Klammer der Ersetzung vom folgenden '#'.
ir.unfinished_power_shell_region = Der PowerShell-Befehlslisteneintrag { $entry } endet innerhalb von { $region }; schließen Sie den Bereich oder führen Sie den Eintrag mit dem nächsten zusammen.
ir.recipe_expansion_budget_exceeded = Die Rezepterweiterung hat das Bytebudget des Manifests beim Grenzwert { $limit } überschritten.

# Fehler bei der Ninja-Erzeugung.
ninja_gen.missing_action = Die von einer Build-Kante referenzierte Aktion „{ $id }“ fehlt.
ninja_gen.invalid_action_id = Der Aktionsbezeichner '{ $id }' ist kein gültiger Ninja-Regelname; Bezeichner dürfen nicht leer sein und nur ASCII-Buchstaben, Ziffern sowie '_', '.' und '-' enthalten.
ninja_gen.reserved_action_id = Der Aktionsbezeichner '{ $id }' benennt die in Ninja eingebaute Regel; wählen Sie einen anderen Aktionsschlüssel.
ninja_gen.console_dependency_only = Die Build-Kante „{ $output }“ kann den Konsolen-Pool nicht auswählen, weil ihre Aktion nur Abhängigkeiten enthält.
ninja_gen.console_pool_conflict = Die Build-Kante „{ $output }“ wählt den Konsolen-Pool aus, aber ihre Aktion fordert den benutzerdefinierten Pool „{ $pool }“ an.
ninja_gen.format = Die Ausgabe des Ninja-Manifests konnte nicht formatiert werden.
ninja_gen.dyndep_files_required = Dieser Build erfordert ein generiertes Ninja-Bundle; verwenden Sie `netsuke build`, `netsuke clean` oder `netsuke generate`, damit die dyndep-Dateien materialisiert werden.
ninja_gen.reserved_output_path = Der Pfad '{ $path }' ist für den generierten Build-Zustand von Netsuke reserviert.
ninja_gen.unsupported_path_character = Der Pfad '{ $path }' enthält das nicht unterstützte Ninja-Pfadzeichen '{ $character }'.
ninja_gen.progress.inline = Wird gebaut: { $name }
ninja_gen.progress.command_list = { $count ->
    [one] Wird gebaut: { $name } ({ $count } Befehl)
   *[other] Wird gebaut: { $name } ({ $count } Befehle)
}

# Validierung von Host-Mustern.
host_pattern.empty = Das Host-Muster darf nicht leer sein.
host_pattern.contains_scheme = Das Host-Muster „{ $pattern }“ darf kein URL-Schema enthalten.
host_pattern.contains_slash = Das Host-Muster „{ $pattern }“ darf kein „/“ enthalten.
host_pattern.missing_suffix = Das Host-Muster „{ $pattern }“ muss nach „*.“ ein Suffix enthalten.
host_pattern.empty_label = Das Host-Muster „{ $pattern }“ enthält ein leeres Label.
host_pattern.invalid_chars = Das Host-Muster „{ $pattern }“ enthält ungültige Zeichen.
host_pattern.invalid_label_edge = Labels des Host-Musters „{ $pattern }“ dürfen nicht mit „-“ beginnen oder enden.
host_pattern.label_too_long = Das Host-Muster „{ $pattern }“ enthält ein Label mit mehr als 63 Zeichen.
host_pattern.too_long = Das Host-Muster „{ $pattern }“ überschreitet die Grenze von 255 Zeichen.

# Netzwerkrichtlinie.
network_policy.scheme.empty = Das Schema darf nicht leer sein.
network_policy.scheme.invalid = Das Schema „{ $scheme }“ enthält ungültige Zeichen.
network_policy.allowlist.empty = Die Host-Positivliste darf nicht leer sein.
network_policy.scheme.not_allowed = Das Schema „{ $scheme }“ ist nicht zugelassen.
network_policy.missing_host = Der URL fehlt ein Host.
network_policy.host.blocked = Der Host „{ $host }“ ist durch die Richtlinie blockiert.
network_policy.host.not_allowlisted = Der Host „{ $host }“ steht nicht auf der Positivliste.

# Konfiguration der Standardbibliothek.
stdlib.config.default_fetch_cache_invalid = Der voreingestellte Pfad des fetch-Caches muss relativ sein.
stdlib.config.default_which_cache_invalid = Die voreingestellte Kapazität des which-Caches muss positiv sein.
stdlib.config.workspace_root_absolute = Der Wurzelpfad des Arbeitsbereichs muss absolut sein.
stdlib.config.file_read_limit_positive = Das Leselimit für Dateien muss positiv sein.
stdlib.config.fetch_response_limit_positive = Das Antwortlimit von fetch muss positiv sein.
stdlib.config.command_output_limit_positive = Das Limit für erfasste Befehlsausgaben muss positiv sein.
stdlib.config.command_stream_limit_positive = Das Stream-Limit für Befehle muss positiv sein.
stdlib.config.which_cache_capacity_positive = Die Kapazität des which-Caches muss positiv sein.
stdlib.config.skip_dir_empty = Einträge zu übersprungenen Verzeichnissen dürfen nicht leer sein.
stdlib.config.skip_dir_navigation = Einträge zu übersprungenen Verzeichnissen dürfen kein „..“ enthalten.
stdlib.config.skip_dir_separator = Einträge zu übersprungenen Verzeichnissen dürfen keine Pfadtrenner enthalten.
stdlib.config.fetch_cache_empty = Der Pfad des fetch-Caches darf nicht leer sein.
stdlib.config.fetch_cache_not_relative = Der Pfad des fetch-Caches muss relativ sein, erhalten wurde { $path }.
stdlib.config.fetch_cache_escapes = Der Pfad des fetch-Caches darf den Arbeitsbereich nicht verlassen: { $path }.
stdlib.config.open_workspace_root = Das aktuelle Verzeichnis konnte nicht als Wurzel des stdlib-Arbeitsbereichs geöffnet werden.
stdlib.config.resolve_cwd = Das aktuelle Verzeichnis konnte nicht als Wurzel des stdlib-Arbeitsbereichs ermittelt werden.
stdlib.config.cwd_non_utf8 = Das aktuelle Verzeichnis enthält Komponenten ohne gültiges UTF-8: { $path }.

# Diagnosen des fetch-Helfers.
stdlib.fetch.url_invalid = Ungültige URL „{ $url }“: { $details }.
stdlib.fetch.disallowed = Die URL „{ $url }“ ist nicht zugelassen: { $details }.
stdlib.fetch.failed = „{ $url }“ konnte nicht abgerufen werden: { $details }.
stdlib.fetch.redirect_loop = Bei „{ $url }“ wurde eine Weiterleitungsschleife erkannt.
stdlib.fetch.redirect_limit_exceeded = Das Limit von { $limit } Weiterleitungen wurde beim Abrufen von „{ $url }“ überschritten.
stdlib.fetch.redirect_location_invalid = Ungültiges Weiterleitungsziel „{ $location }“ von „{ $url }“: { $details }.
stdlib.fetch.redirect_disallowed = Die Weiterleitungs-URL „{ $url }“ ist nicht zugelassen: { $details }.
stdlib.fetch.redirect_location_missing = Die Weiterleitungsantwort von „{ $url }“ enthielt keinen Location-Header.
stdlib.fetch.cache_read_failed = Der Cache-Eintrag „{ $name }“ konnte nicht gelesen werden: { $details }.
stdlib.fetch.cache_open_failed = Der Cache-Eintrag „{ $name }“ konnte nicht geöffnet werden: { $details }.
stdlib.fetch.response_read_failed = Die Antwort von „{ $url }“ konnte nicht gelesen werden: { $details }.
stdlib.fetch.response_buffer_overflow = Pufferüberlauf beim Lesen von „{ $url }“.
stdlib.fetch.cache_write_failed = Der Cache für „{ $url }“ konnte nicht geschrieben werden: { $details }.
stdlib.fetch.response_limit_exceeded = Die Antwort von „{ $url }“ überschritt das Limit von { $limit } Byte.
stdlib.fetch.cache_limit_exceeded = Die zwischengespeicherte Antwort „{ $name }“ überschritt das Limit von { $limit } Byte.
stdlib.fetch.io_failed = { $action } für { $path } fehlgeschlagen: { $details }.
stdlib.fetch.action.sync_cache = Synchronisieren des fetch-Caches
stdlib.fetch.action.create_cache_dir = Erstellen des fetch-Cache-Verzeichnisses
stdlib.fetch.action.open_cache_dir = Öffnen des fetch-Cache-Verzeichnisses
stdlib.fetch.action.stat_cache = Abfragen des fetch-Cache-Eintrags
stdlib.fetch.action.open_cache_entry = Öffnen des fetch-Cache-Eintrags

# Diagnosen des Befehlshelfers.
stdlib.command.location = Befehl „{ $command }“ in der Vorlage „{ $template }“
stdlib.command.spawn_failed = { $location } konnte nicht gestartet werden: { $details }.
stdlib.command.io_failed = { $location } fehlgeschlagen: { $details }.
stdlib.command.closed_input_early = Die Eingabe wurde geschlossen, bevor das Schreiben an den Befehl abgeschlossen war.
stdlib.command.broken_pipe = Unterbrochene Pipe beim Ausführen von { $location }: { $details }.
stdlib.command.terminated_by_signal = { $location } wurde durch ein Signal beendet.
stdlib.command.exited_with_status = { $location } wurde mit Status { $status } beendet.
stdlib.command.output_limit_exceeded = { $location } überschritt das { $mode }-Limit von { $limit } Byte für { $stream }.
stdlib.command.timeout = { $location } überschritt die Zeitgrenze von { $seconds } Sekunden.
stdlib.command.exit_status_suffix = (Exit-Status { $status })
stdlib.command.signal_suffix = (durch Signal beendet)
stdlib.command.shell.empty = Der Shell-Befehl darf nicht leer sein.
stdlib.command.grep.empty_pattern = Das grep-Muster darf nicht leer sein.
stdlib.command.grep.flags_not_string = grep-Flags müssen Zeichenketten sein.
stdlib.command.quote.invalid = { $arg } konnte nicht in Anführungszeichen gesetzt werden: { $details }.
stdlib.command.quote.line_break = Argumente mit Wagenrücklauf oder Zeilenumbruch lassen sich nicht sicher in Anführungszeichen setzen.
stdlib.command.input_undefined = Der Eingabewert ist nicht definiert.
stdlib.command.tempfile.root_required = Zum Anlegen temporärer Befehlsdateien wird die Wurzel des Arbeitsbereichs benötigt.
stdlib.command.tempfile.create_failed = Die temporäre Befehlsdatei konnte nicht erstellt werden: { $details }.
stdlib.command.options.invalid_utf8 = Der Schlüssel einer Befehlsoption muss gültiges UTF-8 sein.
stdlib.command.option.mode_not_string = Der Ausgabemodus muss eine Zeichenkette sein.
stdlib.command.options.invalid_type = Befehlsoptionen müssen ein Objekt sein.
stdlib.command.output.mode_unsupported = Nicht unterstützter Ausgabemodus „{ $mode }“.
stdlib.command.output.mode.capture = Erfassung
stdlib.command.output.mode.streaming = Streaming
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } ist unter `netsuke test` nicht verfügbar.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote erwartet eine Zeichenkette, erhielt aber { $kind }.
stdlib.shell.quote.control_character = Ein Wert mit Nullbyte, Wagenrücklauf oder Zeilenumbruch kann nicht in Anführungszeichen gesetzt werden.
stdlib.shell.dialect_invalid = Unbekannter Shell-Dialekt { $dialect }; erwartet wird einer von { $accepted }.
stdlib.shell.dialect_not_string = Die Option dialect von shell muss eine Zeichenkette sein, empfangen wurde { $kind }.
stdlib.shell.join.not_sequence = shell_join erwartet eine Sequenz, erhielt aber { $kind }.
stdlib.shell.join.item_not_string = Element { $index } von shell_join ist { $kind }, keine Zeichenkette.
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join würde beim Element { $index } die Obergrenze von { $limit } Byte kodierter Ausgabe überschreiten. Kürzen Sie die zusammengefügte Sequenz.
stdlib.shell.positional_option = { $filter } nimmt seine Optionen als Schlüsselwort an; schreiben Sie { $example }.

# Diagnosen des Pfadhelfers.
stdlib.path.io.failed = { $action } für { $path } fehlgeschlagen ({ $label }).
stdlib.path.io.failed_with_detail = { $action } für { $path } fehlgeschlagen: { $detail }.
stdlib.path.io.failed_with_label_and_detail = { $action } für { $path } fehlgeschlagen ({ $label }): { $detail }.
stdlib.path.io.not_found = nicht gefunden
stdlib.path.io.permission_denied = Zugriff verweigert
stdlib.path.io.already_exists = existiert bereits
stdlib.path.io.invalid_input = ungültige Eingabe
stdlib.path.io.invalid_data = ungültige Daten
stdlib.path.io.timed_out = Zeitüberschreitung
stdlib.path.io.interrupted = unterbrochen
stdlib.path.io.would_block = würde blockieren
stdlib.path.io.write_zero = null Bytes geschrieben
stdlib.path.io.unexpected_eof = unerwartetes Dateiende
stdlib.path.io.broken_pipe = unterbrochene Pipe
stdlib.path.io.connection_refused = Verbindung abgelehnt
stdlib.path.io.connection_reset = Verbindung zurückgesetzt
stdlib.path.io.connection_aborted = Verbindung abgebrochen
stdlib.path.io.not_connected = nicht verbunden
stdlib.path.io.addr_in_use = Adresse bereits belegt
stdlib.path.io.addr_not_available = Adresse nicht verfügbar
stdlib.path.io.out_of_memory = kein Speicher mehr
stdlib.path.io.unsupported = nicht unterstützt
stdlib.path.io.file_too_large = Datei zu groß
stdlib.path.io.resource_busy = Ressource belegt
stdlib.path.io.executable_busy = ausführbare Datei belegt
stdlib.path.io.deadlock = Verklemmung
stdlib.path.io.crosses_devices = überschreitet Gerätegrenzen
stdlib.path.io.too_many_links = zu viele Verknüpfungen
stdlib.path.io.invalid_filename = ungültiger Dateiname
stdlib.path.io.arg_list_too_long = Argumentliste zu lang
stdlib.path.io.stale_handle = veralteter Netzwerk-Dateizeiger
stdlib.path.io.storage_full = Speicher voll
stdlib.path.io.not_seekable = nicht positionierbar
stdlib.path.io.network_down = Netzwerk ausgefallen
stdlib.path.io.network_unreachable = Netzwerk nicht erreichbar
stdlib.path.io.host_unreachable = Host nicht erreichbar
stdlib.path.io.other = E/A-Fehler
stdlib.path.action.canonicalize = Kanonisieren
stdlib.path.action.open_directory = Öffnen des Verzeichnisses
stdlib.path.action.stat = Abfragen
stdlib.path.action.read = Lesen
stdlib.path.action.open_file = Öffnen der Datei
stdlib.path.with_suffix.empty_separator = with_suffix benötigt ein nicht leeres Trennzeichen.
stdlib.path.relative_to.mismatch = { $path } ist nicht relativ zu { $root }.
stdlib.path.expanduser.unsupported = Die benutzerspezifische Erweiterung von ~ wird nicht unterstützt.
stdlib.path.expanduser.no_home = ~ kann nicht erweitert werden: Es sind keine Umgebungsvariablen für das Heimatverzeichnis gesetzt.
stdlib.path.contents.file_too_large = Die Datei „{ $path }“ überschritt das Leselimit von { $limit } Byte.
stdlib.path.contents.not_regular_file = Die Datei „{ $path }“ ist keine reguläre Datei.
stdlib.path.contents.outside_workspace = Die Datei „{ $path }“ liegt außerhalb des Arbeitsbereichs; Dateilese-Filter lesen nur innerhalb des konfigurierten Arbeitsbereichsstamms.
stdlib.path.contents.unsupported_encoding = Nicht unterstützte Kodierung „{ $encoding }“.
stdlib.path.contents.utf8_decoder_stalled = „{ $path }“ konnte nicht als UTF-8 dekodiert werden: Der Decoder blieb stehen.
stdlib.path.hash.unsupported_algorithm = Nicht unterstützter Hash-Algorithmus „{ $algorithm }“.
stdlib.path.hash.unsupported_algorithm_legacy = Nicht unterstützter Hash-Algorithmus „{ $algorithm }“ (aktivieren Sie das Feature „{ $feature }“).

# Diagnosen der Sammlungshelfer.
stdlib.collections.flatten.expected_sequence = flatten erwartete Sequenzelemente, fand aber { $kind }.
stdlib.collections.flatten.depth_limit = flatten hat die maximale Verschachtelungstiefe von { $limit } überschritten.
stdlib.collections.flatten.item_limit = flatten hat die Grenze von { $limit } zurückbehaltener Elemente überschritten.
stdlib.collections.flatten.visit_limit = flatten hat die Durchlaufgrenze von { $limit } Elementen überschritten.
stdlib.collections.compact.not_sequence = compact erwartet eine Sequenz, fand aber { $kind }.
stdlib.collections.group_by.empty_attribute = group_by benötigt ein nicht leeres Attribut.
stdlib.collections.group_by.unresolved = group_by konnte „{ $attr }“ an einem Element vom Typ { $kind } nicht auflösen.
stdlib.collections.key.invalid_value = { $filter } hat einen Wert abgelehnt, den die Engine als ungültig markiert hat.
stdlib.collections.key.occurrence_limit = { $filter } hat einen Schlüssel abgelehnt, weil das Kontingent für strukturelles Hashing von { $limit } Wertvorkommen erschöpft ist.
stdlib.collections.key.depth_limit = { $filter } hat einen Schlüssel abgelehnt, der tiefer als { $limit } Ebenen verschachtelt ist.
stdlib.collections.key.byte_limit = { $filter } hat einen Schlüssel abgelehnt, weil das Kontingent für strukturelles Hashing von { $limit } Byte erschöpft ist.

# Diagnosen der Zeithelfer.
stdlib.time.offset.invalid = Der now-Offset „{ $offset }“ ist ungültig: erwartet wurde „+HH:MM[:SS]“ oder „Z“.
stdlib.time.timedelta.overflow = Überlauf in timedelta beim Addieren von { $component }.
stdlib.time.label.weeks = Wochen
stdlib.time.label.days = Tage
stdlib.time.label.hours = Stunden
stdlib.time.label.minutes = Minuten
stdlib.time.label.seconds = Sekunden
stdlib.time.label.milliseconds = Millisekunden
stdlib.time.label.microseconds = Mikrosekunden
stdlib.time.label.nanoseconds = Nanosekunden

# Diagnosen des which-Helfers.
stdlib.which.not_found = [netsuke::jinja::which::not_found] Befehl „{ $command }“ nach Prüfung von { $count } PATH-Einträgen nicht gefunden. Vorschau: { $preview }
stdlib.which.not_found.hint.cwd_auto = Der Modus auto durchsucht nur Verzeichnisse, die ausdrücklich in PATH angegeben sind.
stdlib.which.not_found.hint.cwd_always = Der Modus always durchsucht nur das aktuelle Verzeichnis vor den in PATH angegebenen Verzeichnissen.
stdlib.which.not_found.hint.workspace = Verwenden Sie cwd_mode="workspace-recursive", um den Arbeitsbereichsbaum rekursiv zu durchsuchen.
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] Der Befehl „{ $command }“ unter „{ $path }“ fehlt oder ist nicht ausführbar.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <leer>
stdlib.which.path_entry.non_utf8 = Der PATH-Eintrag Nr. { $index } enthält Zeichen ohne gültiges UTF-8; Netsuke benötigt UTF-8-Pfade.
stdlib.which.command.empty = which benötigt eine nicht leere Zeichenkette.
stdlib.which.cwd_mode.invalid = cwd_mode muss 'auto', 'always', 'never' oder 'workspace-recursive' sein; erhalten wurde '{ $mode }'.
stdlib.which.cwd.resolve_failed = Das aktuelle Verzeichnis konnte nicht ermittelt werden: { $details }.
stdlib.which.cwd.non_utf8 = Das aktuelle Verzeichnis enthält Komponenten ohne gültiges UTF-8.
stdlib.which.canonicalize_failed = „{ $path }“ konnte nicht kanonisiert werden: { $details }.
stdlib.which.is_executable = Es konnte nicht geprüft werden, ob „{ $path }“ ausführbar ist: { $details }.
stdlib.which.canonicalize_non_utf8 = Der kanonische Pfad enthält Komponenten ohne gültiges UTF-8.
stdlib.which.workspace_non_utf8 = Der Arbeitsbereichspfad enthält beim Auflösen des Befehls „{ $command }“ Komponenten ohne gültiges UTF-8: { $path }.
stdlib.which.walkdir_error = Fehler beim Durchlaufen des Arbeitsbereichs während der Befehlsauflösung: { $details }.

# Registrierung der Standardbibliothek.
stdlib.register.open_dir = Das aktuelle Verzeichnis konnte für die stdlib-Registrierung nicht geöffnet werden.
stdlib.register.resolve_dir = Das aktuelle Verzeichnis konnte für die stdlib-Registrierung nicht ermittelt werden.
stdlib.register.dir_non_utf8 = Das aktuelle Verzeichnis enthält Komponenten ohne gültiges UTF-8: { $path }.

# Statusmeldungen für die barrierefreie Ausgabe.
status.state.pending = ausstehend
status.state.running = läuft
status.state.done = fertig
status.state.failed = fehlgeschlagen
status.stage.label = Phase { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = Aufgabe { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = Manifestdatei wird gelesen
status.stage.initial_yaml_parsing = YAML-Dokument wird geparst
status.stage.template_expansion = Vorlagendirektiven werden expandiert
status.stage.final_rendering = Manifestwerte werden deserialisiert und gerendert
status.stage.ir_generation_validation = Abhängigkeitsgraph wird erstellt und geprüft
status.stage.ninja_synthesis = Ninja-Build-Plan wird erzeugt
status.stage.ninja_synthesis_execute = Ninja-Plan wird erzeugt und { $tool } ausgeführt
status.stage.graph_rendering = Graph-Artefakt wird gerendert
status.stage.graph_rendering_with_tool = { $tool } wird gerendert
status.complete = { $tool } abgeschlossen.
status.timing.summary_header = Zeitübersicht der Phasen:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = Gesamtdauer der Pipeline: { $duration }
status.tool.build = Build
status.tool.clean = Bereinigung
status.tool.graph = Graph
status.tool.graph_html = Graph (HTML)
status.tool.generate = Erzeugung
status.tool.help_targets = Zielhilfe

# Zeichenketten des HTML-Graph-Renderers.
graph.html.title = Netsuke-Build-Graph
graph.html.heading = Netsuke-Build-Graph
graph.html.description = Von Netsuke gerenderter Build-Graph
graph.html.outline.summary = Ziele und Abhängigkeiten (Textgliederung)
graph.html.outline.no_inputs = Keine Eingaben
graph.html.noscript.notice = JavaScript ist deaktiviert. Die Textgliederung oben enthält den vollständigen Graphen; darunter folgt der DOT-Quelltext.
graph.projection.edge_budget_exceeded = Die Graphprojektion benötigt { $required } Abhängigkeits-Ausgabe-Kanten, aber das Limit ist { $limit }.
graph.projection.byte_budget_exceeded = Die Graphprojektion benötigt etwa { $required } Bytes, aber das Limit ist { $limit }.
graph.projection.reference_budget_exceeded = Die Graphprojektion benötigt { $required } Knoten- oder Standardzielverweise, aber das Limit ist { $limit }.
graph.render.budget_exceeded = Das gerenderte Graphartefakt benötigt mindestens { $required } Bytes, aber das Limit liegt bei { $limit }.

# Semantische Präfixe für die barrierefreie Ausgabe.
semantic.prefix.error = Fehler:
semantic.prefix.warning = Warnung:
semantic.prefix.success = Erfolg:
semantic.prefix.info = Info:
semantic.prefix.timing = Zeit:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# Beispiele für Pluralformen für Übersetzerinnen und Übersetzer.
# Deutsch verwendet wie die Quellsprache die CLDR-Kategorien `one` und `other`.
example.files_processed = { $count ->
    [one] { $count } Datei verarbeitet.
   *[other] { $count } Dateien verarbeitet.
}

example.errors_found = { $count ->
    [0] Keine Fehler gefunden.
    [one] { $count } Fehler gefunden.
   *[other] { $count } Fehler gefunden.
}
manifest.budget.exceeded = Das Ressourcenbudget des Manifests wurde während { $stage } nach Erreichen von { $limit } ausgeschöpft.

cli.flag.env_allow_var.help = Für den env()-Helfer des Manifests erlaubte Umgebungsvariable.
cli.flag.env_block_var.help = Für den env()-Helfer des Manifests gesperrte Umgebungsvariable.

# Manifest-Linting (`netsuke check`).
cli.subcommand.check.about = Das Manifest prüfen, ohne einen Build zu erzeugen oder auszuführen.
cli.subcommand.check.long_about = Das gewählte Manifest auf Konstrukte prüfen, die zwar geparst werden, aber vermutlich fehlerhaft, unsicher, nicht portabel oder cachefeindlich sind.
cli.subcommand.check.flag.rule.help = Den Schweregrad einer Regel oder Kategorie setzen, geschrieben als NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = Schweregrad, ab dem Befunde den Befehl scheitern lassen.
cli.subcommand.check.flag.limit.help = Höchstzahl gemeldeter Befunde; 0 meldet alle.
cli.subcommand.check.flag.explain.help = Die Regelreferenz ausgeben, statt ein Manifest zu prüfen.
check.threshold_exceeded = Lint-Befunde haben die Schwelle { $severity } erreicht: { $failing } von { $reported } gemeldet.
check.threshold_exceeded.help = Beheben Sie die gemeldeten Befunde, passen Sie --rule an oder lockern Sie --fail-on.
check.summary.counts = Lint-Ergebnisse — Fehler: { $errors }, Warnungen: { $warnings }, Hinweise: { $advice }, unterdrückt: { $suppressed }.
check.summary.clean = Keine Lint-Befunde.
check.summary.truncated = { $shown ->
    [one] { $shown } Befund wird angezeigt; --limit hat { $omitted } weitere ausgelassen.
   *[other] { $shown } Befunde werden angezeigt; --limit hat { $omitted } weitere ausgelassen.
}
check.rule.malformed = Der Lint-Selektor { $selector } ist nicht als NAME=SEVERITY geschrieben.
check.rule.unknown = Der Lint-Selektor nennt { $name }, was weder eine Regel noch eine Kategorie ist.
check.rule.severity = Der Lint-Selektor { $name } nennt den Schweregrad { $severity }; erwartet wurde einer von { $values }.
check.fail_on.invalid = Unbekannte Fehlerschwelle { $value }; erwartet wurde einer von { $values }.
check.source_index = { $path } konnte für Lint-Diagnosen in Zeile { $line } nicht indiziert werden: { $reason }.
status.tool.check = Prüfung

# Meldungen der automatischen Konfigurationsermittlung.
config.discovery.dangling_link = das Ziel des symbolischen Links fehlt.
config.discovery.present_without_layer = der Eintrag ist vorhanden, lieferte aber keine Konfigurationsebene.
config.discovery.inspection_failed = der Eintrag konnte nicht geprüft werden.

# Vertrauenswürdige Shell-Auflösung. Die Selektor-Token sind kleingeschriebene Diagnosebezeichner; die Prosa darum herum wird übersetzt, und die Platzhalter enthalten programmgerenderte Fragmente, deren interne Wörter Bezeichner bleiben.
shell_selection.unknown = Die Shell „{ $name }“ ist weder eine integrierte Shell noch eine vom Betreiber deklarierte Shell.
shell_selection.unsupported = Die integrierte Shell „{ $name }“ wird auf diesem Host nicht unterstützt.
shell_selection.unavailable = { $cause ->
    [search_path_unset] Der vertrauenswürdige PATH ist nicht gesetzt, daher kann die Shell „{ $name }“ nicht aufgelöst werden.
    [no_admissible] Kein PATH-Eintrag ist ein zulässiges absolutes Verzeichnis, daher kann die Shell „{ $name }“ nicht aufgelöst werden. Übersprungene PATH-Einträge: { $skipped }.
    [not_on_search_path] Die ausführbare Datei „{ $executable }“ für die Shell „{ $name }“ ist in keinem zulässigen PATH-Verzeichnis zu finden. Übersprungene PATH-Einträge: { $skipped }. Erster unbrauchbarer Eintrag: { $first_unusable }.
    [system_location_directory] Der vertrauenswürdige Windows PowerShell-Speicherort für die Shell „{ $name }“ ist auf diesem Host nicht verfügbar.
    [system_location_missing] Die vertrauenswürdige ausführbare Windows PowerShell-Datei für die Shell „{ $name }“ fehlt unter { $expected }.
    [system_location_not_regular] Der vertrauenswürdige Windows PowerShell-Pfad für die Shell „{ $name }“ ist keine reguläre Datei: { $expected }.
    [system_location_inspection] Der vertrauenswürdige Windows PowerShell-Pfad für die Shell „{ $name }“ konnte nicht geprüft werden.
    [missing] Die ausführbare Datei „{ $executable }“ für die Shell „{ $name }“ existiert nicht.
    [unusable] Die ausführbare Datei „{ $executable }“ für die Shell „{ $name }“ kann nicht ausgeführt werden: { $reason }.
    [unsafe_name] Die ausführbare Datei „{ $executable }“ für die Shell „{ $name }“ ist kein sicherer Windows-Dateiname. Übersprungene PATH-Einträge: { $skipped }.
   *[inspection] Das Prüfen der ausführbaren Datei für die Shell „{ $name }“ ist fehlgeschlagen. Übersprungene PATH-Einträge: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] Die Shell-Definition unter { $key } benennt „{ $name }“, eine integrierte Shell.
    [duplicate] Die Shell-Definition unter { $key } benennt „{ $name }“, die bereits eine frühere Definition deklariert.
   *[spelling] Die Shell-Definition unter { $key } benennt „{ $name }“, aber ihre ausführbare Datei ist auf diesem Host keine gültige Schreibweise.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] Der Wert von { $variable } ist kein gültiges Unicode.
    [nul] Der Wert von { $variable } enthält ein NUL-Zeichen.
   *[empty] Der Wert von { $variable } ist leer.
}
shell_selection.environment.entry = { $fault ->
    [blank] Eintrag { $index } von { $variable } ist nach dem Entfernen von Leerzeichen und Tabulatoren leer.
   *[malformed] Eintrag { $index } von { $variable } ist keine gültige Erweiterung.
}
shell_selection.help.registry = Wählen Sie eine auf diesem Host unterstützte integrierte Shell ({ $builtins }) oder deklarieren Sie eine mit dem Konfigurationsschlüssel [[shells]].
shell_selection.help.install = Installieren Sie das Programm, das die Shell benennt, oder richten Sie die Definition mit dem Konfigurationsschlüssel [[shells]] auf eine absolute ausführbare Datei aus.
shell_selection.help.environment = Listen Sie die Einträge von { $variable } ab null auf mit: { $command }
