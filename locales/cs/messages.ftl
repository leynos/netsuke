# Lokalizační zdroje příkazové řádky Netsuke.

runner.io.dyndep.retention = Nepodařilo se použít uchování vygenerovaného dyndep (cesta: { $path }).
runner.io.dyndep.alias = Vygenerovaná cesta dyndep { $path } je symbolický odkaz, spojení nebo není adresář; nahraďte ji skutečným adresářem.
runner.io.dyndep.open = Nepodařilo se otevřít vygenerovaný adresář dyndep { $path }.
runner.io.phony.inspect = Nepodařilo se zkontrolovat vyhrazený stav phony (cesta: { $path }).
runner.io.phony.reset = Nepodařilo se vymazat vyhrazený stav phony (cesta: { $path }).
cli.about = Netsuke překládá manifesty YAML + Jinja na plány sestavení pro Ninju.
cli.long_about = Netsuke převádí manifesty YAML + Jinja na reprodukovatelné grafy Ninja a spouští Ninju s bezpečným výchozím nastavením.
cli.usage = { $usage }

# Text nápovědy globálních přepínačů.
cli.flag.file.help = Cesta k souboru manifestu Netsuke, který se má použít.
cli.flag.directory.help = Spustit, jako by byl program spuštěn v tomto adresáři.
cli.flag.config.help = Cesta ke konfiguračnímu souboru; obchází automatické hledání.
cli.flag.jobs.help = Nastavit počet souběžných úloh sestavení.
cli.flag.verbose.help = Zapnout podrobné diagnostické protokolování a souhrny časů po dokončení.
cli.flag.locale.help = Jazyková značka textů příkazové řádky (například: en-US, cs).
cli.flag.fetch_allow_scheme.help = Další schémata URL povolená pro pomocníka fetch.
cli.flag.fetch_allow_host.help = Názvy hostitelů povolené, když je zapnuto výchozí odmítání.
cli.flag.fetch_block_host.help = Názvy hostitelů, které se vždy blokují, i když jsou povoleny jinde.
cli.flag.fetch_default_deny.help = Ve výchozím stavu odmítat všechny hostitele; povolit jen uvedený seznam.
cli.flag.trust_project_fetch_policy.help = Umožnit konfiguraci projektu rozšířit oprávnění zásady fetch.

cli.flag.manifest_evaluation_fuel.help = Omezit instrukce MiniJinja pro každé vyhodnocení manifestu.
cli.flag.manifest_fuel.help = Omezit instrukce MiniJinja v rámci jednoho manifestu.
cli.flag.manifest_rendered_value_bytes.help = Omezit počet bajtů vyrenderovaných do jedné hodnoty manifestu.
cli.flag.manifest_rendered_manifest_bytes.help = Omezit celkový počet bajtů vyrenderovaných v rámci jednoho manifestu.
cli.flag.manifest_source_bytes.help = Omezit počet bajtů zdroje šablon a maker spotřebovaných pro jeden manifest.
cli.flag.manifest_foreach_cardinality.help = Omezit počet hodnot zpracovaných jedním rozšířením foreach.
cli.flag.manifest_expanded_entries.help = Omezit počet cílů a akcí rozšířených z jednoho manifestu.
cli.flag.manifest_expanded_bytes.help = Omezit bajty uchované rozšířenými položkami foreach.
cli.flag.json.help = Vypisovat strojově čitelný výstup JSON.
cli.flag.no_input.help = Nikdy nečíst interaktivní vstup.
cli.flag.color.help = Zásada barevného výstupu (auto, always, never).
cli.flag.emoji.help = Zásada používání emodži (auto, always, never).
cli.flag.progress.help = Zásada zobrazování průběhu (auto, always, never).
cli.flag.accessibility.help = Zásada přístupného výstupu (auto, on, off).
cli.flag.default_targets.help = Výchozí cíle sestavení, pokud není žádný uveden.

# Popisy podpříkazů.
cli.subcommand.build.about = Sestavit cíle definované v manifestu (výchozí).
cli.subcommand.build.long_about = Sestavit požadované cíle; není-li žádný uveden, použít výchozí cíle z manifestu.
cli.subcommand.clean.about = Odstranit artefakty sestavení prostřednictvím Ninji.
cli.subcommand.clean.long_about = Vytvořit dočasný soubor Ninja a poté spustit `ninja -t clean`.
cli.subcommand.graph.about = Vypsat graf závislostí sestavení. Výchozí formát je DOT.
cli.subcommand.graph.long_about = Převést načtený manifest Netsuke na kanonický graf sestavení a zapsat jej jako Graphviz DOT, případně s přepínačem `--html` jako samostatnou stránku HTML. Zápis do souboru zajistí `--output <SOUBOR>`; `-` zapisuje na standardní výstup.
cli.subcommand.generate.about = Vytvořit manifest Ninja bez spuštění Ninji.
cli.subcommand.generate.long_about = Zapsat vytvořený manifest Ninja na standardní výstup nebo do souboru zvoleného přepínačem `--output`.
cli.subcommand.help.about = Vytisknout nápovědu na nejvyšší úrovni, nebo nápovědu pro pojmenované téma.
cli.subcommand.help.long_about = Bez tématu odpovídá příkazu `--help`. Pomocí `help targets` vytisknete katalog cílů a akcí pro vybraný soubor.

# Help catalogue headings and markers.
cli.help.actions_heading = Akce:
cli.help.targets_heading = Cíle:
cli.help.targets.about = Vypsat cíle a akce ve vybraném manifestu.
cli.help.targets.flag.edges.help = Zahrnout hrany závislostí a nezpracované recepty do výstupu JSON.
cli.help.default_marker = výchozí
cli.help.conditional_marker = podmíněný

# Text nápovědy přepínačů podpříkazu build.
cli.subcommand.build.flag.targets.help = Cíle k sestavení (při vynechání se použijí výchozí cíle z manifestu).

# Text nápovědy přepínačů podpříkazu graph.
cli.subcommand.graph.flag.html.help = Vykreslit graf jako samostatnou stránku HTML místo formátu DOT.
cli.subcommand.graph.flag.output.help = Zapsat artefakt grafu do SOUBORU; pro standardní výstup použijte `-`.

# Text nápovědy přepínačů podpříkazu generate.
cli.subcommand.generate.flag.output.help = Zapsat vytvořený manifest Ninja do SOUBORU místo na standardní výstup.

