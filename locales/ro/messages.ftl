# Resurse de localizare pentru linia de comandă Netsuke.

runner.io.dyndep.retention = Nu s-a putut aplica păstrarea fișierului dyndep generat sub { $path }.
runner.io.dyndep.alias = Calea dyndep generată { $path } este o legătură simbolică, o joncțiune sau nu este un director; înlocuiți-o cu un director real.
runner.io.dyndep.open = Deschiderea directorului dyndep generat { $path } a eșuat.
runner.io.phony.inspect = Starea phony rezervată de la { $path } nu a putut fi inspectată.
runner.io.phony.reset = Starea phony rezervată de la { $path } nu a putut fi curățată.
cli.about = Netsuke compilează manifeste YAML + Jinja în planuri de construire Ninja.
cli.long_about = Netsuke transformă manifestele YAML + Jinja în grafuri Ninja reproductibile și rulează Ninja cu valori implicite sigure.
cli.usage = { $usage }

# Textul de ajutor pentru opțiunile globale.
cli.flag.file.help = Calea către fișierul de manifest Netsuke care va fi folosit.
cli.flag.directory.help = Rulează ca și cum pornirea ar fi avut loc în acest director.
cli.flag.config.help = Calea către un fișier de configurare, ocolind căutarea automată.
cli.flag.jobs.help = Stabilește numărul de sarcini de construire care rulează în paralel.
cli.flag.verbose.help = Activează jurnalizarea de diagnostic detaliată și rezumatele de timp la final.
cli.flag.locale.help = Eticheta de limbă pentru textele liniei de comandă (de exemplu: en-US, ro).
cli.flag.fetch_allow_scheme.help = Scheme URL suplimentare permise pentru ajutorul fetch.
cli.flag.fetch_allow_host.help = Numele de gazde permise atunci când refuzul implicit este activ.
cli.flag.fetch_block_host.help = Numele de gazde blocate întotdeauna, chiar dacă sunt permise în altă parte.
cli.flag.fetch_default_deny.help = Refuză implicit toate gazdele; permite doar lista declarată.
cli.flag.trust_project_fetch_policy.help = Permite configurației proiectului să extindă permisiunile politicii fetch.

cli.flag.manifest_evaluation_fuel.help = Limitează instrucțiunile MiniJinja pentru fiecare evaluare a manifestului.
cli.flag.manifest_fuel.help = Limitează instrucțiunile MiniJinja pentru un singur manifest.
cli.flag.manifest_rendered_value_bytes.help = Limitează numărul de octeți redați într-o singură valoare a manifestului.
cli.flag.manifest_rendered_manifest_bytes.help = Limitează numărul total de octeți redați într-un manifest.
cli.flag.manifest_source_bytes.help = Limitează octeții sursă ai șablonului și macrocomenzilor consumați per manifest.
cli.flag.manifest_foreach_cardinality.help = Limitează valorile procesate de o singură extindere foreach.
cli.flag.manifest_expanded_entries.help = Limitează țintele și acțiunile extinse dintr-un singur manifest.
cli.flag.manifest_expanded_bytes.help = Limitați octeții păstrați de intrările foreach extinse.
cli.flag.json.help = Produce ieșire JSON care poate fi prelucrată automat.
cli.flag.no_input.help = Nu citi niciodată date introduse interactiv.
cli.flag.color.help = Politica de ieșire colorată (auto, always, never).
cli.flag.emoji.help = Politica pentru emoji (auto, always, never).
cli.flag.progress.help = Politica de afișare a progresului (auto, always, never).
cli.flag.accessibility.help = Politica de ieșire accesibilă (auto, on, off).
cli.flag.default_targets.help = Țintele de construire implicite când nu este indicată niciuna.

# Descrierile subcomenzilor.
cli.subcommand.build.about = Construiește țintele definite în manifest (implicit).
cli.subcommand.build.long_about = Construiește țintele cerute; dacă nu este indicată niciuna, folosește țintele implicite din manifest.
cli.subcommand.clean.about = Elimină artefactele de construire prin Ninja.
cli.subcommand.clean.long_about = Generează un fișier Ninja temporar, apoi rulează `ninja -t clean`.
cli.subcommand.graph.about = Emite graful dependențelor de construire. Formatul implicit este DOT.
cli.subcommand.graph.long_about = Proiectează manifestul Netsuke analizat într-un graf de construire canonic și îl scrie ca Graphviz DOT sau, cu `--html`, ca pagină HTML de sine stătătoare. Folosiți `--output <FIȘIER>` pentru a scrie într-un fișier; `-` scrie la ieșirea standard.
cli.subcommand.generate.about = Generează manifestul Ninja fără a rula Ninja.
cli.subcommand.generate.long_about = Scrie manifestul Ninja generat la ieșirea standard sau într-un fișier ales cu `--output`.
cli.subcommand.help.about = Afișează ajutorul de nivel superior sau ajutorul pentru un subiect specificat.
cli.subcommand.help.long_about = Fără subiect, acest lucru corespunde cu `--help`. Folosiți `help targets` pentru a afișa catalogul de ținte și acțiuni pentru fișierul selectat.

# Help catalogue headings and markers.
cli.help.actions_heading = Acțiuni:
cli.help.targets_heading = Ținte:
cli.help.targets.about = Listează țintele și acțiunile din fișierul selectat.
cli.help.targets.flag.edges.help = Include muchiile dependențelor și rețetele neprelucrate în ieșirea JSON.
cli.help.default_marker = implicit
cli.help.conditional_marker = condițional

# Textul de ajutor pentru opțiunile subcomenzii build.
cli.subcommand.build.flag.targets.help = Țintele de construit (dacă lipsesc, se folosesc cele implicite din manifest).

# Textul de ajutor pentru opțiunile subcomenzii graph.
cli.subcommand.graph.flag.html.help = Redă graful ca pagină HTML de sine stătătoare în loc de format DOT.
cli.subcommand.graph.flag.output.help = Scrie artefactul grafului în FIȘIER; folosiți `-` pentru ieșirea standard.

# Textul de ajutor pentru opțiunile subcomenzii generate.
cli.subcommand.generate.flag.output.help = Scrie manifestul Ninja generat în FIȘIER în loc de ieșirea standard.