# Chyby ověření na příkazové řádce.
cli.validation.jobs.invalid_number = { $value } není platné číslo.
cli.validation.jobs.out_of_range = Počet úloh musí být mezi { $min } a { $max }.
cli.validation.scheme.empty = Schéma nesmí být prázdné.
cli.validation.scheme.invalid_start = Schéma „{ $scheme }“ musí začínat písmenem ASCII.
cli.validation.scheme.invalid = Neplatné schéma „{ $scheme }“.
cli.validation.locale.empty = Jazyková značka nesmí být prázdná.
cli.validation.locale.invalid = Neplatná jazyková značka „{ $locale }“.
cli.validation.color.invalid = Neplatná zásada barev „{ $value }“. Platné možnosti: auto, always, never.
cli.validation.emoji.invalid = Neplatná zásada emodži „{ $value }“. Platné možnosti: auto, always, never.
cli.validation.progress.invalid = Neplatná zásada průběhu „{ $value }“. Platné možnosti: auto, always, never.
cli.validation.accessibility.invalid = Neplatná zásada přístupnosti „{ $value }“. Platné možnosti: auto, on, off.
cli.validation.config.expected_object = Hodnoty z příkazové řádky se měly serializovat do objektu, obdrženo { $value }.

# Chybové zprávy z Clapu.
clap-error-missing-argument = Chybí povinný argument: { $argument }
clap-error-missing-subcommand = Chybí podpříkaz. Dostupné možnosti: { $valid_subcommands }
clap-error-unknown-argument = Neznámý argument: { $argument }
clap-error-invalid-value = Neplatná hodnota argumentu { $argument }: { $value }
clap-error-too-many-values = Neočekávaná hodnota argumentu { $argument }: { $value }
clap-error-invalid-subcommand = Neznámý podpříkaz: { $subcommand }
# Poznámka: value-validation je formulováno jinak než invalid-value, aby se
# odlišily chyby vlastních ověřovačů (ErrorKind::ValueValidation) od neshody
# typů (ErrorKind::InvalidValue).
clap-error-value-validation = Ověření selhalo pro { $argument }: { $value }
clap-error-invalid-utf8 = V jednom nebo více argumentech byla zjištěna neplatná UTF-8.

# Chyby a kontext běhu.
runner.manifest.not_found = Manifest „{ $manifest_name }“ nebyl v adresáři { $directory } nalezen.
runner.manifest.not_found.help = Ověřte, že manifest existuje, nebo zadejte `--file` se správnou cestou.
runner.manifest.path_missing_name = Cesta k manifestu „{ $path }“ neobsahuje název souboru.
cli.file.non_utf8 = Cesta k manifestu „{ $path }“ není platné UTF-8.
runner.manifest.directory_label = adresář `{ $directory }`
runner.manifest.current_directory_label = aktuální adresář
runner.manifest.default_not_declared = Výchozí položka manifestu „{ $default }“ neoznačuje deklarovanou akci ani cíl.
runner.context.network_policy = Síťovou zásadu se nepodařilo sestavit.
runner.context.load_manifest = Manifest v { $path } se nepodařilo načíst.
runner.context.build_graph = Z manifestu se nepodařilo sestavit graf.
runner.context.generate_ninja = Manifest Ninja se nepodařilo vytvořit.
runner.context.render_graph = Artefakt grafu se nepodařilo vykreslit.
runner.help.targets_edges_require_json = Volba --edges vyžaduje --json na nejvyšší úrovni.
runner.ninja.spawn_failed = Nepodařilo se spustit program Ninja `{ $program }`.
runner.ninja.spawn_failed.help = Nainstalujte Ninja a ujistěte se, že `{ $program }` je spustitelný, nebo nastavte NETSUKE_NINJA na cestu ke spustitelnému souboru Ninja.
runner.ninja.build_failed = Ninja ohlásil selhání sestavení { $status }.
runner.ninja.tool_failed = Nástroj Ninja `{ $tool }` ohlásil selhání { $status }.

runner.io.create_temp_file = Dočasný soubor Ninja se nepodařilo vytvořit.
runner.io.write_temp_ninja = Dočasný soubor Ninja se nepodařilo zapsat.
runner.io.flush_temp_ninja = Vyrovnávací paměť dočasného souboru Ninja se nepodařilo vyprázdnit.
runner.io.sync_temp_ninja = Dočasný soubor Ninja se nepodařilo synchronizovat.
runner.io.create_parent_dir = Nadřazený adresář { $path } se nepodařilo vytvořit.
runner.io.create_ninja_file = Soubor Ninja v { $path } se nepodařilo vytvořit.
runner.io.write_ninja_file = Soubor Ninja v { $path } se nepodařilo zapsat.
runner.io.flush_ninja_file = Vyrovnávací paměť souboru Ninja v { $path } se nepodařilo vyprázdnit.
runner.io.sync_ninja_file = Soubor Ninja v { $path } se nepodařilo synchronizovat.
runner.io.open_ambient_dir = Okolní adresář se nepodařilo otevřít.
cli.directory.non_utf8 = Cesta pracovního adresáře není platná v UTF-8. ({ $path })
runner.io.no_existing_ancestor = Pro { $path } neexistuje žádný nadřazený adresář.
runner.io.derive_relative_path = Relativní cestu pro Ninju se nepodařilo odvodit.
runner.io.non_utf8_path = Cesty, které nejsou v UTF-8, nejsou podporovány (cesta: { $path }).
runner.io.write_stdout = Manifest Ninja se nepodařilo zapsat na standardní výstup.
runner.io.flush_stdout = Vyrovnávací paměť standardního výstupu se nepodařilo vyprázdnit.
runner.io.dyndep.create_dir = Nepodařilo se vytvořit adresář dyndep { $path }.
runner.io.dyndep.read = Nepodařilo se přečíst vygenerovaný soubor dyndep (cesta: { $path }).
runner.io.dyndep.write = Nepodařilo se zapsat vygenerovaný soubor dyndep (cesta: { $path }).
runner.io.dyndep.rename = Nepodařilo se dokončit vygenerovaný soubor dyndep (cesta: { $path }).
runner.io.dyndep.corrupt = Vygenerovaný soubor dyndep (cesta: { $path }) neodpovídá očekávanému obsahu; odstraňte pouze tento soubor a zkuste to znovu.
runner.io.dyndep.temp_collisions = Po opakovaných kolizích názvů se nepodařilo vytvořit jedinečný dočasný soubor dyndep (cesta: { $path }).
runner.io.dyndep.too_large = Vygenerovaný soubor dyndep (cesta: { $path }) překračuje limit ověření { $limit } bajtů.

# Diagnostika manifestu.
manifest.parse = Zpracování manifestu selhalo.
manifest.schema_version.missing = [netsuke::manifest::schema_version] Manifest musí deklarovat 'netsuke_version'.
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' musí být vydání sémantické verze ve tvaru MAJOR.MINOR.0.
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } deklaruje schéma manifestu { $declared }, ale Netsuke podporuje schéma { $supported }.
manifest.schema_version.help = Deklarujte přesně podporované vydání schématu ve tvaru MAJOR.MINOR.0, bez předběžné verze a metadat sestavení.
manifest.structure_error = Chyba struktury manifestu u { $name }: { $details }
manifest.yaml.parse = Chyba zpracování YAML na řádku { $line }, sloupci { $column }: { $details }
manifest.yaml.label = neplatný YAML
manifest.yaml.hint.tabs = YAML nepovoluje tabulátory; k odsazení používejte mezery.
manifest.yaml.hint.list_item = Položky seznamu YAML musí začínat znakem „-“ a být správně odsazené.
manifest.yaml.hint.expected_colon = Vypadá to na položku mapování; za klíčem chybí „:“.
manifest.yaml.hint.mapping_values = Mapování YAML vyžadují za „:“ hodnotu (nebo vnořený blok).
manifest.yaml.hint.invalid_token = Token YAML je neplatný nebo neočekávaný.
manifest.yaml.hint.escape = Escapujte zpětná lomítka nebo odstraňte neplatné únikové sekvence.
manifest.env.missing = Povinná proměnná prostředí není nastavena.
manifest.env.invalid_utf8 = Proměnná prostředí obsahuje neplatné UTF-8.
manifest.env.blocked = Přístup k proměnné prostředí je zablokován.
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = Hodnota default v env musí být řetězec; typ obdržené hodnoty: { $kind }.
manifest.vars.not_object = Položka `vars` manifestu musí být mapování nebo objekt.
manifest.vars.reserved_name = Klíč `vars` '{ $name }' v manifestu je vyhrazen pro vestavěného pomocníka šablon; přejmenujte proměnnou.
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] Překryv šablony '{ $name }' koliduje s oborem { $kind }; přejmenujte překryv.
manifest.read_failed = Manifest v { $path } se nepodařilo přečíst.
manifest.resolve_workspace_root = Kořen pracovního prostoru se nepodařilo určit.
manifest.workspace_non_utf8 = Kořenová cesta pracovního prostoru „{ $path }“ není platné UTF-8.
manifest.path_non_utf8 = Cesta manifestu „{ $manifest }“ není platné UTF-8: { $path }.
manifest.path_missing_name = Cesta k manifestu „{ $path }“ neobsahuje název souboru.
manifest.open_workspace_failed = Pracovní prostor { $workspace } se nepodařilo otevřít pro manifest { $manifest }.
manifest.foreach.not_iterable = Výraz `foreach` nelze procházet.
manifest.foreach.serialise_item = Položku výrazu `foreach` se nepodařilo serializovat.
manifest.when.empty = Výraz `when` nesmí být prázdný.
manifest.when.eval_error = Výraz `when` „{ $expr }“ se nepodařilo vyhodnotit.
manifest.when.template_error = Šablonu `when` „{ $expr }“ se nepodařilo vykreslit.
manifest.target.vars_not_object = Položka `vars` cíle musí být objekt, obdrženo { $value }.
manifest.vars.entry_not_object = Položka `vars` manifestu musí být objekt.
manifest.field_not_string = Pole „{ $field }“ musí být řetězec.
manifest.expression.parse_error = Výraz { $name } se nepodařilo zpracovat.
manifest.expression.eval_error = Výraz { $name } se nepodařilo vyhodnotit.

# Diagnostika maker manifestu.
manifest.macro.signature_missing_identifier = V hlavičce makra chybí identifikátor.
manifest.macro.signature_missing_params = V hlavičce makra chybí parametry.
manifest.macro.compile_failed = Makro { $name } se nepodařilo přeložit.
manifest.macro.sequence_invalid = Makra musí být definována jako mapování názvů na šablony.
manifest.macro.register_failed = Makra manifestu se nepodařilo zaregistrovat.
manifest.macro.not_initialised = Prostředí maker není inicializováno.
manifest.macro.caller_invalid = Volající makra musí být řetězec.
manifest.macro.template_load_failed = Šablonu makra se nepodařilo načíst.
manifest.macro.init_failed = Prostředí maker se nepodařilo inicializovat.
manifest.macro.missing = Makro { $name } chybí.
manifest.macro.call_block_order_hint = Blok volání dosáhl globálního záložního makra. Přesuňte později definované volané makro před volající makro. Změna pořadí neopraví blok volání dosažený z výrazu `when`; na této cestě se mu vyhněte.

# Chyby vzorů glob v manifestu.
manifest.glob.unmatched_brace = Neplatný vzor glob „{ $pattern }“: „{ $character }“ bez protějšku na pozici { $position }.
manifest.glob.invalid_pattern = Neplatný vzor glob „{ $pattern }“: { $detail }.
manifest.glob.unknown_pattern_error = neznámá chyba vzoru.
manifest.glob.io_failed = Glob selhal pro „{ $pattern }“: { $detail }.
manifest.glob.unknown_io_error = neznámá vstupně-výstupní chyba.
manifest.command_list_empty = Pole „command“ nesmí být prázdné: zadejte řetězec s příkazem nebo neprázdný seznam.
manifest.command_isolation_recipe = Pole „command_isolation“ vyžaduje recept se seznamem příkazů.
manifest.command_isolation_scalar = „command_isolation: isolated“ vyžaduje seznam příkazů.
manifest.console_dependency_only = Položky obsahující pouze závislosti nemohou vybrat fond konzole.