# Erori de validare la linia de comandă.
cli.validation.jobs.invalid_number = { $value } nu este un număr valid.
cli.validation.jobs.out_of_range = Numărul de sarcini trebuie să fie între { $min } și { $max }.
cli.validation.scheme.empty = Schema nu trebuie să fie goală.
cli.validation.scheme.invalid_start = Schema „{ $scheme }” trebuie să înceapă cu o literă ASCII.
cli.validation.scheme.invalid = Schemă nevalidă „{ $scheme }”.
cli.validation.locale.empty = Eticheta de limbă nu trebuie să fie goală.
cli.validation.locale.invalid = Etichetă de limbă nevalidă „{ $locale }”.
cli.validation.color.invalid = Politică de culoare nevalidă „{ $value }”. Opțiuni valide: auto, always, never.
cli.validation.emoji.invalid = Politică pentru emoji nevalidă „{ $value }”. Opțiuni valide: auto, always, never.
cli.validation.progress.invalid = Politică de progres nevalidă „{ $value }”. Opțiuni valide: auto, always, never.
cli.validation.accessibility.invalid = Politică de accesibilitate nevalidă „{ $value }”. Opțiuni valide: auto, on, off.
cli.validation.config.expected_object = Valorile liniei de comandă trebuiau serializate într-un obiect; s-a primit { $value }.

# Mesajele de eroare din Clap.
clap-error-missing-argument = Lipsește un argument obligatoriu: { $argument }
clap-error-missing-subcommand = Lipsește subcomanda. Opțiuni disponibile: { $valid_subcommands }
clap-error-unknown-argument = Argument necunoscut: { $argument }
clap-error-invalid-value = Valoare nevalidă pentru { $argument }: { $value }
clap-error-too-many-values = Valoare neașteptată pentru { $argument }: { $value }
clap-error-invalid-subcommand = Subcomandă necunoscută: { $subcommand }
# Notă: value-validation este formulat diferit de invalid-value pentru a
# deosebi erorile validatoarelor proprii (ErrorKind::ValueValidation) de
# nepotrivirile de tip (ErrorKind::InvalidValue).
clap-error-value-validation = Validarea a eșuat pentru { $argument }: { $value }
clap-error-invalid-utf8 = S-a detectat UTF-8 nevalid într-unul sau mai multe argumente.

# Erori și context la execuție.
runner.manifest.not_found = Manifestul „{ $manifest_name }” nu a fost găsit în { $directory }.
runner.manifest.not_found.help = Verificați că manifestul există sau indicați `--file` cu calea corectă.
runner.manifest.path_missing_name = Calea manifestului „{ $path }” nu conține un nume de fișier.
cli.file.non_utf8 = Calea manifestului „{ $path }” nu este UTF-8 valid.
runner.manifest.directory_label = directorul `{ $directory }`
runner.manifest.current_directory_label = directorul curent
runner.manifest.default_not_declared = Valoarea implicită a manifestului '{ $default }' nu denumește o acțiune sau o țintă declarată.
runner.context.network_policy = Politica de rețea nu a putut fi construită.
runner.context.load_manifest = Manifestul din { $path } nu a putut fi încărcat.
runner.context.build_graph = Graful nu a putut fi construit din manifest.
runner.context.generate_ninja = Manifestul Ninja nu a putut fi generat.
runner.context.render_graph = Artefactul grafului nu a putut fi redat.
runner.help.targets_edges_require_json = Opțiunea --edges necesită --json la nivelul rădăcină.
runner.ninja.spawn_failed = Programul Ninja `{ $program }` nu a putut fi pornit.
runner.ninja.spawn_failed.help = Instalați Ninja și asigurați-vă că `{ $program }` este executabil, sau setați NETSUKE_NINJA la calea unui executabil Ninja.
runner.ninja.build_failed = Ninja a raportat o eroare de construire { $status }.
runner.ninja.tool_failed = Instrumentul Ninja `{ $tool }` a raportat o eroare { $status }.

runner.io.create_temp_file = Fișierul Ninja temporar nu a putut fi creat.
runner.io.write_temp_ninja = Fișierul Ninja temporar nu a putut fi scris.
runner.io.flush_temp_ninja = Memoria tampon a fișierului Ninja temporar nu a putut fi golită.
runner.io.sync_temp_ninja = Fișierul Ninja temporar nu a putut fi sincronizat.
runner.io.create_parent_dir = Directorul părinte { $path } nu a putut fi creat.
runner.io.create_ninja_file = Fișierul Ninja din { $path } nu a putut fi creat.
runner.io.write_ninja_file = Fișierul Ninja din { $path } nu a putut fi scris.
runner.io.flush_ninja_file = Memoria tampon a fișierului Ninja din { $path } nu a putut fi golită.
runner.io.sync_ninja_file = Fișierul Ninja din { $path } nu a putut fi sincronizat.
runner.io.open_ambient_dir = Directorul înconjurător nu a putut fi deschis.
cli.directory.non_utf8 = Calea directorului de lucru nu este UTF-8 valid. ({ $path })
runner.io.no_existing_ancestor = Pentru { $path } nu există niciun director părinte.
runner.io.derive_relative_path = Calea Ninja relativă nu a putut fi dedusă.
runner.io.non_utf8_path = Căile care nu sunt UTF-8 nu sunt acceptate (calea: { $path }).
runner.io.write_stdout = Manifestul Ninja nu a putut fi scris la ieșirea standard.
runner.io.flush_stdout = Memoria tampon a ieșirii standard nu a putut fi golită.
runner.io.dyndep.create_dir = Nu s-a putut crea directorul dyndep { $path }.
runner.io.dyndep.read = Nu s-a putut citi fișierul dyndep generat la { $path }.
runner.io.dyndep.write = Nu s-a putut scrie fișierul dyndep generat la { $path }.
runner.io.dyndep.rename = Nu s-a putut redenumi fișierul dyndep generat la { $path }.
runner.io.dyndep.corrupt = Fișierul dyndep generat la { $path } nu corespunde conținutului așteptat; eliminați doar acest fișier și încercați din nou.
runner.io.dyndep.temp_collisions = Nu s-a putut crea un fișier dyndep temporar unic pentru { $path } după coliziuni repetate de nume.
runner.io.dyndep.too_large = Fișierul dyndep generat la { $path } depășește limita de verificare de { $limit } octeți.