# Chyby mezikódu.
ir.rule_not_found = Pravidlo „{ $rule }“, na které odkazuje cíl „{ $target }“, nebylo nalezeno.
ir.multiple_rules = Cíl „{ $target }“ musí odkazovat právě na jedno pravidlo, obdrženo { $rules }.
ir.multiple_rules_truncated = Cíl „{ $target }“ musí odkazovat právě na jedno pravidlo, obdrženo { $rules } a { $omitted ->
    [one] { $omitted } další název.
    [few] { $omitted } další názvy.
    [many] { $omitted } dalšího názvu.
   *[other] { $omitted } dalších názvů.
}
ir.empty_rule = Cíl „{ $target }“ musí odkazovat na pravidlo.
ir.duplicate_outputs = Byly zjištěny duplicitní výstupy: { $outputs }.
ir.circular_dependency = Byla zjištěna cyklická závislost: { $cycle }.
ir.action_serialisation = Akci se nepodařilo serializovat: { $details }.
ir.invalid_command = Neplatné vložení v příkazu: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = značka receptu v chráněné oblasti shellu
ir.invalid_command_reason.marker_in_here_string = značka receptu v řetězci here-string prostředí PowerShell
ir.invalid_command_reason.marker_in_raw_argument = značka receptu v nezpracovaných argumentech nativního příkazu
ir.invalid_command_reason.escape_before_marker = úniková sekvence před značkou receptu
ir.invalid_command_reason.unsupported_marker_position = značka receptu na nepodporované pozici ve zdrojovém textu
ir.invalid_command_reason.unmatched_backtick = nespárovaný obrácený apostrof
ir.invalid_command_reason.unparseable_command = syntaxe shellu, kterou nelze analyzovat
ir.invalid_command_reason.ambiguous_ansi_c_quote = řetězec v uvozovkách ANSI-C s únikovou sekvencí
ir.heredoc_delimiter_reason.missing_delimiter = nepodporovaná syntaxe oddělovače heredoc: chybějící oddělovač
ir.heredoc_delimiter_reason.unclosed_quote = nepodporovaná syntaxe oddělovače heredoc: neuzavřené uvozovky
ir.heredoc_delimiter_reason.trailing_backslash = nepodporovaná syntaxe oddělovače heredoc: koncové zpětné lomítko
ir.heredoc_delimiter_reason.line_continuation = nepodporovaná syntaxe oddělovače heredoc: pokračování řádku
ir.heredoc_delimiter_reason.unsupported_expansion = nepodporovaná syntaxe oddělovače heredoc: expanze
ir.heredoc_delimiter_reason.unsupported_command_substitution = nepodporovaná syntaxe oddělovače heredoc: substituce příkazu
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = nepodporovaná syntaxe oddělovače heredoc: vykreslený oddělovač
ir.heredoc_boundary_reason.foreign_frame = nepodporovaná hranice heredoc: deklarace a příkazový řádek zasahují do různých oblastí
ir.heredoc_boundary_reason.backtick_newline = nepodporovaná hranice heredoc: nový řádek v substituci příkazu
ir.heredoc_boundary_reason.arithmetic_newline = nepodporovaná hranice heredoc: nový řádek v aritmetické expanzi
ir.heredoc_boundary_reason.parameter_expansion_newline = nepodporovaná hranice heredoc: nový řádek v expanzi parametru
ir.unplaced_case = Nepodporovaná substituce příkazu: 'case' mimo rozpoznanou pozici příkazu (napište jej jako první v substituci, po oddělovači nebo na začátku skupiny ve složených závorkách).
ir.ambiguous_substitution_boundary = Nejednoznačná hranice substituce příkazu na znaku { $position }; oddělte uzavírací závorku substituce od následujícího '#'.
ir.unfinished_power_shell_region = Položka { $entry } seznamu příkazů PowerShell končí uvnitř { $region }; uzavřete oblast nebo slučte položku s následující.
ir.recipe_expansion_budget_exceeded = Rozšíření receptu překročilo bajtový rozpočet manifestu při limitu { $limit }.

# Chyby při generování souborů Ninja.
ninja_gen.missing_action = Chybí akce „{ $id }“, na kterou odkazuje hrana sestavení.
ninja_gen.invalid_action_id = Identifikátor akce '{ $id }' není platný název pravidla Ninja; identifikátory musí být neprázdné a smějí obsahovat pouze písmena ASCII, číslice a znaky '_', '.' a '-'.
ninja_gen.reserved_action_id = Identifikátor akce '{ $id }' pojmenovává vestavěné pravidlo Ninja; zvolte jiný klíč akce.
ninja_gen.console_dependency_only = Hrana sestavení „{ $output }“ nemůže vybrat fond konzole, protože její akce slouží pouze jako závislost.
ninja_gen.console_pool_conflict = Hrana sestavení „{ $output }“ vybírá fond konzole, ale její akce požaduje vlastní fond „{ $pool }“.
ninja_gen.format = Výstup manifestu Ninja se nepodařilo naformátovat.
ninja_gen.dyndep_files_required = Toto sestavení vyžaduje vygenerovaný balíček Ninja; použijte `netsuke build`, `netsuke clean` nebo `netsuke generate`, aby se soubory dyndep materializovaly.
ninja_gen.reserved_output_path = Cesta '{ $path }' je vyhrazena pro vygenerovaný stav sestavení Netsuke.
ninja_gen.unsupported_path_character = Cesta '{ $path }' obsahuje nepodporovaný znak cesty Ninja '{ $character }'.
ninja_gen.progress.inline = Sestavuje se: { $name }
ninja_gen.progress.command_list = { $count ->
    [one] Sestavuje se: { $name } ({ $count } příkaz)
    [few] Sestavuje se: { $name } ({ $count } příkazy)
    [many] Sestavuje se: { $name } ({ $count } příkazu)
   *[other] Sestavuje se: { $name } ({ $count } příkazů)
}

# Ověření vzorů hostitelů.
host_pattern.empty = Vzor hostitele nesmí být prázdný.
host_pattern.contains_scheme = Vzor hostitele „{ $pattern }“ nesmí obsahovat schéma URL.
host_pattern.contains_slash = Vzor hostitele „{ $pattern }“ nesmí obsahovat znak „/“.
host_pattern.missing_suffix = Vzor hostitele „{ $pattern }“ musí obsahovat příponu za „*.“.
host_pattern.empty_label = Vzor hostitele „{ $pattern }“ obsahuje prázdný štítek.
host_pattern.invalid_chars = Vzor hostitele „{ $pattern }“ obsahuje neplatné znaky.
host_pattern.invalid_label_edge = Štítky vzoru hostitele „{ $pattern }“ nesmějí začínat ani končit znakem „-“.
host_pattern.label_too_long = Vzor hostitele „{ $pattern }“ obsahuje štítek delší než 63 znaků.
host_pattern.too_long = Vzor hostitele „{ $pattern }“ překračuje limit 255 znaků.

# Síťová zásada.
network_policy.scheme.empty = Schéma nesmí být prázdné.
network_policy.scheme.invalid = Schéma „{ $scheme }“ obsahuje neplatné znaky.
network_policy.allowlist.empty = Seznam povolených hostitelů nesmí být prázdný.
network_policy.scheme.not_allowed = Schéma „{ $scheme }“ není povoleno.
network_policy.missing_host = V adrese URL chybí hostitel.
network_policy.host.blocked = Hostitel „{ $host }“ je zásadou blokován.
network_policy.host.not_allowlisted = Hostitel „{ $host }“ není na seznamu povolených.

# Konfigurace standardní knihovny.
stdlib.config.default_fetch_cache_invalid = Výchozí cesta mezipaměti fetch musí být relativní.
stdlib.config.default_which_cache_invalid = Výchozí kapacita mezipaměti which musí být kladná.
stdlib.config.workspace_root_absolute = Kořenová cesta pracovního prostoru musí být absolutní.
stdlib.config.file_read_limit_positive = Limit čtení souborů musí být kladný.
stdlib.config.fetch_response_limit_positive = Limit odpovědi fetch musí být kladný.
stdlib.config.command_output_limit_positive = Limit zachyceného výstupu příkazů musí být kladný.
stdlib.config.command_stream_limit_positive = Limit proudu příkazů musí být kladný.
stdlib.config.which_cache_capacity_positive = Kapacita mezipaměti which musí být kladná.
stdlib.config.skip_dir_empty = Položky přeskakovaných adresářů nesmějí být prázdné.
stdlib.config.skip_dir_navigation = Položky přeskakovaných adresářů nesmějí obsahovat „..“.
stdlib.config.skip_dir_separator = Položky přeskakovaných adresářů nesmějí obsahovat oddělovače cest.
stdlib.config.fetch_cache_empty = Cesta mezipaměti fetch nesmí být prázdná.
stdlib.config.fetch_cache_not_relative = Cesta mezipaměti fetch musí být relativní, obdrženo { $path }.
stdlib.config.fetch_cache_escapes = Cesta mezipaměti fetch nesmí opustit pracovní prostor: { $path }.
stdlib.config.open_workspace_root = Aktuální adresář se nepodařilo otevřít jako kořen pracovního prostoru stdlib.
stdlib.config.resolve_cwd = Aktuální adresář se nepodařilo určit jako kořen pracovního prostoru stdlib.
stdlib.config.cwd_non_utf8 = Aktuální adresář obsahuje části, které nejsou v UTF-8: { $path }.

# Diagnostika pomocníka fetch.
stdlib.fetch.url_invalid = Neplatná adresa URL „{ $url }“: { $details }.
stdlib.fetch.disallowed = Adresa URL „{ $url }“ není povolena: { $details }.
stdlib.fetch.failed = Z adresy „{ $url }“ se nepodařilo stáhnout data: { $details }.
stdlib.fetch.redirect_loop = Byla zjištěna smyčka přesměrování na adrese „{ $url }“.
stdlib.fetch.redirect_limit_exceeded = Počet přesměrování překročil limit { $limit } při stahování z adresy „{ $url }“.
stdlib.fetch.redirect_location_invalid = Neplatná adresa přesměrování „{ $location }“ z adresy „{ $url }“: { $details }.
stdlib.fetch.redirect_disallowed = Adresa URL přesměrování „{ $url }“ není povolena: { $details }.
stdlib.fetch.redirect_location_missing = Odpověď s přesměrováním z adresy „{ $url }“ neobsahovala hlavičku Location.
stdlib.fetch.cache_read_failed = Položku mezipaměti „{ $name }“ se nepodařilo přečíst: { $details }.
stdlib.fetch.cache_open_failed = Položku mezipaměti „{ $name }“ se nepodařilo otevřít: { $details }.
stdlib.fetch.response_read_failed = Odpověď z „{ $url }“ se nepodařilo přečíst: { $details }.
stdlib.fetch.response_buffer_overflow = Přetečení vyrovnávací paměti při čtení „{ $url }“.
stdlib.fetch.cache_write_failed = Mezipaměť pro „{ $url }“ se nepodařilo zapsat: { $details }.
stdlib.fetch.response_limit_exceeded = Odpověď z „{ $url }“ překročila limit { $limit } bajtů.
stdlib.fetch.cache_limit_exceeded = Odpověď „{ $name }“ v mezipaměti překročila limit { $limit } bajtů.
stdlib.fetch.io_failed = Akce „{ $action }“ selhala pro { $path }: { $details }.
stdlib.fetch.action.sync_cache = synchronizace mezipaměti fetch
stdlib.fetch.action.create_cache_dir = vytvoření adresáře mezipaměti fetch
stdlib.fetch.action.open_cache_dir = otevření adresáře mezipaměti fetch
stdlib.fetch.action.stat_cache = zjištění údajů o položce mezipaměti fetch
stdlib.fetch.action.open_cache_entry = otevření položky mezipaměti fetch