# Diagnostice ale manifestului.
manifest.parse = Analiza manifestului a eșuat.
manifest.schema_version.missing = [netsuke::manifest::schema_version] Manifestul trebuie să declare 'netsuke_version'.
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' trebuie să fie o versiune de lansare semantică în formatul MAJOR.MINOR.0.
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } declară schema manifestului { $declared }, dar Netsuke acceptă schema { $supported }.
manifest.schema_version.help = Declarați exact versiunea de schemă acceptată în formatul MAJOR.MINOR.0, fără metadate de pre-lansare sau de compilare.
manifest.structure_error = Eroare de structură a manifestului la { $name }: { $details }
manifest.yaml.parse = Eroare de analiză YAML la linia { $line }, coloana { $column }: { $details }
manifest.yaml.label = YAML nevalid
manifest.yaml.hint.tabs = YAML nu permite tabulatori; folosiți spații pentru indentare.
manifest.yaml.hint.list_item = Elementele de listă YAML trebuie să înceapă cu „-” și să fie indentate corect.
manifest.yaml.hint.expected_colon = Pare o intrare de mapare; lipsește „:” după cheie.
manifest.yaml.hint.mapping_values = Mapările YAML cer o valoare după „:” (sau un bloc imbricat).
manifest.yaml.hint.invalid_token = Simbolul YAML este nevalid sau neașteptat.
manifest.yaml.hint.escape = Aplicați escape barelor oblice inverse sau eliminați secvențele de escape nevalide.
manifest.env.missing = O variabilă de mediu obligatorie nu este setată.
manifest.env.invalid_utf8 = O variabilă de mediu conține UTF-8 nevalid.
manifest.env.blocked = Accesul la o variabilă de mediu este blocat.
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = Valoarea default din env trebuie să fie un șir de caractere, s-a primit { $kind }.
manifest.vars.not_object = Câmpul `vars` al manifestului trebuie să fie o mapare sau un obiect.
manifest.vars.reserved_name = Cheia `vars` '{ $name }' din manifest este rezervată pentru o funcție ajutătoare de șabloane integrată; redenumiți variabila.
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] Suprapunerea de șablon '{ $name }' intră în conflict cu spațiul de nume { $kind }; redenumiți suprapunerea.
manifest.read_failed = Manifestul din { $path } nu a putut fi citit.
manifest.resolve_workspace_root = Rădăcina spațiului de lucru nu a putut fi determinată.
manifest.workspace_non_utf8 = Calea rădăcină a spațiului de lucru „{ $path }” nu este UTF-8 valid.
manifest.path_non_utf8 = Calea manifestului „{ $manifest }” nu este UTF-8 valid: { $path }.
manifest.path_missing_name = Calea manifestului „{ $path }” nu conține un nume de fișier.
manifest.open_workspace_failed = Spațiul de lucru { $workspace } nu a putut fi deschis pentru manifestul { $manifest }.
manifest.foreach.not_iterable = Expresia `foreach` nu poate fi parcursă.
manifest.foreach.serialise_item = Elementul din `foreach` nu a putut fi serializat.
manifest.when.empty = Expresia `when` nu trebuie să fie goală.
manifest.when.eval_error = Expresia `when` „{ $expr }” nu a putut fi evaluată.
manifest.when.template_error = Șablonul `when` „{ $expr }” nu a putut fi redat.
manifest.target.vars_not_object = Câmpul `vars` al țintei trebuie să fie un obiect; s-a primit { $value }.
manifest.vars.entry_not_object = O intrare `vars` a manifestului trebuie să fie un obiect.
manifest.field_not_string = Câmpul „{ $field }” trebuie să fie un șir de caractere.
manifest.expression.parse_error = Expresia { $name } nu a putut fi analizată.
manifest.expression.eval_error = Expresia { $name } nu a putut fi evaluată.

# Diagnostice ale macrourilor din manifest.
manifest.macro.signature_missing_identifier = Din semnătura macroului lipsește un identificator.
manifest.macro.signature_missing_params = Din semnătura macroului lipsesc parametrii.
manifest.macro.compile_failed = Macroul { $name } nu a putut fi compilat.
manifest.macro.sequence_invalid = Macrourile trebuie definite ca o mapare de la nume la șabloane.
manifest.macro.register_failed = Macrourile manifestului nu au putut fi înregistrate.
manifest.macro.not_initialised = Mediul de macrouri nu este inițializat.
manifest.macro.caller_invalid = Apelantul macroului trebuie să fie un șir de caractere.
manifest.macro.template_load_failed = Șablonul macroului nu a putut fi încărcat.
manifest.macro.init_failed = Mediul de macrouri nu a putut fi inițializat.
manifest.macro.missing = Macroul { $name } lipsește.
manifest.macro.call_block_order_hint = Un bloc de apel a ajuns la fallback-ul global al macro-urilor. Mutați un macro apelat definit mai târziu înaintea macro-ului care îl apelează. Reordonarea nu poate repara un bloc de apel atins dintr-o expresie `when`; evitați-l pe acea cale.

# Erori ale tiparelor glob din manifest.
manifest.glob.unmatched_brace = Tipar glob nevalid „{ $pattern }”: „{ $character }” fără pereche la poziția { $position }.
manifest.glob.invalid_pattern = Tipar glob nevalid „{ $pattern }”: { $detail }.
manifest.glob.unknown_pattern_error = eroare de tipar necunoscută.
manifest.glob.io_failed = Glob a eșuat pentru „{ $pattern }”: { $detail }.
manifest.glob.unknown_io_error = eroare de intrare/ieșire necunoscută.
manifest.command_list_empty = Câmpul „command” nu trebuie să fie gol: furnizați un șir de comandă sau o listă nevidă.
manifest.command_isolation_recipe = Câmpul „command_isolation” necesită o rețetă cu o listă de comenzi.
manifest.command_isolation_scalar = „command_isolation: isolated” necesită o listă de comenzi.
manifest.console_dependency_only = Intrările care declară doar dependențe nu pot selecta pool-ul consolei.

# Erori ale reprezentării intermediare.
ir.rule_not_found = Regula „{ $rule }” la care face referire ținta „{ $target }” nu a fost găsită.
ir.multiple_rules = Ținta „{ $target }” trebuie să facă referire la o singură regulă; s-a primit { $rules }.
ir.multiple_rules_truncated = Ținta „{ $target }” trebuie să facă referire la o singură regulă; s-a primit { $rules } și { $omitted ->
    [one] { $omitted } nume.
    [few] { $omitted } nume.
   *[other] { $omitted } de nume.
}
ir.empty_rule = Ținta „{ $target }” trebuie să facă referire la o regulă.
ir.duplicate_outputs = Au fost detectate ieșiri duplicate: { $outputs }.
ir.circular_dependency = A fost detectată o dependență circulară: { $cycle }.
ir.action_serialisation = Acțiunea nu a putut fi serializată: { $details }.
ir.invalid_command = Interpolare nevalidă în comandă: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = marcator de rețetă într-o regiune protejată a shell-ului
ir.invalid_command_reason.marker_in_here_string = marcator de rețetă într-un șir here-string PowerShell
ir.invalid_command_reason.marker_in_raw_argument = marcator de rețetă în argumentele brute ale unei comenzi native
ir.invalid_command_reason.escape_before_marker = secvență de escape înaintea unui marcator de rețetă
ir.invalid_command_reason.unsupported_marker_position = marcator de rețetă într-o poziție neacceptată din sursă
ir.invalid_command_reason.unmatched_backtick = accent grav fără pereche
ir.invalid_command_reason.unparseable_command = sintaxă a shell-ului care nu poate fi analizată
ir.invalid_command_reason.ambiguous_ansi_c_quote = șir între ghilimele ANSI-C cu secvență de escape
ir.heredoc_delimiter_reason.missing_delimiter = sintaxă neacceptată pentru delimitatorul heredoc: delimitator lipsă
ir.heredoc_delimiter_reason.unclosed_quote = sintaxă neacceptată pentru delimitatorul heredoc: ghilimele neînchise
ir.heredoc_delimiter_reason.trailing_backslash = sintaxă neacceptată pentru delimitatorul heredoc: bară oblică inversă la final
ir.heredoc_delimiter_reason.line_continuation = sintaxă neacceptată pentru delimitatorul heredoc: continuare de linie
ir.heredoc_delimiter_reason.unsupported_expansion = sintaxă neacceptată pentru delimitatorul heredoc: expandare
ir.heredoc_delimiter_reason.unsupported_command_substitution = sintaxă neacceptată pentru delimitatorul heredoc: substituție de comandă
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = sintaxă neacceptată pentru delimitatorul heredoc: delimitator redat
ir.heredoc_boundary_reason.foreign_frame = limită heredoc neacceptată: declarația și linia de comandă se întind pe regiuni diferite
ir.heredoc_boundary_reason.backtick_newline = limită heredoc neacceptată: linie nouă într-o substituție de comandă
ir.heredoc_boundary_reason.arithmetic_newline = limită heredoc neacceptată: linie nouă într-o expandare aritmetică
ir.heredoc_boundary_reason.parameter_expansion_newline = limită heredoc neacceptată: linie nouă într-o expandare de parametru
ir.unplaced_case = Substituție de comandă neacceptată: 'case' în afara unei poziții de comandă recunoscute (scrieți-l primul în substituție, după un separator sau la începutul unui grup de acolade).
ir.ambiguous_substitution_boundary = Limită ambiguă a substituției de comandă la caracterul { $position }; separați paranteza de închidere a substituției de '#' următor.
ir.unfinished_power_shell_region = Intrarea { $entry } din lista de comenzi PowerShell se termină în interiorul { $region }; închideți regiunea sau îmbinați intrarea cu următoarea.
ir.recipe_expansion_budget_exceeded = Extinderea rețetei a depășit bugetul de octeți al manifestului la limita { $limit }.

# Erori la generarea fișierelor Ninja.
ninja_gen.missing_action = Lipsește acțiunea „{ $id }” la care face referire o muchie de construire.
ninja_gen.invalid_action_id = Identificatorul acțiunii '{ $id }' nu este un nume de regulă Ninja valid; identificatorii trebuie să conțină cel puțin un caracter și pot folosi doar litere ASCII, cifre și '_', '.' și '-'.
ninja_gen.reserved_action_id = Identificatorul acțiunii '{ $id }' numește regula încorporată a Ninja; este necesară alegerea unei alte chei de acțiune.
ninja_gen.console_dependency_only = Muchia de construire „{ $output }” nu poate selecta pool-ul consolei, deoarece acțiunea sa conține doar dependențe.
ninja_gen.console_pool_conflict = Muchia de construire „{ $output }” selectează pool-ul consolei, dar acțiunea sa solicită pool-ul personalizat „{ $pool }”.
ninja_gen.format = Ieșirea manifestului Ninja nu a putut fi formatată.
ninja_gen.dyndep_files_required = Această operație necesită un pachet Ninja generat; utilizați `netsuke build`, `netsuke clean` sau `netsuke generate` pentru a materializa fișierele dyndep.
ninja_gen.reserved_output_path = Calea '{ $path }' este rezervată pentru starea de build generată a Netsuke.
ninja_gen.unsupported_path_character = Calea '{ $path }' conține caracterul de cale Ninja nesuportat '{ $character }'.
ninja_gen.progress.inline = Se construiește { $name }
ninja_gen.progress.command_list = { $count ->
    [one] Se construiește { $name } ({ $count } comandă)
    [few] Se construiește { $name } ({ $count } comenzi)
   *[other] Se construiește { $name } ({ $count } de comenzi)
}

# Validarea tiparelor de gazdă.
host_pattern.empty = Tiparul de gazdă nu trebuie să fie gol.
host_pattern.contains_scheme = Tiparul de gazdă „{ $pattern }” nu trebuie să conțină o schemă URL.
host_pattern.contains_slash = Tiparul de gazdă „{ $pattern }” nu trebuie să conțină „/”.
host_pattern.missing_suffix = Tiparul de gazdă „{ $pattern }” trebuie să conțină un sufix după „*.”.
host_pattern.empty_label = Tiparul de gazdă „{ $pattern }” conține o etichetă goală.
host_pattern.invalid_chars = Tiparul de gazdă „{ $pattern }” conține caractere nevalide.
host_pattern.invalid_label_edge = Etichetele tiparului de gazdă „{ $pattern }” nu trebuie să înceapă sau să se termine cu „-”.
host_pattern.label_too_long = Tiparul de gazdă „{ $pattern }” conține o etichetă mai lungă de 63 de caractere.
host_pattern.too_long = Tiparul de gazdă „{ $pattern }” depășește limita de 255 de caractere.

# Politica de rețea.
network_policy.scheme.empty = Schema nu trebuie să fie goală.
network_policy.scheme.invalid = Schema „{ $scheme }” conține caractere nevalide.
network_policy.allowlist.empty = Lista gazdelor permise nu trebuie să fie goală.
network_policy.scheme.not_allowed = Schema „{ $scheme }” nu este permisă.
network_policy.missing_host = Din adresa URL lipsește gazda.
network_policy.host.blocked = Gazda „{ $host }” este blocată de politică.
network_policy.host.not_allowlisted = Gazda „{ $host }” nu se află pe lista celor permise.