# Diagnostika pomocníka pro příkazy.
stdlib.command.location = příkaz „{ $command }“ v šabloně „{ $template }“
stdlib.command.spawn_failed = { $location } se nepodařilo spustit: { $details }.
stdlib.command.io_failed = { $location } selhal: { $details }.
stdlib.command.closed_input_early = Vstup se uzavřel dříve, než byl zápis do příkazu dokončen.
stdlib.command.broken_pipe = Přerušená roura při běhu { $location }: { $details }.
stdlib.command.terminated_by_signal = { $location } byl ukončen signálem.
stdlib.command.exited_with_status = { $location } skončil se stavem { $status }.
stdlib.command.output_limit_exceeded = { $location } překročil limit { $mode } ve výši { $limit } bajtů pro { $stream }.
stdlib.command.timeout = { $location } překročil časový limit { $seconds } s.
stdlib.command.exit_status_suffix = (návratový kód { $status })
stdlib.command.signal_suffix = (ukončeno signálem)
stdlib.command.shell.empty = Příkaz shellu nesmí být prázdný.
stdlib.command.grep.empty_pattern = Vzor pro grep nesmí být prázdný.
stdlib.command.grep.flags_not_string = Přepínače grepu musí být řetězce.
stdlib.command.quote.invalid = Argument { $arg } se nepodařilo uzavřít do uvozovek: { $details }.
stdlib.command.quote.line_break = Argumenty obsahující návrat vozíku nebo konec řádku nelze bezpečně uzavřít do uvozovek.
stdlib.command.input_undefined = Vstupní hodnota není definována.
stdlib.command.tempfile.root_required = Pro vytváření dočasných souborů příkazů je nutný kořen pracovního prostoru.
stdlib.command.tempfile.create_failed = Dočasný soubor příkazu se nepodařilo vytvořit: { $details }.
stdlib.command.options.invalid_utf8 = Klíč volby příkazu musí být platné UTF-8.
stdlib.command.option.mode_not_string = Režim výstupu musí být řetězec.
stdlib.command.options.invalid_type = Volby příkazu musí být objekt.
stdlib.command.output.mode_unsupported = Nepodporovaný režim výstupu „{ $mode }“.
stdlib.command.output.mode.capture = zachytávání
stdlib.command.output.mode.streaming = proudové zpracování
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } není dostupné v rámci `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote očekával řetězec, ale obdržel { $kind }.
stdlib.shell.quote.control_character = Hodnotu obsahující nulový bajt, návrat vozíku nebo konec řádku nelze uzavřít do uvozovek.
stdlib.shell.dialect_invalid = Neznámý dialekt shellu { $dialect }; očekáván jeden z { $accepted }.
stdlib.shell.dialect_not_string = Volba dialect v shell musí být řetězec; typ obdržené hodnoty: { $kind }.
stdlib.shell.join.not_sequence = shell_join očekával posloupnost, ale obdržel { $kind }.
stdlib.shell.join.item_not_string = Prvek { $index } v shell_join má typ { $kind }, nikoli řetězec.
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join by překročil strop { $limit } bajtů zakódovaného výstupu u prvku { $index }. Zkraťte spojovanou posloupnost.
stdlib.shell.positional_option = { $filter } přijímá své volby jako klíčová slova; zapište { $example }.

# Diagnostika pomocníka pro cesty.
stdlib.path.io.failed = Akce „{ $action }“ selhala pro { $path } ({ $label }).
stdlib.path.io.failed_with_detail = Akce „{ $action }“ selhala pro { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = Akce „{ $action }“ selhala pro { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = nenalezeno
stdlib.path.io.permission_denied = přístup odepřen
stdlib.path.io.already_exists = již existuje
stdlib.path.io.invalid_input = neplatný vstup
stdlib.path.io.invalid_data = neplatná data
stdlib.path.io.timed_out = vypršel časový limit
stdlib.path.io.interrupted = přerušeno
stdlib.path.io.would_block = došlo by k zablokování
stdlib.path.io.write_zero = zapsáno nula bajtů
stdlib.path.io.unexpected_eof = neočekávaný konec souboru
stdlib.path.io.broken_pipe = přerušená roura
stdlib.path.io.connection_refused = spojení odmítnuto
stdlib.path.io.connection_reset = spojení resetováno
stdlib.path.io.connection_aborted = spojení přerušeno
stdlib.path.io.not_connected = bez spojení
stdlib.path.io.addr_in_use = adresa se již používá
stdlib.path.io.addr_not_available = adresa není dostupná
stdlib.path.io.out_of_memory = došla paměť
stdlib.path.io.unsupported = nepodporováno
stdlib.path.io.file_too_large = soubor je příliš velký
stdlib.path.io.resource_busy = prostředek je zaneprázdněn
stdlib.path.io.executable_busy = spustitelný soubor je zaneprázdněn
stdlib.path.io.deadlock = uváznutí
stdlib.path.io.crosses_devices = překračuje hranici zařízení
stdlib.path.io.too_many_links = příliš mnoho odkazů
stdlib.path.io.invalid_filename = neplatný název souboru
stdlib.path.io.arg_list_too_long = seznam argumentů je příliš dlouhý
stdlib.path.io.stale_handle = zastaralý popisovač síťového souboru
stdlib.path.io.storage_full = úložiště je plné
stdlib.path.io.not_seekable = nelze v něm nastavovat pozici
stdlib.path.io.network_down = síť je mimo provoz
stdlib.path.io.network_unreachable = síť je nedosažitelná
stdlib.path.io.host_unreachable = hostitel je nedosažitelný
stdlib.path.io.other = vstupně-výstupní chyba
stdlib.path.action.canonicalize = kanonizace
stdlib.path.action.open_directory = otevření adresáře
stdlib.path.action.stat = zjištění údajů
stdlib.path.action.read = čtení
stdlib.path.action.open_file = otevření souboru
stdlib.path.with_suffix.empty_separator = with_suffix vyžaduje neprázdný oddělovač.
stdlib.path.relative_to.mismatch = { $path } není relativní vůči { $root }.
stdlib.path.expanduser.unsupported = Rozvoj znaku ~ pro konkrétního uživatele není podporován.
stdlib.path.expanduser.no_home = Znak ~ nelze rozvinout: není nastavena žádná proměnná prostředí domovského adresáře.
stdlib.path.contents.file_too_large = Soubor „{ $path }“ překročil limit čtení { $limit } bajtů.
stdlib.path.contents.not_regular_file = Soubor „{ $path }“ není běžný soubor.
stdlib.path.contents.outside_workspace = Soubor „{ $path }“ je mimo pracovní prostor; filtry pro čtení souborů čtou pouze v rámci nakonfigurovaného kořene pracovního prostoru.
stdlib.path.contents.unsupported_encoding = Nepodporované kódování „{ $encoding }“.
stdlib.path.contents.utf8_decoder_stalled = Nepodařilo se dekódovat „{ $path }“ jako UTF-8: dekodér se zasekl.
stdlib.path.hash.unsupported_algorithm = Nepodporovaný hashovací algoritmus „{ $algorithm }“.
stdlib.path.hash.unsupported_algorithm_legacy = Nepodporovaný hashovací algoritmus „{ $algorithm }“ (zapněte funkci „{ $feature }“).

# Diagnostika pomocníků pro kolekce.
stdlib.collections.flatten.expected_sequence = flatten očekával prvky posloupnosti, ale nalezl { $kind }.
stdlib.collections.flatten.depth_limit = flatten překročil limit hloubky vnoření { $limit }.
stdlib.collections.flatten.item_limit = flatten překročil limit { $limit } zachovaných položek.
stdlib.collections.flatten.visit_limit = flatten překročil limit { $limit } navštívených položek.
stdlib.collections.compact.not_sequence = compact očekává posloupnost; typ obdržené hodnoty: { $kind }.
stdlib.collections.group_by.empty_attribute = group_by vyžaduje neprázdný atribut.
stdlib.collections.group_by.unresolved = group_by nedokázal najít „{ $attr }“ u prvku typu { $kind }.
stdlib.collections.key.invalid_value = { $filter } odmítl hodnotu, kterou engine označil jako neplatnou.
stdlib.collections.key.occurrence_limit = { $filter } odmítl klíč, protože byl vyčerpán limit strukturálního hašování { $limit } výskytů hodnot.
stdlib.collections.key.depth_limit = { $filter } odmítl klíč vnořený hlouběji než { $limit } úrovní.
stdlib.collections.key.byte_limit = { $filter } odmítl klíč, protože byl vyčerpán limit strukturálního hašování { $limit } bajtů.

# Diagnostika pomocníků pro čas.
stdlib.time.offset.invalid = Posun now „{ $offset }“ je neplatný: očekáváno „+HH:MM[:SS]“ nebo „Z“.
stdlib.time.timedelta.overflow = Přetečení timedelta při přičítání složky { $component }.
stdlib.time.label.weeks = týdny
stdlib.time.label.days = dny
stdlib.time.label.hours = hodiny
stdlib.time.label.minutes = minuty
stdlib.time.label.seconds = sekundy
stdlib.time.label.milliseconds = milisekundy
stdlib.time.label.microseconds = mikrosekundy
stdlib.time.label.nanoseconds = nanosekundy

# Diagnostika pomocníka which.
stdlib.which.not_found = [netsuke::jinja::which::not_found] příkaz „{ $command }“ nebyl nalezen po prohledání { $count } položek proměnné PATH. Náhled: { $preview }
stdlib.which.not_found.hint.cwd_auto = Režim auto prohledává pouze adresáře výslovně uvedené v PATH.
stdlib.which.not_found.hint.cwd_always = Režim always prohledává před adresáři uvedenými v PATH pouze aktuální adresář.
stdlib.which.not_found.hint.workspace = Chcete-li rekurzivně prohledat strom pracovního prostoru, použijte cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] příkaz „{ $command }“ v „{ $path }“ chybí nebo není spustitelný.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <prázdné>
stdlib.which.path_entry.non_utf8 = Položka č. { $index } proměnné PATH obsahuje znaky, které nejsou v UTF-8; Netsuke vyžaduje cesty v UTF-8.
stdlib.which.command.empty = which vyžaduje neprázdný řetězec.
stdlib.which.cwd_mode.invalid = cwd_mode musí být 'auto', 'always', 'never' nebo 'workspace-recursive', zadáno '{ $mode }'.
stdlib.which.cwd.resolve_failed = Aktuální adresář se nepodařilo určit: { $details }.
stdlib.which.cwd.non_utf8 = Aktuální adresář obsahuje části, které nejsou v UTF-8.
stdlib.which.canonicalize_failed = Cestu „{ $path }“ se nepodařilo kanonizovat: { $details }.
stdlib.which.is_executable = Nepodařilo se zjistit, zda je „{ $path }“ spustitelný: { $details }.
stdlib.which.canonicalize_non_utf8 = Kanonická cesta obsahuje části, které nejsou v UTF-8.
stdlib.which.workspace_non_utf8 = Cesta pracovního prostoru obsahuje při hledání příkazu „{ $command }“ části, které nejsou v UTF-8: { $path }.
stdlib.which.walkdir_error = Chyba při procházení pracovního prostoru během hledání příkazu: { $details }.

# Registrace standardní knihovny.
stdlib.register.open_dir = Aktuální adresář se nepodařilo otevřít pro registraci stdlib.
stdlib.register.resolve_dir = Aktuální adresář se nepodařilo určit pro registraci stdlib.
stdlib.register.dir_non_utf8 = Aktuální adresář obsahuje části, které nejsou v UTF-8: { $path }.

# Hlášení stavu v přístupném režimu výstupu.
status.state.pending = čeká
status.state.running = probíhá
status.state.done = hotovo
status.state.failed = selhalo
status.stage.label = Fáze { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = Úloha { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = Čtení souboru manifestu
status.stage.initial_yaml_parsing = Zpracování dokumentu YAML
status.stage.template_expansion = Rozvíjení direktiv šablon
status.stage.final_rendering = Deserializace a vykreslení hodnot manifestu
status.stage.ir_generation_validation = Sestavení a ověření grafu závislostí
status.stage.ninja_synthesis = Sestavení plánu Ninja
status.stage.ninja_synthesis_execute = Sestavení plánu Ninja a spuštění { $tool }
status.stage.graph_rendering = Vykreslování artefaktu grafu
status.stage.graph_rendering_with_tool = Vykreslování { $tool }
status.complete = { $tool }: dokončeno.
status.timing.summary_header = Souhrn časů podle fází:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = Celkový čas zpracování: { $duration }
status.tool.build = Sestavení
status.tool.clean = Vyčištění
status.tool.graph = Graf
status.tool.graph_html = Graf (HTML)
status.tool.generate = Generování
status.tool.help_targets = Katalog cílů

# Texty vykreslování grafu do HTML.
graph.html.title = Graf sestavení Netsuke
graph.html.heading = Graf sestavení Netsuke
graph.html.description = Graf sestavení vykreslený nástrojem Netsuke
graph.html.outline.summary = Cíle a závislosti (textový přehled)
graph.html.outline.no_inputs = Žádné vstupy
graph.html.noscript.notice = JavaScript je vypnutý. Textový přehled výše obsahuje celý graf; níže následuje zdroj DOT.
graph.projection.edge_budget_exceeded = Projekce grafu vyžaduje { $required } hran závislost-výstup, ale limit je { $limit }.
graph.projection.byte_budget_exceeded = Projekce grafu vyžaduje přibližně { $required } bajtů, ale limit je { $limit }.
graph.projection.reference_budget_exceeded = Projekce grafu vyžaduje { $required } odkazů na uzly nebo výchozí cíle, ale limit je { $limit }.
graph.render.budget_exceeded = Vykreslený artefakt grafu vyžaduje alespoň { $required } bajtů, ale limit je { $limit }.

# Sémantické předpony přístupného výstupu.
semantic.prefix.error = Chyba:
semantic.prefix.warning = Varování:
semantic.prefix.success = Úspěch:
semantic.prefix.info = Informace:
semantic.prefix.timing = Čas:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# Příklady množných tvarů pro překladatele.
# Čeština používá kategorie CLDR `one`, `few`, `many` a `other`; `few` pokrývá
# 2–4 a `many` desetinná čísla.
example.files_processed = { $count ->
    [one] Zpracován { $count } soubor.
    [few] Zpracovány { $count } soubory.
    [many] Zpracováno { $count } souboru.
   *[other] Zpracováno { $count } souborů.
}

example.errors_found = { $count ->
    [0] Nebyly nalezeny žádné chyby.
    [one] Nalezena { $count } chyba.
    [few] Nalezeny { $count } chyby.
    [many] Nalezeno { $count } chyby.
   *[other] Nalezeno { $count } chyb.
}
manifest.budget.exceeded = Rozpočet prostředků manifestu byl během fáze { $stage } vyčerpán po dosažení hodnoty { $limit }.

cli.flag.env_allow_var.help = Proměnná prostředí povolená pomocníkovi env() manifestu.
cli.flag.env_block_var.help = Proměnná prostředí blokovaná pomocníkovi env() manifestu.

# Analýza manifestu (`netsuke check`).
cli.subcommand.check.about = Analyzovat manifest bez generování či spuštění sestavení.
cli.subcommand.check.long_about = Prozkoumat zvolený manifest na konstrukce, které sice projdou rozborem, ale jsou pravděpodobně chybné, nebezpečné, nepřenositelné nebo nepříznivé pro mezipaměť.
cli.subcommand.check.flag.rule.help = Nastavit závažnost pravidla nebo kategorie, zapsanou jako NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = Závažnost, při níž nálezy způsobí selhání příkazu.
cli.subcommand.check.flag.limit.help = Nejvyšší počet hlášených nálezů; 0 hlásí všechny.
cli.subcommand.check.flag.explain.help = Vypsat referenci pravidel místo analýzy manifestu.
check.threshold_exceeded = Nálezy dosáhly prahu { $severity }: { $failing } z { $reported } hlášených.
check.threshold_exceeded.help = Opravte hlášené nálezy, upravte --rule nebo uvolněte --fail-on.
check.summary.counts = Výsledky analýzy — chyby: { $errors }, varování: { $warnings }, doporučení: { $advice }, potlačeno: { $suppressed }.
check.summary.clean = Žádné nálezy.
check.summary.truncated = { $shown ->
    [one] Zobrazen { $shown } nález; --limit vynechal dalších { $omitted }.
    [few] Zobrazeny { $shown } nálezy; --limit vynechal dalších { $omitted }.
   *[other] Zobrazeno { $shown } nálezů; --limit vynechal dalších { $omitted }.
}
check.rule.malformed = Selektor { $selector } není zapsán jako NAME=SEVERITY.
check.rule.unknown = Selektor uvádí { $name }, což není ani pravidlo, ani kategorie.
check.rule.severity = Selektor { $name } uvádí závažnost { $severity }; očekávána jedna z { $values }.
check.fail_on.invalid = Neznámý práh selhání { $value }; očekáván jeden z { $values }.
check.source_index = Nepodařilo se indexovat { $path } pro diagnostiku na řádku { $line }: { $reason }.
status.tool.check = Kontrola

# Hlášení automatického zjišťování konfigurace.
config.discovery.dangling_link = cíl symbolického odkazu chybí.
config.discovery.present_without_layer = záznam existuje, ale neposkytl žádnou konfigurační vrstvu.
config.discovery.inspection_failed = záznam nebylo možné prozkoumat.

# Rozlišení důvěryhodného shellu. Tokeny selektorů jsou malými písmeny psané diagnostické identifikátory; okolní próza se překládá a zástupné symboly obsahují fragmenty vykreslené programem, jejichž vnitřní slova zůstávají identifikátory.
shell_selection.unknown = Shell „{ $name }“ není ani vestavěný shell, ani shell deklarovaný operátorem.
shell_selection.unsupported = Vestavěný shell „{ $name }“ není na tomto hostiteli podporován.
shell_selection.unavailable = { $cause ->
    [search_path_unset] Důvěryhodná proměnná PATH není nastavena, takže shell „{ $name }“ nelze určit.
    [no_admissible] Žádná položka PATH není přípustný absolutní adresář, takže shell „{ $name }“ nelze určit. Přeskočené položky PATH: { $skipped }.
    [not_on_search_path] Spustitelný soubor „{ $executable }“ pro shell „{ $name }“ není v žádném přípustném adresáři PATH. Přeskočené položky PATH: { $skipped }. První nepoužitelná položka: { $first_unusable }.
    [system_location_directory] Důvěryhodné umístění Windows PowerShell pro shell „{ $name }“ není na tomto hostiteli dostupné.
    [system_location_missing] Důvěryhodný spustitelný soubor Windows PowerShell pro shell „{ $name }“ chybí v { $expected }.
    [system_location_not_regular] Důvěryhodná cesta Windows PowerShell pro shell „{ $name }“ není běžný soubor: { $expected }.
    [system_location_inspection] Důvěryhodnou cestu Windows PowerShell pro shell „{ $name }“ se nepodařilo zkontrolovat.
    [missing] Spustitelný soubor „{ $executable }“ pro shell „{ $name }“ neexistuje.
    [unusable] Spustitelný soubor „{ $executable }“ pro shell „{ $name }“ nelze spustit: { $reason }.
    [unsafe_name] Spustitelný soubor „{ $executable }“ pro shell „{ $name }“ není bezpečný název souboru Windows. Přeskočené položky PATH: { $skipped }.
   *[inspection] Kontrola spustitelného souboru pro shell „{ $name }“ selhala. Přeskočené položky PATH: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] Definice shellu na { $key } pojmenovává „{ $name }“, což je vestavěný shell.
    [duplicate] Definice shellu na { $key } pojmenovává „{ $name }“, který již deklaruje dřívější definice.
   *[spelling] Definice shellu na { $key } pojmenovává „{ $name }“, ale její spustitelný soubor není na tomto hostiteli platný zápis.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] Hodnota { $variable } není platné Unicode.
    [nul] Hodnota { $variable } obsahuje znak NUL.
   *[empty] Hodnota { $variable } je prázdná.
}
shell_selection.environment.entry = { $fault ->
    [blank] Položka { $index } z { $variable } je po odstranění mezer a tabulátorů prázdná.
   *[malformed] Položka { $index } z { $variable } není platná přípona.
}
shell_selection.help.registry = Vyberte vestavěný shell podporovaný na tomto hostiteli ({ $builtins }), nebo jej deklarujte pomocí konfiguračního klíče [[shells]].
shell_selection.help.install = Nainstalujte program, který shell pojmenovává, nebo v definici uveďte absolutní spustitelný soubor pomocí konfiguračního klíče [[shells]].
shell_selection.help.environment = Vypište položky { $variable }, číslované od nuly, pomocí: { $command }