# Configurarea bibliotecii standard.
stdlib.config.default_fetch_cache_invalid = Calea implicită a memoriei cache fetch trebuie să fie relativă.
stdlib.config.default_which_cache_invalid = Capacitatea implicită a memoriei cache which trebuie să fie pozitivă.
stdlib.config.workspace_root_absolute = Calea rădăcină a spațiului de lucru trebuie să fie absolută.
stdlib.config.file_read_limit_positive = Limita de citire a fișierelor trebuie să fie pozitivă.
stdlib.config.fetch_response_limit_positive = Limita răspunsului fetch trebuie să fie pozitivă.
stdlib.config.command_output_limit_positive = Limita ieșirii capturate a comenzilor trebuie să fie pozitivă.
stdlib.config.command_stream_limit_positive = Limita fluxului comenzilor trebuie să fie pozitivă.
stdlib.config.which_cache_capacity_positive = Capacitatea memoriei cache which trebuie să fie pozitivă.
stdlib.config.skip_dir_empty = Intrările pentru directoarele omise nu trebuie să fie goale.
stdlib.config.skip_dir_navigation = Intrările pentru directoarele omise nu trebuie să conțină „..”.
stdlib.config.skip_dir_separator = Intrările pentru directoarele omise nu trebuie să conțină separatori de cale.
stdlib.config.fetch_cache_empty = Calea memoriei cache fetch nu trebuie să fie goală.
stdlib.config.fetch_cache_not_relative = Calea memoriei cache fetch trebuie să fie relativă; s-a primit { $path }.
stdlib.config.fetch_cache_escapes = Calea memoriei cache fetch nu trebuie să iasă din spațiul de lucru: { $path }.
stdlib.config.open_workspace_root = Directorul curent nu a putut fi deschis ca rădăcină a spațiului de lucru stdlib.
stdlib.config.resolve_cwd = Directorul curent nu a putut fi determinat ca rădăcină a spațiului de lucru stdlib.
stdlib.config.cwd_non_utf8 = Directorul curent conține componente care nu sunt UTF-8: { $path }.

# Diagnostice ale ajutorului fetch.
stdlib.fetch.url_invalid = Adresă URL nevalidă „{ $url }”: { $details }.
stdlib.fetch.disallowed = Adresa URL „{ $url }” nu este permisă: { $details }.
stdlib.fetch.failed = Descărcarea de la „{ $url }” a eșuat: { $details }.
stdlib.fetch.redirect_loop = Buclă de redirecționare detectată la „{ $url }”.
stdlib.fetch.redirect_limit_exceeded = Limita de { $limit } redirecționări a fost depășită la descărcarea de la „{ $url }”.
stdlib.fetch.redirect_location_invalid = Locație de redirecționare nevalidă „{ $location }” de la „{ $url }”: { $details }.
stdlib.fetch.redirect_disallowed = Adresa URL de redirecționare „{ $url }” nu este permisă: { $details }.
stdlib.fetch.redirect_location_missing = Răspunsul de redirecționare de la „{ $url }” nu a inclus antetul Location.
stdlib.fetch.cache_read_failed = Intrarea din memoria cache „{ $name }” nu a putut fi citită: { $details }.
stdlib.fetch.cache_open_failed = Intrarea din memoria cache „{ $name }” nu a putut fi deschisă: { $details }.
stdlib.fetch.response_read_failed = Răspunsul de la „{ $url }” nu a putut fi citit: { $details }.
stdlib.fetch.response_buffer_overflow = Depășirea memoriei tampon la citirea „{ $url }”.
stdlib.fetch.cache_write_failed = Memoria cache pentru „{ $url }” nu a putut fi scrisă: { $details }.
stdlib.fetch.response_limit_exceeded = Răspunsul de la „{ $url }” a depășit limita de { $limit } octeți.
stdlib.fetch.cache_limit_exceeded = Răspunsul din memoria cache „{ $name }” a depășit limita de { $limit } octeți.
stdlib.fetch.io_failed = Acțiunea „{ $action }” a eșuat pentru { $path }: { $details }.
stdlib.fetch.action.sync_cache = sincronizarea memoriei cache fetch
stdlib.fetch.action.create_cache_dir = crearea directorului memoriei cache fetch
stdlib.fetch.action.open_cache_dir = deschiderea directorului memoriei cache fetch
stdlib.fetch.action.stat_cache = citirea informațiilor despre intrarea din memoria cache fetch
stdlib.fetch.action.open_cache_entry = deschiderea intrării din memoria cache fetch

# Diagnostice ale ajutorului pentru comenzi.
stdlib.command.location = comanda „{ $command }” din șablonul „{ $template }”
stdlib.command.spawn_failed = Pornirea { $location } a eșuat: { $details }.
stdlib.command.io_failed = { $location } a eșuat: { $details }.
stdlib.command.closed_input_early = Intrarea s-a închis înainte de terminarea scrierii către comandă.
stdlib.command.broken_pipe = Conductă întreruptă la rularea { $location }: { $details }.
stdlib.command.terminated_by_signal = { $location } a fost oprit de un semnal.
stdlib.command.exited_with_status = { $location } s-a încheiat cu starea { $status }.
stdlib.command.output_limit_exceeded = { $location } a depășit limita { $mode } de { $limit } octeți pentru { $stream }.
stdlib.command.timeout = { $location } a depășit limita de timp de { $seconds } secunde.
stdlib.command.exit_status_suffix = (stare de ieșire { $status })
stdlib.command.signal_suffix = (oprit de un semnal)
stdlib.command.shell.empty = Comanda de shell nu trebuie să fie goală.
stdlib.command.grep.empty_pattern = Tiparul grep nu trebuie să fie gol.
stdlib.command.grep.flags_not_string = Fanioanele grep trebuie să fie șiruri de caractere.
stdlib.command.quote.invalid = { $arg } nu a putut fi pus între ghilimele: { $details }.
stdlib.command.quote.line_break = Argumentele care conțin retur de car sau salt de linie nu pot fi puse în siguranță între ghilimele.
stdlib.command.input_undefined = Valoarea de intrare nu este definită.
stdlib.command.tempfile.root_required = Crearea fișierelor temporare de comandă necesită rădăcina spațiului de lucru.
stdlib.command.tempfile.create_failed = Fișierul temporar al comenzii nu a putut fi creat: { $details }.
stdlib.command.options.invalid_utf8 = Cheia unei opțiuni de comandă trebuie să fie UTF-8 valid.
stdlib.command.option.mode_not_string = Modul de ieșire trebuie să fie un șir de caractere.
stdlib.command.options.invalid_type = Opțiunile comenzii trebuie să fie un obiect.
stdlib.command.output.mode_unsupported = Mod de ieșire neacceptat „{ $mode }”.
stdlib.command.output.mode.capture = captură
stdlib.command.output.mode.streaming = flux continuu
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } nu este disponibil în `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote aștepta un șir, dar a primit { $kind }.
stdlib.shell.quote.control_character = O valoare care conține octet nul, retur de car sau salt de linie nu poate fi pusă între ghilimele.
stdlib.shell.dialect_invalid = Dialect de shell necunoscut { $dialect }; se aștepta unul dintre { $accepted }.
stdlib.shell.dialect_not_string = Opțiunea dialect din shell trebuie să fie un șir de caractere, s-a primit { $kind }.
stdlib.shell.join.not_sequence = shell_join aștepta o secvență, dar a primit { $kind }.
stdlib.shell.join.item_not_string = Elementul { $index } din shell_join este { $kind }, nu un șir.
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join ar depăși limita de { $limit } octeți de ieșire codificată la elementul { $index }. Scurtați secvența unită.
stdlib.shell.positional_option = { $filter } își preia opțiunile ca cuvinte-cheie; scrieți { $example }.

# Diagnostice ale ajutorului pentru căi.
stdlib.path.io.failed = Acțiunea „{ $action }” a eșuat pentru { $path } ({ $label }).
stdlib.path.io.failed_with_detail = Acțiunea „{ $action }” a eșuat pentru { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = Acțiunea „{ $action }” a eșuat pentru { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = negăsit
stdlib.path.io.permission_denied = acces refuzat
stdlib.path.io.already_exists = există deja
stdlib.path.io.invalid_input = intrare nevalidă
stdlib.path.io.invalid_data = date nevalide
stdlib.path.io.timed_out = timp expirat
stdlib.path.io.interrupted = întrerupt
stdlib.path.io.would_block = ar bloca execuția
stdlib.path.io.write_zero = s-au scris zero octeți
stdlib.path.io.unexpected_eof = sfârșit de fișier neașteptat
stdlib.path.io.broken_pipe = conductă întreruptă
stdlib.path.io.connection_refused = conexiune refuzată
stdlib.path.io.connection_reset = conexiune reinițializată
stdlib.path.io.connection_aborted = conexiune abandonată
stdlib.path.io.not_connected = neconectat
stdlib.path.io.addr_in_use = adresă deja folosită
stdlib.path.io.addr_not_available = adresă indisponibilă
stdlib.path.io.out_of_memory = memorie insuficientă
stdlib.path.io.unsupported = neacceptat
stdlib.path.io.file_too_large = fișier prea mare
stdlib.path.io.resource_busy = resursă ocupată
stdlib.path.io.executable_busy = executabil ocupat
stdlib.path.io.deadlock = blocaj reciproc
stdlib.path.io.crosses_devices = traversează dispozitive
stdlib.path.io.too_many_links = prea multe legături
stdlib.path.io.invalid_filename = nume de fișier nevalid
stdlib.path.io.arg_list_too_long = listă de argumente prea lungă
stdlib.path.io.stale_handle = referință de fișier de rețea învechită
stdlib.path.io.storage_full = spațiu de stocare plin
stdlib.path.io.not_seekable = nu permite poziționarea
stdlib.path.io.network_down = rețea nefuncțională
stdlib.path.io.network_unreachable = rețea inaccesibilă
stdlib.path.io.host_unreachable = gazdă inaccesibilă
stdlib.path.io.other = eroare de intrare/ieșire
stdlib.path.action.canonicalize = canonizarea
stdlib.path.action.open_directory = deschiderea directorului
stdlib.path.action.stat = citirea informațiilor
stdlib.path.action.read = citirea
stdlib.path.action.open_file = deschiderea fișierului
stdlib.path.with_suffix.empty_separator = with_suffix necesită un separator care nu este gol.
stdlib.path.relative_to.mismatch = { $path } nu este relativ la { $root }.
stdlib.path.expanduser.unsupported = Extinderea lui ~ pentru un anumit utilizator nu este acceptată.
stdlib.path.expanduser.no_home = Nu se poate extinde ~: nu este setată nicio variabilă de mediu pentru directorul personal.
stdlib.path.contents.file_too_large = Fișierul „{ $path }” a depășit limita de citire de { $limit } octeți.
stdlib.path.contents.not_regular_file = Fișierul „{ $path }” nu este un fișier normal.
stdlib.path.contents.outside_workspace = Fișierul „{ $path }” este în afara spațiului de lucru; filtrele de citire a fișierelor citesc doar în rădăcina configurată a spațiului de lucru.
stdlib.path.contents.unsupported_encoding = Codificare neacceptată „{ $encoding }”.
stdlib.path.contents.utf8_decoder_stalled = Nu s-a putut decodifica „{ $path }” ca UTF-8: decodorul s-a blocat.
stdlib.path.hash.unsupported_algorithm = Algoritm de dispersie neacceptat „{ $algorithm }”.
stdlib.path.hash.unsupported_algorithm_legacy = Algoritm de dispersie neacceptat „{ $algorithm }” (activați funcționalitatea „{ $feature }”).

# Diagnostice ale ajutoarelor pentru colecții.
stdlib.collections.flatten.expected_sequence = flatten aștepta elemente dintr-o secvență, dar a găsit { $kind }.
stdlib.collections.flatten.depth_limit = flatten a depășit limita de adâncime a imbricării de { $limit }.
stdlib.collections.flatten.item_limit = flatten a depășit limita de { $limit } elemente păstrate.
stdlib.collections.flatten.visit_limit = flatten a depășit limita de parcurgere de { $limit } elemente.
stdlib.collections.compact.not_sequence = compact aștepta o secvență, dar a găsit { $kind }.
stdlib.collections.group_by.empty_attribute = group_by necesită un atribut care nu este gol.
stdlib.collections.group_by.unresolved = group_by nu a putut găsi „{ $attr }” pe un element de tipul { $kind }.
stdlib.collections.key.invalid_value = { $filter } a refuzat o valoare pe care motorul a marcat-o ca nevalidă.
stdlib.collections.key.occurrence_limit = { $filter } a refuzat o cheie deoarece limita de apariții de valori a hashingului structural ({ $limit }) a fost epuizată.
stdlib.collections.key.depth_limit = { $filter } a refuzat o cheie imbricată mai adânc de { $limit } de niveluri.
stdlib.collections.key.byte_limit = { $filter } a refuzat o cheie deoarece limita de octeți a hashingului structural ({ $limit }) a fost epuizată.

# Diagnostice ale ajutoarelor pentru timp.
stdlib.time.offset.invalid = Decalajul now „{ $offset }” este nevalid: se aștepta „+HH:MM[:SS]” sau „Z”.
stdlib.time.timedelta.overflow = Depășire în timedelta la adunarea componentei { $component }.
stdlib.time.label.weeks = săptămâni
stdlib.time.label.days = zile
stdlib.time.label.hours = ore
stdlib.time.label.minutes = minute
stdlib.time.label.seconds = secunde
stdlib.time.label.milliseconds = milisecunde
stdlib.time.label.microseconds = microsecunde
stdlib.time.label.nanoseconds = nanosecunde

# Diagnostice ale ajutorului which.
stdlib.which.not_found = [netsuke::jinja::which::not_found] comanda „{ $command }” nu a fost găsită după verificarea a { $count } intrări din PATH. Previzualizare: { $preview }
stdlib.which.not_found.hint.cwd_auto = Modul auto caută numai în directoarele indicate explicit în PATH.
stdlib.which.not_found.hint.cwd_always = Modul always caută mai întâi în directorul curent, apoi în directoarele indicate în PATH.
stdlib.which.not_found.hint.workspace = Pentru a căuta recursiv în arborele spațiului de lucru, utilizați cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] comanda „{ $command }” din „{ $path }” lipsește sau nu este executabilă.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <gol>
stdlib.which.path_entry.non_utf8 = Intrarea nr. { $index } din PATH conține caractere care nu sunt UTF-8; Netsuke necesită căi UTF-8.
stdlib.which.command.empty = which necesită un șir de caractere care nu este gol.
stdlib.which.cwd_mode.invalid = cwd_mode trebuie să fie 'auto', 'always', 'never' sau 'workspace-recursive'; s-a primit '{ $mode }'.
stdlib.which.cwd.resolve_failed = Directorul curent nu a putut fi determinat: { $details }.
stdlib.which.cwd.non_utf8 = Directorul curent conține componente care nu sunt UTF-8.
stdlib.which.canonicalize_failed = „{ $path }” nu a putut fi canonizat: { $details }.
stdlib.which.is_executable = Nu s-a putut stabili dacă „{ $path }” este executabil: { $details }.
stdlib.which.canonicalize_non_utf8 = Calea canonică conține componente care nu sunt UTF-8.
stdlib.which.workspace_non_utf8 = Calea spațiului de lucru conține componente care nu sunt UTF-8 la rezolvarea comenzii „{ $command }”: { $path }.
stdlib.which.walkdir_error = Eroare la parcurgerea spațiului de lucru în timpul rezolvării comenzii: { $details }.

# Înregistrarea bibliotecii standard.
stdlib.register.open_dir = Directorul curent nu a putut fi deschis pentru înregistrarea stdlib.
stdlib.register.resolve_dir = Directorul curent nu a putut fi determinat pentru înregistrarea stdlib.
stdlib.register.dir_non_utf8 = Directorul curent conține componente care nu sunt UTF-8: { $path }.

# Raportarea stării în modul de ieșire accesibil.
status.state.pending = în așteptare
status.state.running = în desfășurare
status.state.done = finalizată
status.state.failed = eșuată
status.stage.label = Etapa { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = Sarcina { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = Se citește fișierul de manifest
status.stage.initial_yaml_parsing = Se analizează documentul YAML
status.stage.template_expansion = Se extind directivele șabloanelor
status.stage.final_rendering = Se deserializează și se redau valorile manifestului
status.stage.ir_generation_validation = Se construiește și se verifică graful dependențelor
status.stage.ninja_synthesis = Se sintetizează planul de construire Ninja
status.stage.ninja_synthesis_execute = Se sintetizează planul Ninja și se rulează { $tool }
status.stage.graph_rendering = Se redă artefactul grafului
status.stage.graph_rendering_with_tool = Se redă { $tool }
status.complete = { $tool }: operațiune finalizată.
status.timing.summary_header = Rezumatul timpilor pe etape:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = Timpul total al fluxului: { $duration }
status.tool.build = Construire
status.tool.clean = Curățare
status.tool.graph = Graf
status.tool.graph_html = Graf (HTML)
status.tool.generate = Generare
status.tool.help_targets = Ajutor pentru ținte

# Textele redării grafului în HTML.
graph.html.title = Graful de construire Netsuke
graph.html.heading = Graful de construire Netsuke
graph.html.description = Graf de construire redat de Netsuke
graph.html.outline.summary = Ținte și dependențe (schemă text)
graph.html.outline.no_inputs = Fără intrări
graph.html.noscript.notice = JavaScript este dezactivat. Schema text de mai sus conține întregul graf; mai jos urmează sursa DOT.
graph.projection.edge_budget_exceeded = Proiecția grafului necesită un număr de muchii dependență-ieșire egal cu { $required }, dar limita este { $limit }.
graph.projection.byte_budget_exceeded = Proiecția grafului necesită aproximativ un număr de octeți egal cu { $required }, dar limita este { $limit }.
graph.projection.reference_budget_exceeded = Proiecția grafului necesită un număr de referințe de nod sau de țintă implicită egal cu { $required }, dar limita este { $limit }.
graph.render.budget_exceeded = Artefactul grafului redat necesită cel puțin un număr de octeți egal cu { $required }, iar limita este { $limit }.

# Prefixe semantice pentru ieșirea accesibilă.
semantic.prefix.error = Eroare:
semantic.prefix.warning = Avertisment:
semantic.prefix.success = Reușit:
semantic.prefix.info = Informație:
semantic.prefix.timing = Timp:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# Exemple de forme de plural pentru traducători.
# Româna are trei categorii CLDR: `one`, `few` și `other`. `few` acoperă 0,
# 2–19 și resturile 101–119, precum și valorile zecimale, de exemplu 1,5;
# `other` acoperă restul numerelor întregi și cere prepoziția „de”.
example.files_processed = { $count ->
    [one] S-a procesat { $count } fișier.
    [few] S-au procesat { $count } fișiere.
   *[other] S-au procesat { $count } de fișiere.
}

example.errors_found = { $count ->
    [0] Nu s-a găsit nicio eroare.
    [one] S-a găsit { $count } eroare.
    [few] S-au găsit { $count } erori.
   *[other] S-au găsit { $count } de erori.
}
manifest.budget.exceeded = Bugetul de resurse al manifestului s-a epuizat în timpul etapei { $stage }, după atingerea limitei { $limit }.

cli.flag.env_allow_var.help = Variabilă de mediu permisă pentru ajutorul env() al manifestului.
cli.flag.env_block_var.help = Variabilă de mediu blocată pentru ajutorul env() al manifestului.

# Analiza manifestului (`netsuke check`).
cli.subcommand.check.about = Analizează manifestul fără a genera sau rula o compilare.
cli.subcommand.check.long_about = Examinează manifestul selectat pentru construcții care se analizează corect, dar sunt probabil eronate, nesigure, neportabile sau ostile memoriei cache.
cli.subcommand.check.flag.rule.help = Stabilește severitatea unei reguli sau categorii, scrisă ca NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = Severitatea de la care constatările fac comanda să eșueze.
cli.subcommand.check.flag.limit.help = Numărul maxim de constatări raportate; 0 le raportează pe toate.
cli.subcommand.check.flag.explain.help = Afișează referința regulilor în loc să analizeze un manifest.
check.threshold_exceeded = Constatările au atins pragul { $severity }: { $failing } din { $reported } raportate.
check.threshold_exceeded.help = Remediați constatările raportate, ajustați --rule sau relaxați --fail-on.
check.summary.counts = Rezultatele analizei — erori: { $errors }, avertismente: { $warnings }, sfaturi: { $advice }, suprimate: { $suppressed }.
check.summary.clean = Nicio constatare.
check.summary.truncated = { $shown ->
    [one] Se afișează { $shown } constatare; --limit a omis încă { $omitted }.
    [few] Se afișează { $shown } constatări; --limit a omis încă { $omitted }.
   *[other] Se afișează { $shown } de constatări; --limit a omis încă { $omitted }.
}
check.rule.malformed = Selectorul { $selector } nu este scris ca NAME=SEVERITY.
check.rule.unknown = Selectorul indică { $name }, care nu este nici regulă, nici categorie.
check.rule.severity = Selectorul { $name } indică severitatea { $severity }; se aștepta una dintre { $values }.
check.fail_on.invalid = Prag de eșec necunoscut { $value }; se aștepta unul dintre { $values }.
check.source_index = Nu s-a putut indexa { $path } pentru diagnostice la linia { $line }: { $reason }.
status.tool.check = Verificare

# Mesajele descoperirii automate a configurației.
config.discovery.dangling_link = ținta legăturii simbolice lipsește.
config.discovery.present_without_layer = intrarea există, dar nu a furnizat niciun strat de configurare.
config.discovery.inspection_failed = intrarea nu a putut fi inspectată.

# Rezolvarea shellurilor de încredere. Tokenurile de selector sunt identificatori de diagnostic cu litere mici; proza din jurul lor este tradusă, iar substituenții conțin fragmente redate de program ale căror cuvinte interne rămân identificatori.
shell_selection.unknown = Shellul „{ $name }” nu este nici un shell integrat, nici un shell declarat de operator.
shell_selection.unsupported = Shellul integrat „{ $name }” nu este acceptat pe această gazdă.
shell_selection.unavailable = { $cause ->
    [search_path_unset] PATH-ul de încredere nu este setat, așa că shellul „{ $name }” nu poate fi rezolvat.
    [no_admissible] Nicio intrare din PATH nu este un director absolut admisibil, așa că shellul „{ $name }” nu poate fi rezolvat. Intrări PATH omise: { $skipped }.
    [not_on_search_path] Executabilul „{ $executable }” al shellului „{ $name }” nu se află în niciun director PATH admisibil. Intrări PATH omise: { $skipped }. Prima intrare inutilizabilă: { $first_unusable }.
    [system_location_directory] Locația de încredere Windows PowerShell pentru shellul „{ $name }” nu este disponibilă pe această gazdă.
    [system_location_missing] Executabilul de încredere Windows PowerShell pentru shellul „{ $name }” lipsește la { $expected }.
    [system_location_not_regular] Calea de încredere Windows PowerShell pentru shellul „{ $name }” nu este un fișier normal: { $expected }.
    [system_location_inspection] Calea de încredere Windows PowerShell pentru shellul „{ $name }” nu a putut fi inspectată.
    [missing] Executabilul „{ $executable }” al shellului „{ $name }” nu există.
    [unusable] Executabilul „{ $executable }” al shellului „{ $name }” nu poate fi executat: { $reason }.
    [unsafe_name] Executabilul „{ $executable }” al shellului „{ $name }” nu este un nume de fișier Windows sigur. Intrări PATH omise: { $skipped }.
   *[inspection] Inspecția executabilului al shellului „{ $name }” a eșuat. Intrări PATH omise: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] Definiția de shell de la { $key } numește „{ $name }”, care este un shell integrat.
    [duplicate] Definiția de shell de la { $key } numește „{ $name }”, pe care o definiție anterioară îl declară deja.
   *[spelling] Definiția de shell de la { $key } numește „{ $name }”, dar executabilul său nu este o grafie validă pe această gazdă.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] Valoarea lui { $variable } nu este Unicode valid.
    [nul] Valoarea lui { $variable } conține un caracter NUL.
   *[empty] Valoarea lui { $variable } este goală.
}
shell_selection.environment.entry = { $fault ->
    [blank] Intrarea { $index } din { $variable } este goală după eliminarea spațiilor și tabulatorilor.
   *[malformed] Intrarea { $index } din { $variable } nu este o extensie validă.
}
shell_selection.help.registry = Selectați un shell integrat acceptat pe această gazdă ({ $builtins }) sau declarați unul cu cheia de configurare [[shells]].
shell_selection.help.install = Instalați programul pe care îl numește shellul sau îndreptați definiția către un executabil absolut cu cheia de configurare [[shells]].
shell_selection.help.environment = Enumerați intrările lui { $variable }, numerotate de la zero, cu: { $command }
