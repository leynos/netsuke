# משאבי לוקליזציה לשורת הפקודה של Netsuke.

runner.io.dyndep.retention = ‏לא ניתן להחיל את שמירת קובץ dyndep שנוצר מתחת ל־‏{ $path }.
runner.io.dyndep.alias = הנתיב dyndep שנוצר { $path } הוא קישור סמלי, צומת או שאינו תיקייה; החלף אותו בתיקייה אמיתית.
runner.io.dyndep.open = פתיחת תיקיית ה-dyndep שנוצרה { $path } נכשלה.
runner.io.phony.inspect = ‏לא ניתן היה לבדוק את מצב phony השמור ב־‏{ $path }.
runner.io.phony.reset = ‏לא ניתן היה לנקות את מצב phony השמור ב־‏{ $path }.
cli.about = ‏Netsuke מהדר מניפסטים של YAML + Jinja לתוכניות בנייה של Ninja.
cli.long_about = ‏Netsuke ממיר מניפסטים של YAML + Jinja לגרפים ברי‑שחזור של Ninja ומריץ את Ninja עם ברירות מחדל בטוחות.
cli.usage = { $usage }

# טקסט העזרה של האפשרויות הכלליות.
cli.flag.file.help = הנתיב לקובץ המניפסט של Netsuke שיש להשתמש בו.
cli.flag.directory.help = הרצה כאילו ההפעלה התרחשה בספרייה זו.
cli.flag.config.help = הנתיב לקובץ תצורה, תוך עקיפת החיפוש האוטומטי.
cli.flag.jobs.help = קביעת מספר משימות הבנייה המקבילות.
cli.flag.verbose.help = הפעלת רישום אבחון מפורט וסיכומי זמן בסיום.
cli.flag.locale.help = תג השפה של טקסטי שורת הפקודה (למשל: en-US, he).
cli.flag.fetch_allow_scheme.help = סכימות URL נוספות המותרות לעוזר fetch.
cli.flag.fetch_allow_host.help = שמות מארחים המותרים כאשר הדחייה כברירת מחדל פעילה.
cli.flag.fetch_block_host.help = שמות מארחים החסומים תמיד, גם אם הותרו במקום אחר.
cli.flag.fetch_default_deny.help = דחיית כל המארחים כברירת מחדל; התרת הרשימה המוצהרת בלבד.
cli.flag.trust_project_fetch_policy.help = לאפשר לתצורת הפרויקט להרחיב את ההרשאות של מדיניות fetch.

cli.flag.manifest_evaluation_fuel.help = ‏הגבלת הוראות MiniJinja לכל הערכה של מניפסט.
cli.flag.manifest_fuel.help = ‏הגבלת הוראות MiniJinja במניפסט אחד.
cli.flag.manifest_rendered_value_bytes.help = ‏הגבלת מספר הבתים שנכתבים לערך מניפסט אחד.
cli.flag.manifest_rendered_manifest_bytes.help = ‏הגבלת מספר הבתים הכולל שנכתב במניפסט אחד.
cli.flag.manifest_source_bytes.help = ‏הגבלת בתי המקור של תבניות ומאקרו הנצרכים לכל מניפסט.
cli.flag.manifest_foreach_cardinality.help = ‏הגבלת הערכים שמעובדים בהרחבת foreach אחת.
cli.flag.manifest_expanded_entries.help = ‏הגבלת היעדים והפעולות שמורחבים ממניפסט אחד.
cli.flag.manifest_expanded_bytes.help = ‏הגבלת הבתים הנשמרים על ידי רשומות ‎foreach מורחבות.
cli.flag.json.help = פלט JSON הניתן לקריאה במכונה.
cli.flag.no_input.help = לעולם לא לקרוא קלט אינטראקטיבי.
cli.flag.color.help = מדיניות הפלט הצבעוני (auto, always, never).
cli.flag.emoji.help = מדיניות האמוג׳י (auto, always, never).
cli.flag.progress.help = מדיניות הצגת ההתקדמות (auto, always, never).
cli.flag.accessibility.help = מדיניות הפלט הנגיש (auto, on, off).
cli.flag.default_targets.help = יעדי הבנייה המשמשים כברירת מחדל כאשר לא צוין יעד.

# תיאורי פקודות המשנה.
cli.subcommand.build.about = בניית היעדים המוגדרים במניפסט (ברירת מחדל).
cli.subcommand.build.long_about = בניית היעדים המבוקשים; אם לא צוין יעד, נעשה שימוש ביעדי ברירת המחדל של המניפסט.
cli.subcommand.clean.about = הסרת תוצרי הבנייה באמצעות Ninja.
cli.subcommand.clean.long_about = יצירת קובץ Ninja זמני ולאחר מכן הרצת `ninja -t clean`.
cli.subcommand.graph.about = פלט גרף התלויות של הבנייה. תבנית ברירת המחדל היא DOT.
cli.subcommand.graph.long_about = הטלת המניפסט המנותח של Netsuke לגרף בנייה קנוני וכתיבתו כ‑Graphviz DOT, או כדף HTML עצמאי עם `--html`. השתמשו ב‑`--output <קובץ>` לכתיבה לקובץ; `-` כותב לפלט התקני.
cli.subcommand.generate.about = יצירת מניפסט Ninja בלי להריץ את Ninja.
cli.subcommand.generate.long_about = כתיבת מניפסט Ninja שנוצר לפלט התקני או לקובץ שנבחר באמצעות `--output`.
cli.subcommand.help.about = הדפיסו את העזרה ברמה העליונה, או את העזרה עבור נושא בעל שם.
cli.subcommand.help.long_about = ללא נושא, זה תואם את `--help`. השתמשו ב-`help targets` כדי להדפיס את קטלוג היעדים והפעולות עבור הקובץ שנבחר.

# Help catalogue headings and markers.
cli.help.actions_heading = פעולות:
cli.help.targets_heading = יעדים:
cli.help.targets.about = הצגת רשימת היעדים והפעולות במניפסט שנבחר.
cli.help.targets.flag.edges.help = כלילת קשתות תלות ומתכונים גולמיים בפלט JSON.
cli.help.default_marker = ברירת מחדל
cli.help.conditional_marker = מותנה

# טקסט העזרה של אפשרויות פקודת המשנה build.
cli.subcommand.build.flag.targets.help = היעדים שיש לבנות (בהשמטה נעשה שימוש בברירות המחדל של המניפסט).

# טקסט העזרה של אפשרויות פקודת המשנה graph.
cli.subcommand.graph.flag.html.help = עיבוד הגרף כדף HTML עצמאי במקום כ‑DOT.
cli.subcommand.graph.flag.output.help = כתיבת תוצר הגרף לקובץ; לפלט התקני השתמשו ב‑`-`.

# טקסט העזרה של אפשרויות פקודת המשנה generate.
cli.subcommand.generate.flag.output.help = כתיבת מניפסט Ninja שנוצר לקובץ במקום לפלט התקני.

# שגיאות אימות בשורת הפקודה.
cli.validation.jobs.invalid_number = ‏{ $value } אינו מספר תקין.
cli.validation.jobs.out_of_range = מספר המשימות חייב להיות בין { $min } ל‑{ $max }.
cli.validation.scheme.empty = הסכימה אינה יכולה להיות ריקה.
cli.validation.scheme.invalid_start = הסכימה „{ $scheme }” חייבת להתחיל באות ASCII.
cli.validation.scheme.invalid = סכימה לא תקינה: „{ $scheme }”.
cli.validation.locale.empty = תג השפה אינו יכול להיות ריק.
cli.validation.locale.invalid = תג שפה לא תקין: „{ $locale }”.
cli.validation.color.invalid = מדיניות צבע לא תקינה: „{ $value }”. ערכים תקפים: auto, always, never.
cli.validation.emoji.invalid = מדיניות אמוג׳י לא תקינה: „{ $value }”. ערכים תקפים: auto, always, never.
cli.validation.progress.invalid = מדיניות התקדמות לא תקינה: „{ $value }”. ערכים תקפים: auto, always, never.
cli.validation.accessibility.invalid = מדיניות נגישות לא תקינה: „{ $value }”. ערכים תקפים: auto, on, off.
cli.validation.config.expected_object = ערכי שורת הפקודה היו אמורים לעבור סריאליזציה לאובייקט, אך התקבל { $value }.

# הודעות השגיאה של Clap.
clap-error-missing-argument = חסר ארגומנט נדרש: { $argument }
clap-error-missing-subcommand = חסרה פקודת משנה. האפשרויות הזמינות: { $valid_subcommands }
clap-error-unknown-argument = ארגומנט לא מוכר: { $argument }
clap-error-invalid-value = ערך לא תקין עבור { $argument }: { $value }
clap-error-too-many-values = ערך לא צפוי עבור { $argument }: { $value }
clap-error-invalid-subcommand = פקודת משנה לא מוכרת: { $subcommand }
# הערה: הניסוח של value-validation שונה מזה של invalid-value כדי להבחין בין
# כשלים של מאמתים מותאמים (ErrorKind::ValueValidation) לבין אי‑התאמת טיפוסים
# (ErrorKind::InvalidValue).
clap-error-value-validation = האימות של { $argument } נכשל: { $value }
clap-error-invalid-utf8 = זוהה UTF-8 לא תקין בארגומנט אחד או יותר.

# שגיאות והקשר בזמן ריצה.
runner.manifest.not_found = המניפסט „{ $manifest_name }” לא נמצא ב‑{ $directory }.
runner.manifest.not_found.help = ודאו שהמניפסט קיים או ציינו `--file` עם הנתיב הנכון.
runner.manifest.path_missing_name = לנתיב המניפסט „{ $path }” אין שם קובץ.
cli.file.non_utf8 = נתיב המניפסט „{ $path }” אינו UTF-8 תקין.
runner.manifest.directory_label = הספרייה `{ $directory }`
runner.manifest.current_directory_label = הספרייה הנוכחית
runner.manifest.default_not_declared = ברירת המחדל של המניפסט '{ $default }' אינה מציינת פעולה או יעד מוצהרים.
runner.context.network_policy = לא ניתן היה לבנות את מדיניות הרשת.
runner.context.load_manifest = לא ניתן היה לטעון את המניפסט מ‑{ $path }.
runner.context.build_graph = לא ניתן היה לבנות גרף מהמניפסט.
runner.context.generate_ninja = לא ניתן היה ליצור את מניפסט Ninja.
runner.context.render_graph = לא ניתן היה לעבד את תוצר הגרף.
runner.help.targets_edges_require_json = האפשרות --edges מחייבת --json ברמה העליונה.
runner.ninja.spawn_failed = לא ניתן היה להפעיל את תוכנית Ninja `{ $program }`.
runner.ninja.spawn_failed.help = התקינו את Ninja וודאו שניתן להפעיל את `{ $program }`, או הגדירו את NETSUKE_NINJA לנתיב של קובץ Ninja בר-הפעלה.
runner.ninja.build_failed = ‏Ninja דיווח על כשל בנייה { $status }.
runner.ninja.tool_failed = כלי Ninja `{ $tool }` דיווח על כשל { $status }.

runner.io.create_temp_file = לא ניתן היה ליצור את קובץ Ninja הזמני.
runner.io.write_temp_ninja = לא ניתן היה לכתוב לקובץ Ninja הזמני.
runner.io.flush_temp_ninja = לא ניתן היה לרוקן את החוצץ של קובץ Ninja הזמני.
runner.io.sync_temp_ninja = לא ניתן היה לסנכרן את קובץ Ninja הזמני.
runner.io.create_parent_dir = לא ניתן היה ליצור את ספריית האב { $path }.
runner.io.create_ninja_file = לא ניתן היה ליצור את קובץ Ninja ב‑{ $path }.
runner.io.write_ninja_file = לא ניתן היה לכתוב לקובץ Ninja ב‑{ $path }.
runner.io.flush_ninja_file = לא ניתן היה לרוקן את החוצץ של קובץ Ninja ב‑{ $path }.
runner.io.sync_ninja_file = לא ניתן היה לסנכרן את קובץ Ninja ב‑{ $path }.
runner.io.open_ambient_dir = לא ניתן היה לפתוח את הספרייה הסובבת.
cli.directory.non_utf8 = ‏נתיב ספריית העבודה אינו UTF-8 חוקי. ({ $path })
runner.io.no_existing_ancestor = אין ספריית אב קיימת עבור { $path }.
runner.io.derive_relative_path = לא ניתן היה לגזור את נתיב Ninja היחסי.
runner.io.non_utf8_path = נתיבים שאינם UTF-8 אינם נתמכים (נתיב: { $path }).
runner.io.write_stdout = לא ניתן היה לכתוב את מניפסט Ninja לפלט התקני.
runner.io.flush_stdout = לא ניתן היה לרוקן את החוצץ של הפלט התקני.
runner.io.dyndep.create_dir = ‏לא ניתן ליצור את תיקיית dyndep ‏{ $path }.
runner.io.dyndep.read = ‏לא ניתן לקרוא את קובץ dyndep שנוצר ב־‏{ $path }.
runner.io.dyndep.write = ‏לא ניתן לכתוב את קובץ dyndep שנוצר ב־‏{ $path }.
runner.io.dyndep.rename = ‏לא ניתן להשלים את קובץ dyndep שנוצר ב־‏{ $path }.
runner.io.dyndep.corrupt = ‏קובץ dyndep שנוצר ב־‏{ $path } אינו תואם לתוכן הצפוי; הסירו קובץ זה בלבד ונסו שוב.
runner.io.dyndep.temp_collisions = ‏לא ניתן ליצור קובץ dyndep זמני וייחודי עבור ‏{ $path } לאחר התנגשויות שמות חוזרות.
runner.io.dyndep.too_large = ‏קובץ dyndep שנוצר ב־‏{ $path } חורג ממגבלת האימות של ‏{ $limit } בתים.

# אבחון המניפסט.
manifest.parse = ניתוח המניפסט נכשל.
manifest.schema_version.missing = ‏ [netsuke::manifest::schema_version] המניפסט חייב להצהיר על 'netsuke_version'.
manifest.schema_version.invalid = ‏ [netsuke::manifest::schema_version] 'netsuke_version' חייבת להיות גרסת הפצה סמנטית בתבנית MAJOR.MINOR.0.
manifest.schema_version.unsupported = ‏ [netsuke::manifest::schema_version] { $name } מצהיר על סכמת מניפסט { $declared }, אך Netsuke תומכת בסכמה { $supported }.
manifest.schema_version.help = יש להצהיר על גרסת הסכמה נתמכת מדויקת בתבנית MAJOR.MINOR.0, ללא מטא-נתונים של קדם-הפצה או בנייה.
manifest.structure_error = שגיאת מבנה במניפסט ב‑{ $name }: { $details }
manifest.yaml.parse = שגיאת ניתוח YAML בשורה { $line }, בעמודה { $column }: { $details }
manifest.yaml.label = ‏YAML לא תקין
manifest.yaml.hint.tabs = ‏YAML אינו מתיר תווי טאב; השתמשו ברווחים להזחה.
manifest.yaml.hint.list_item = פריטי רשימה ב‑YAML חייבים להתחיל ב‑„-” ולהיות מוזחים כראוי.
manifest.yaml.hint.expected_colon = זה נראה כמו רשומת מיפוי; חסר „:” אחרי המפתח.
manifest.yaml.hint.mapping_values = מיפויים ב‑YAML דורשים ערך אחרי „:” (או בלוק מקונן).
manifest.yaml.hint.invalid_token = אסימון ה‑YAML אינו תקין או אינו צפוי.
manifest.yaml.hint.escape = בצעו מילוט ללוכסנים אחוריים או הסירו רצפי מילוט לא תקינים.
manifest.env.missing = משתנה סביבה נדרש אינו מוגדר.
manifest.env.invalid_utf8 = משתנה סביבה מכיל UTF-8 לא תקין.
manifest.env.blocked = הגישה למשתנה סביבה חסומה.
manifest.env.args_error = ‏[netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = הערך default של env חייב להיות מחרוזת, התקבל { $kind }.
manifest.vars.not_object = השדה `vars` של המניפסט חייב להיות מיפוי או אובייקט.
manifest.vars.reserved_name = מפתח `vars` בשם '{ $name }' במניפסט שמור לפונקציית עזר מובנית של תבניות; שנה את שם המשתנה.
manifest.overlay.name_collision = ‏[netsuke::manifest::overlay::collision] שכבת-העל של התבנית '{ $name }' מתנגשת עם מרחב השמות { $kind }; שנה את שם שכבת-העל.
manifest.read_failed = לא ניתן היה לקרוא את המניפסט מ‑{ $path }.
manifest.resolve_workspace_root = לא ניתן היה לקבוע את שורש סביבת העבודה.
manifest.workspace_non_utf8 = נתיב השורש של סביבת העבודה „{ $path }” אינו UTF-8 תקין.
manifest.path_non_utf8 = הנתיב של המניפסט „{ $manifest }” אינו UTF-8 תקין: { $path }.
manifest.path_missing_name = לנתיב המניפסט „{ $path }” אין שם קובץ.
manifest.open_workspace_failed = לא ניתן היה לפתוח את סביבת העבודה { $workspace } עבור המניפסט { $manifest }.
manifest.foreach.not_iterable = הביטוי `foreach` אינו ניתן למעבר.
manifest.foreach.serialise_item = לא ניתן היה לבצע סריאליזציה לפריט של `foreach`.
manifest.when.empty = הביטוי `when` אינו יכול להיות ריק.
manifest.when.eval_error = לא ניתן היה להעריך את הביטוי `when` „{ $expr }”.
manifest.when.template_error = לא ניתן היה לעבד את התבנית `when` „{ $expr }”.
manifest.target.vars_not_object = השדה `vars` של היעד חייב להיות אובייקט, אך התקבל { $value }.
manifest.vars.entry_not_object = רשומת `vars` של המניפסט חייבת להיות אובייקט.
manifest.field_not_string = השדה „{ $field }” חייב להיות מחרוזת.
manifest.expression.parse_error = לא ניתן היה לנתח את הביטוי { $name }.
manifest.expression.eval_error = לא ניתן היה להעריך את הביטוי { $name }.

# אבחון המאקרו של המניפסט.
manifest.macro.signature_missing_identifier = בחתימת המאקרו חסר מזהה.
manifest.macro.signature_missing_params = בחתימת המאקרו חסרים פרמטרים.
manifest.macro.compile_failed = לא ניתן היה להדר את המאקרו { $name }.
manifest.macro.sequence_invalid = יש להגדיר מאקרו כמיפוי משמות לתבניות.
manifest.macro.register_failed = לא ניתן היה לרשום את המאקרו של המניפסט.
manifest.macro.not_initialised = סביבת המאקרו אינה מאותחלת.
manifest.macro.caller_invalid = הקורא למאקרו חייב להיות מחרוזת.
manifest.macro.template_load_failed = לא ניתן היה לטעון את תבנית המאקרו.
manifest.macro.init_failed = לא ניתן היה לאתחל את סביבת המאקרו.
manifest.macro.missing = המאקרו { $name } חסר.
manifest.macro.call_block_order_hint = בלוק קריאה הגיע למצב הנפילה הגלובלי של המאקרו. יש להעביר מאקרו נקרא שהוגדר מאוחר יותר לפני המאקרו הקורא. אין באפשרות שינוי הסדר לתקן בלוק קריאה שמגיע מביטוי `when`; יש להימנע ממנו בנתיב זה.

# שגיאות תבניות glob במניפסט.
manifest.glob.unmatched_brace = תבנית glob לא תקינה „{ $pattern }”: התו „{ $character }” בלא זוג במיקום { $position }.
manifest.glob.invalid_pattern = תבנית glob לא תקינה „{ $pattern }”: { $detail }.
manifest.glob.unknown_pattern_error = שגיאת תבנית לא ידועה.
manifest.glob.io_failed = ‏glob נכשל עבור „{ $pattern }”: { $detail }.
manifest.glob.unknown_io_error = שגיאת קלט/פלט לא ידועה.
manifest.command_list_empty = השדה „command” אינו יכול להיות ריק: יש לספק מחרוזת פקודה או רשימה שאינה ריקה.
manifest.command_isolation_recipe = השדה ‘command_isolation’ מחייב מתכון עם רשימת פקודות.
manifest.command_isolation_scalar = ‏‘command_isolation: isolated’ מחייב רשימת פקודות.
manifest.console_dependency_only = רשומות שמציינות תלויות בלבד אינן יכולות לבחור במאגר המסוף.

# שגיאות הייצוג הביניימי.
ir.rule_not_found = הכלל „{ $rule }” שאליו מפנה היעד „{ $target }” לא נמצא.
ir.multiple_rules = היעד „{ $target }” חייב להפנות לכלל אחד בלבד, אך התקבל { $rules }.
ir.multiple_rules_truncated = ‏היעד „{ $target }” חייב להפנות לכלל אחד בלבד, אך התקבל { $rules } ועוד { $omitted ->
    [one] ‏{ $omitted } שם נוסף.
    [two] ‏{ $omitted } שמות נוספים.
    [many] ‏{ $omitted } שמות נוספים.
   *[other] ‏{ $omitted } שמות נוספים.
}
ir.empty_rule = היעד „{ $target }” חייב להפנות לכלל.
ir.duplicate_outputs = זוהו פלטים כפולים: { $outputs }.
ir.circular_dependency = זוהתה תלות מעגלית: { $cycle }.
ir.action_serialisation = לא ניתן היה לבצע סריאליזציה לפעולה: { $details }.
ir.invalid_command = שיבוץ לא תקין בפקודה: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = סמן מתכון בתוך אזור מוגן של המעטפת
ir.invalid_command_reason.marker_in_here_string = סמן מתכון בתוך מחרוזת ⁦here-string⁩ של ⁦PowerShell⁩
ir.invalid_command_reason.marker_in_raw_argument = סמן מתכון בתוך ארגומנטים גולמיים של פקודה מקורית של המערכת
ir.invalid_command_reason.escape_before_marker = רצף מילוט לפני סמן מתכון
ir.invalid_command_reason.unsupported_marker_position = סמן מתכון במיקום לא נתמך בטקסט המקור
ir.invalid_command_reason.unmatched_backtick = גרש הפוך ללא זוג
ir.invalid_command_reason.unparseable_command = תחביר מעטפת שלא ניתן לנתח
ir.invalid_command_reason.ambiguous_ansi_c_quote = מחרוזת מצוטטת בסגנון ⁦ANSI-C⁩ המכילה רצף מילוט
ir.heredoc_delimiter_reason.missing_delimiter = תחביר מפריד ⁦heredoc⁩ לא נתמך: מפריד חסר
ir.heredoc_delimiter_reason.unclosed_quote = תחביר מפריד ⁦heredoc⁩ לא נתמך: מירכאות שלא נסגרו
ir.heredoc_delimiter_reason.trailing_backslash = תחביר מפריד ⁦heredoc⁩ לא נתמך: לוכסן הפוך בסוף
ir.heredoc_delimiter_reason.line_continuation = תחביר מפריד ⁦heredoc⁩ לא נתמך: המשך שורה
ir.heredoc_delimiter_reason.unsupported_expansion = תחביר מפריד ⁦heredoc⁩ לא נתמך: הרחבה
ir.heredoc_delimiter_reason.unsupported_command_substitution = תחביר מפריד ⁦heredoc⁩ לא נתמך: החלפת פקודה
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = תחביר מפריד ⁦heredoc⁩ לא נתמך: מפריד לאחר רינדור
ir.heredoc_boundary_reason.foreign_frame = גבול ⁦heredoc⁩ לא נתמך: ההכרזה ושורת הפקודה משתרעות על אזורים שונים
ir.heredoc_boundary_reason.backtick_newline = גבול ⁦heredoc⁩ לא נתמך: שורה חדשה בהחלפת פקודה
ir.heredoc_boundary_reason.arithmetic_newline = גבול ⁦heredoc⁩ לא נתמך: שורה חדשה בהרחבה חשבונית
ir.heredoc_boundary_reason.parameter_expansion_newline = גבול ⁦heredoc⁩ לא נתמך: שורה חדשה בהרחבת פרמטר
ir.unplaced_case = החלפת פקודה שאינה נתמכת: 'case' מחוץ למיקום פקודה מזוהה (כתבו אותו ראשון בהחלפה, אחרי מפריד או בתחילת קבוצת סוגרים מסולסלים).
ir.ambiguous_substitution_boundary = גבול החלפת פקודה דו-משמעי בתו { $position }; הפרידו את סוגר הסגירה של ההחלפה מתו ה-'#' הבא.
ir.unfinished_power_shell_region = הרשומה { $entry } ברשימת הפקודות של PowerShell מסתיימת בתוך { $region }; סגרו את האזור או מזגו את הרשומה עם הבאה.
ir.recipe_expansion_budget_exceeded = ‏חריגת הרחבת המתכון מתקציב הבתים של המניפסט בגבול { $limit }.

# שגיאות ביצירת קובצי Ninja.
ninja_gen.missing_action = הפעולה „{ $id }” שאליה מפנה קשת בנייה חסרה.
ninja_gen.invalid_action_id = מזהה הפעולה '{ $id }' אינו שם כלל Ninja חוקי; מזהים חייבים להיות לא ריקים ולהשתמש רק באותיות ASCII, ספרות ו-'_', '.' ו-'-'.
ninja_gen.reserved_action_id = מזהה הפעולה '{ $id }' משמש שם לכלל המובנה של Ninja; יש לבחור מפתח פעולה אחר.
ninja_gen.console_dependency_only = ‏קשת הבנייה „{ $output }” אינה יכולה לבחור במאגר המסוף, כי הפעולה שלה כוללת תלויות בלבד.
ninja_gen.console_pool_conflict = ‏קשת הבנייה „{ $output }” בוחרת במאגר המסוף, אך הפעולה שלה מבקשת את המאגר המותאם אישית „{ $pool }”.
ninja_gen.format = לא ניתן היה לעצב את פלט מניפסט Ninja.
ninja_gen.dyndep_files_required = ‏בנייה זו דורשת חבילת Ninja שנוצרה; השתמשו ב־`netsuke build`, ב־`netsuke clean` או ב־`netsuke generate` כדי ליצור את קובצי dyndep.
ninja_gen.reserved_output_path = ‏הנתיב '{ $path }' שמור למצב ה-Build שנוצר על ידי Netsuke.
ninja_gen.unsupported_path_character = ‏הנתיב '{ $path }' מכיל את תו הנתיב הלא נתמך של Ninja, '{ $character }'.
ninja_gen.progress.inline = ‏בונה { $name }
ninja_gen.progress.command_list = { $count ->
    [one] ‏בונה { $name } ({ $count } פקודה)
    [two] ‏בונה { $name } ({ $count } פקודות)
    [many] ‏בונה { $name } ({ $count } פקודות)
   *[other] ‏בונה { $name } ({ $count } פקודות)
}

# אימות תבניות מארח.
host_pattern.empty = תבנית המארח אינה יכולה להיות ריקה.
host_pattern.contains_scheme = תבנית המארח „{ $pattern }” אינה יכולה לכלול סכימת URL.
host_pattern.contains_slash = תבנית המארח „{ $pattern }” אינה יכולה לכלול „/”.
host_pattern.missing_suffix = תבנית המארח „{ $pattern }” חייבת לכלול סיומת אחרי „*.”.
host_pattern.empty_label = תבנית המארח „{ $pattern }” מכילה תווית ריקה.
host_pattern.invalid_chars = תבנית המארח „{ $pattern }” מכילה תווים לא תקינים.
host_pattern.invalid_label_edge = תוויות של תבנית המארח „{ $pattern }” אינן יכולות להתחיל או להסתיים ב‑„-”.
host_pattern.label_too_long = תבנית המארח „{ $pattern }” מכילה תווית ארוכה מ‑63 תווים.
host_pattern.too_long = תבנית המארח „{ $pattern }” חורגת ממגבלת 255 התווים.

# מדיניות הרשת.
network_policy.scheme.empty = הסכימה אינה יכולה להיות ריקה.
network_policy.scheme.invalid = הסכימה „{ $scheme }” מכילה תווים לא תקינים.
network_policy.allowlist.empty = רשימת המארחים המותרים אינה יכולה להיות ריקה.
network_policy.scheme.not_allowed = הסכימה „{ $scheme }” אינה מותרת.
network_policy.missing_host = בכתובת ה‑URL חסר מארח.
network_policy.host.blocked = המארח „{ $host }” חסום על ידי המדיניות.
network_policy.host.not_allowlisted = המארח „{ $host }” אינו ברשימת המותרים.

# תצורת הספרייה התקנית.
stdlib.config.default_fetch_cache_invalid = נתיב ברירת המחדל של מטמון fetch חייב להיות יחסי.
stdlib.config.default_which_cache_invalid = קיבולת ברירת המחדל של מטמון which חייבת להיות חיובית.
stdlib.config.workspace_root_absolute = נתיב השורש של סביבת העבודה חייב להיות מוחלט.
stdlib.config.file_read_limit_positive = מגבלת קריאת הקבצים חייבת להיות חיובית.
stdlib.config.fetch_response_limit_positive = מגבלת התגובה של fetch חייבת להיות חיובית.
stdlib.config.command_output_limit_positive = מגבלת לכידת פלט הפקודות חייבת להיות חיובית.
stdlib.config.command_stream_limit_positive = מגבלת הזרימה של הפקודות חייבת להיות חיובית.
stdlib.config.which_cache_capacity_positive = קיבולת מטמון which חייבת להיות חיובית.
stdlib.config.skip_dir_empty = רשומות הספריות המדולגות אינן יכולות להיות ריקות.
stdlib.config.skip_dir_navigation = רשומות הספריות המדולגות אינן יכולות להכיל „..”.
stdlib.config.skip_dir_separator = רשומות הספריות המדולגות אינן יכולות להכיל מפרידי נתיב.
stdlib.config.fetch_cache_empty = נתיב מטמון fetch אינו יכול להיות ריק.
stdlib.config.fetch_cache_not_relative = נתיב מטמון fetch חייב להיות יחסי, אך התקבל { $path }.
stdlib.config.fetch_cache_escapes = נתיב מטמון fetch אינו יכול לצאת מסביבת העבודה: { $path }.
stdlib.config.open_workspace_root = לא ניתן היה לפתוח את הספרייה הנוכחית כשורש סביבת העבודה של stdlib.
stdlib.config.resolve_cwd = לא ניתן היה לקבוע את הספרייה הנוכחית כשורש סביבת העבודה של stdlib.
stdlib.config.cwd_non_utf8 = הספרייה הנוכחית מכילה חלקים שאינם UTF-8: { $path }.

# אבחון העוזר fetch.
stdlib.fetch.url_invalid = כתובת URL לא תקינה „{ $url }”: { $details }.
stdlib.fetch.disallowed = כתובת ה‑URL „{ $url }” אינה מותרת: { $details }.
stdlib.fetch.failed = לא ניתן היה להביא את „{ $url }”: { $details }.
stdlib.fetch.redirect_loop = זוהתה לולאת הפניות בעת הבאת „{ $url }”.
stdlib.fetch.redirect_limit_exceeded = חריגה ממגבלת { $limit } ההפניות בעת הבאת „{ $url }”.
stdlib.fetch.redirect_location_invalid = כתובת ההפניה „{ $location }” מ־„{ $url }” אינה תקינה: { $details }.
stdlib.fetch.redirect_disallowed = כתובת ה־URL להפניה „{ $url }” אינה מותרת: { $details }.
stdlib.fetch.redirect_location_missing = תגובת ההפניה מ־„{ $url }” לא כללה כותרת Location.
stdlib.fetch.cache_read_failed = לא ניתן היה לקרוא את רשומת המטמון „{ $name }”: { $details }.
stdlib.fetch.cache_open_failed = לא ניתן היה לפתוח את רשומת המטמון „{ $name }”: { $details }.
stdlib.fetch.response_read_failed = לא ניתן היה לקרוא את התגובה מ‑„{ $url }”: { $details }.
stdlib.fetch.response_buffer_overflow = גלישת חוצץ בעת קריאת „{ $url }”.
stdlib.fetch.cache_write_failed = לא ניתן היה לכתוב את המטמון עבור „{ $url }”: { $details }.
stdlib.fetch.response_limit_exceeded = התגובה מ‑„{ $url }” חרגה ממגבלת { $limit } בתים.
stdlib.fetch.cache_limit_exceeded = התגובה שבמטמון „{ $name }” חרגה ממגבלת { $limit } בתים.
stdlib.fetch.io_failed = הפעולה „{ $action }” נכשלה עבור { $path }: { $details }.
stdlib.fetch.action.sync_cache = סנכרון מטמון fetch
stdlib.fetch.action.create_cache_dir = יצירת ספריית מטמון fetch
stdlib.fetch.action.open_cache_dir = פתיחת ספריית מטמון fetch
stdlib.fetch.action.stat_cache = קריאת נתוני רשומת מטמון fetch
stdlib.fetch.action.open_cache_entry = פתיחת רשומת מטמון fetch

# אבחון עוזר הפקודות.
stdlib.command.location = הפקודה „{ $command }” בתבנית „{ $template }”
stdlib.command.spawn_failed = לא ניתן היה להפעיל את { $location }: { $details }.
stdlib.command.io_failed = ‏{ $location } נכשל: { $details }.
stdlib.command.closed_input_early = הקלט נסגר לפני שהכתיבה אל הפקודה הושלמה.
stdlib.command.broken_pipe = הצינור נשבר בעת הרצת { $location }: { $details }.
stdlib.command.terminated_by_signal = ‏{ $location } הופסק על ידי אות.
stdlib.command.exited_with_status = ‏{ $location } הסתיים במצב { $status }.
stdlib.command.output_limit_exceeded = ‏{ $location } חרג ממגבלת { $mode } של { $limit } בתים עבור { $stream }.
stdlib.command.timeout = ‏{ $location } חרג ממגבלת הזמן של { $seconds } שניות.
stdlib.command.exit_status_suffix = ‏(מצב יציאה { $status })
stdlib.command.signal_suffix = ‏(הופסק על ידי אות)
stdlib.command.shell.empty = פקודת המעטפת אינה יכולה להיות ריקה.
stdlib.command.grep.empty_pattern = תבנית grep אינה יכולה להיות ריקה.
stdlib.command.grep.flags_not_string = דגלי grep חייבים להיות מחרוזות.
stdlib.command.quote.invalid = לא ניתן היה למקם את { $arg } בין מרכאות: { $details }.
stdlib.command.quote.line_break = ארגומנטים המכילים החזרת גרר או מעבר שורה אינם ניתנים למיקום בטוח בין מרכאות.
stdlib.command.input_undefined = ערך הקלט אינו מוגדר.
stdlib.command.tempfile.root_required = יצירת קובצי פקודה זמניים מחייבת את שורש סביבת העבודה.
stdlib.command.tempfile.create_failed = לא ניתן היה ליצור את קובץ הפקודה הזמני: { $details }.
stdlib.command.options.invalid_utf8 = מפתח אפשרות של פקודה חייב להיות UTF-8 תקין.
stdlib.command.option.mode_not_string = מצב הפלט חייב להיות מחרוזת.
stdlib.command.options.invalid_type = אפשרויות הפקודה חייבות להיות אובייקט.
stdlib.command.output.mode_unsupported = מצב פלט שאינו נתמך: „{ $mode }”.
stdlib.command.output.mode.capture = לכידה
stdlib.command.output.mode.streaming = הזרמה
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = ‏[netsuke::jinja::test_mode::unavailable] { $operation } אינו זמין תחת `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = ‏[netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = ‏[netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = ‏shell_quote ציפה למחרוזת אך קיבל { $kind }.
stdlib.shell.quote.control_character = לא ניתן להקיף במרכאות ערך המכיל בייט אפס, החזרת גרר או מעבר שורה.
stdlib.shell.dialect_invalid = דיאלקט מעטפת לא מוכר { $dialect }; צפוי אחד מבין { $accepted }.
stdlib.shell.dialect_not_string = האפשרות dialect של shell חייבת להיות מחרוזת, התקבל { $kind }.
stdlib.shell.join.not_sequence = ‏shell_join ציפה לרצף אך קיבל { $kind }.
stdlib.shell.join.item_not_string = הפריט { $index } ב-shell_join הוא { $kind }, לא מחרוזת.
stdlib.shell.join.limit = ‏[netsuke::jinja::shell::join_limit] shell_join יחרג ממגבלת { $limit } הבתים של פלט מקודד בפריט { $index }. קצרו את הרצף המאוחד.
stdlib.shell.positional_option = ‏{ $filter } מקבל את אפשרויותיו כמילת מפתח; כתבו { $example }.

# אבחון עוזר הנתיבים.
stdlib.path.io.failed = הפעולה „{ $action }” נכשלה עבור { $path } ({ $label }).
stdlib.path.io.failed_with_detail = הפעולה „{ $action }” נכשלה עבור { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = הפעולה „{ $action }” נכשלה עבור { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = לא נמצא
stdlib.path.io.permission_denied = ההרשאה נדחתה
stdlib.path.io.already_exists = כבר קיים
stdlib.path.io.invalid_input = קלט לא תקין
stdlib.path.io.invalid_data = נתונים לא תקינים
stdlib.path.io.timed_out = תם הזמן
stdlib.path.io.interrupted = הופסק
stdlib.path.io.would_block = היה גורם לחסימה
stdlib.path.io.write_zero = נכתבו אפס בתים
stdlib.path.io.unexpected_eof = סוף קובץ בלתי צפוי
stdlib.path.io.broken_pipe = צינור שבור
stdlib.path.io.connection_refused = החיבור נדחה
stdlib.path.io.connection_reset = החיבור אופס
stdlib.path.io.connection_aborted = החיבור בוטל
stdlib.path.io.not_connected = אין חיבור
stdlib.path.io.addr_in_use = הכתובת בשימוש
stdlib.path.io.addr_not_available = הכתובת אינה זמינה
stdlib.path.io.out_of_memory = אין די זיכרון
stdlib.path.io.unsupported = אינו נתמך
stdlib.path.io.file_too_large = הקובץ גדול מדי
stdlib.path.io.resource_busy = המשאב תפוס
stdlib.path.io.executable_busy = קובץ ההרצה תפוס
stdlib.path.io.deadlock = קיפאון
stdlib.path.io.crosses_devices = חוצה התקנים
stdlib.path.io.too_many_links = יותר מדי קישורים
stdlib.path.io.invalid_filename = שם קובץ לא תקין
stdlib.path.io.arg_list_too_long = רשימת הארגומנטים ארוכה מדי
stdlib.path.io.stale_handle = ידית קובץ רשת מיושנת
stdlib.path.io.storage_full = שטח האחסון מלא
stdlib.path.io.not_seekable = אינו ניתן למיקום
stdlib.path.io.network_down = הרשת מושבתת
stdlib.path.io.network_unreachable = הרשת אינה נגישה
stdlib.path.io.host_unreachable = המארח אינו נגיש
stdlib.path.io.other = שגיאת קלט/פלט
stdlib.path.action.canonicalize = קנוניזציה
stdlib.path.action.open_directory = פתיחת ספרייה
stdlib.path.action.stat = קריאת נתונים
stdlib.path.action.read = קריאה
stdlib.path.action.open_file = פתיחת קובץ
stdlib.path.with_suffix.empty_separator = ‏with_suffix מחייב מפריד שאינו ריק.
stdlib.path.relative_to.mismatch = ‏{ $path } אינו יחסי אל { $root }.
stdlib.path.expanduser.unsupported = הרחבת ~ עבור משתמש מסוים אינה נתמכת.
stdlib.path.expanduser.no_home = לא ניתן להרחיב את ~: לא הוגדר אף משתנה סביבה לספריית הבית.
stdlib.path.contents.file_too_large = הקובץ '{ $path }' חרג ממגבלת הקריאה של { $limit } בייטים.
stdlib.path.contents.not_regular_file = הקובץ '{ $path }' אינו קובץ רגיל.
stdlib.path.contents.outside_workspace = הקובץ '{ $path }' נמצא מחוץ לסביבת העבודה; מסנני קריאת קבצים קוראים רק בתוך שורש סביבת העבודה המוגדר.
stdlib.path.contents.unsupported_encoding = קידוד שאינו נתמך: „{ $encoding }”.
stdlib.path.contents.utf8_decoder_stalled = לא ניתן היה לפענח את „{ $path }” כ-UTF-8: המפענח נתקע.
stdlib.path.hash.unsupported_algorithm = אלגוריתם גיבוב שאינו נתמך: „{ $algorithm }”.
stdlib.path.hash.unsupported_algorithm_legacy = אלגוריתם גיבוב שאינו נתמך: „{ $algorithm }” (הפעילו את התכונה „{ $feature }”).

# אבחון עוזרי האוספים.
stdlib.collections.flatten.expected_sequence = ‏flatten ציפה לפריטים של סדרה אך מצא { $kind }.
stdlib.collections.flatten.depth_limit = ‏flatten חרג ממגבלת עומק הקינון של { $limit }.
stdlib.collections.flatten.item_limit = ‏flatten חרג ממגבלת { $limit } הפריטים הנשמרים.
stdlib.collections.flatten.visit_limit = ‏flatten חרג ממגבלת המעבר של { $limit } פריטים.
stdlib.collections.compact.not_sequence = ‏compact ציפה לסדרה אך מצא { $kind }.
stdlib.collections.group_by.empty_attribute = ‏group_by מחייב תכונה שאינה ריקה.
stdlib.collections.group_by.unresolved = ‏group_by לא הצליח לאתר את „{ $attr }” בפריט מסוג { $kind }.
stdlib.collections.key.invalid_value = ‏{ $filter } דחה ערך שהמנוע סימן כלא חוקי.
stdlib.collections.key.occurrence_limit = ‏{ $filter } דחה מפתח מכיוון שמכסת הגיבוב המבני של { $limit } מופעי ערך נוצלה.
stdlib.collections.key.depth_limit = ‏{ $filter } דחה מפתח המקונן לעומק גדול מ-{ $limit } רמות.
stdlib.collections.key.byte_limit = ‏{ $filter } דחה מפתח מכיוון שמכסת הגיבוב המבני של { $limit } בתים נוצלה.

# אבחון עוזרי הזמן.
stdlib.time.offset.invalid = ההיסט של now „{ $offset }” אינו תקין: נדרש „+HH:MM[:SS]” או „Z”.
stdlib.time.timedelta.overflow = גלישה ב‑timedelta בעת הוספת { $component }.
stdlib.time.label.weeks = שבועות
stdlib.time.label.days = ימים
stdlib.time.label.hours = שעות
stdlib.time.label.minutes = דקות
stdlib.time.label.seconds = שניות
stdlib.time.label.milliseconds = אלפיות שנייה
stdlib.time.label.microseconds = מיליוניות שנייה
stdlib.time.label.nanoseconds = מיליארדיות שנייה

# אבחון העוזר which.
stdlib.which.not_found = ‏[netsuke::jinja::which::not_found] הפקודה „{ $command }” לא נמצאה לאחר בדיקת { $count } רשומות ב‑PATH. תצוגה מקדימה: { $preview }
stdlib.which.not_found.hint.cwd_auto = ‏מצב auto מחפש רק בספריות המצוינות במפורש ב־PATH.
stdlib.which.not_found.hint.cwd_always = ‏מצב always מחפש תחילה בספרייה הנוכחית ולאחר מכן בספריות המצוינות במפורש ב־PATH.
stdlib.which.not_found.hint.workspace = ‏כדי לחפש באופן רקורסיבי בעץ סביבת העבודה, השתמשו ב־cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = ‏[netsuke::jinja::which::not_found] הפקודה „{ $command }” ב‑„{ $path }” חסרה או אינה ניתנת להרצה.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = ‏<ריק>
stdlib.which.path_entry.non_utf8 = הרשומה מס׳ { $index } ב‑PATH מכילה תווים שאינם UTF-8; ‏Netsuke מחייב נתיבים בקידוד UTF-8.
stdlib.which.command.empty = ‏which מחייב מחרוזת שאינה ריקה.
stdlib.which.cwd_mode.invalid = ‏cwd_mode חייב להיות 'auto', 'always', 'never' או 'workspace-recursive'; התקבל '{ $mode }'.
stdlib.which.cwd.resolve_failed = לא ניתן היה לקבוע את הספרייה הנוכחית: { $details }.
stdlib.which.cwd.non_utf8 = הספרייה הנוכחית מכילה חלקים שאינם UTF-8.
stdlib.which.canonicalize_failed = לא ניתן היה לבצע קנוניזציה ל‑„{ $path }”: { $details }.
stdlib.which.is_executable = לא ניתן היה לבדוק אם „{ $path }” ניתן להרצה: { $details }.
stdlib.which.canonicalize_non_utf8 = הנתיב הקנוני מכיל חלקים שאינם UTF-8.
stdlib.which.workspace_non_utf8 = נתיב סביבת העבודה מכיל חלקים שאינם UTF-8 בעת איתור הפקודה „{ $command }”: { $path }.
stdlib.which.walkdir_error = שגיאה במעבר על סביבת העבודה בעת איתור הפקודה: { $details }.

# רישום הספרייה התקנית.
stdlib.register.open_dir = לא ניתן היה לפתוח את הספרייה הנוכחית לצורך רישום stdlib.
stdlib.register.resolve_dir = לא ניתן היה לקבוע את הספרייה הנוכחית לצורך רישום stdlib.
stdlib.register.dir_non_utf8 = הספרייה הנוכחית מכילה חלקים שאינם UTF-8: { $path }.

# דיווח מצב עבור מצב הפלט הנגיש.
status.state.pending = ממתין
status.state.running = מתבצע
status.state.done = הושלם
status.state.failed = נכשל
status.stage.label = שלב { $current }/{ $total }: { $description }
status.stage.summary = ‏[{ $state }] { $label }
status.stage.summary_with_task = ‏[{ $state }] { $label } ({ $task_progress })
status.task.progress_label = משימה { $current }/{ $total }
status.task.progress_update = ‏{ $task }: { $description }
status.stage.manifest_ingestion = קריאת קובץ המניפסט
status.stage.initial_yaml_parsing = ניתוח מסמך ה‑YAML
status.stage.template_expansion = הרחבת הנחיות התבנית
status.stage.final_rendering = ביטול הסריאליזציה ועיבוד ערכי המניפסט
status.stage.ir_generation_validation = בניית גרף התלויות ואימותו
status.stage.ninja_synthesis = הרכבת תוכנית הבנייה של Ninja
status.stage.ninja_synthesis_execute = הרכבת תוכנית Ninja והרצת { $tool }
status.stage.graph_rendering = עיבוד תוצר הגרף
status.stage.graph_rendering_with_tool = עיבוד { $tool }
status.complete = ‏הפעולה הושלמה: { $tool }.
status.timing.summary_header = סיכום זמנים לפי שלב:
status.timing.stage_line = ‏- { $label }: { $duration }
status.timing.total_line = זמן כולל של הצינור: { $duration }
status.tool.build = בנייה
status.tool.clean = ניקוי
status.tool.graph = גרף
status.tool.graph_html = גרף (HTML)
status.tool.generate = יצירה
status.tool.help_targets = עזרת יעדים

# מחרוזות עיבוד הגרף ל‑HTML.
graph.html.title = גרף הבנייה של Netsuke
graph.html.heading = גרף הבנייה של Netsuke
graph.html.description = גרף בנייה שעובד על ידי Netsuke
graph.html.outline.summary = יעדים ותלויות (מתאר טקסטואלי)
graph.html.outline.no_inputs = אין קלטים
graph.html.noscript.notice = ‏JavaScript מושבת. המתאר הטקסטואלי שלמעלה הוא הגרף המלא; מקור ה‑DOT מופיע אחריו.
graph.projection.edge_budget_exceeded = הקרנת הגרף דורשת { $required } קשתות תלות-פלט, אך המגבלה היא { $limit }.
graph.projection.byte_budget_exceeded = הקרנת הגרף דורשת כ-{ $required } בתים, אך המגבלה היא { $limit }.
graph.projection.reference_budget_exceeded = הקרנת הגרף דורשת { $required } הפניות לצומת או ליעד ברירת מחדל, אך המגבלה היא { $limit }.
graph.render.budget_exceeded = תוצר הגרף המעובד דורש לפחות { $required } בתים, אך המגבלה היא { $limit }.

# קידומות סמנטיות לפלט הנגיש.
semantic.prefix.error = שגיאה:
semantic.prefix.warning = אזהרה:
semantic.prefix.success = הצלחה:
semantic.prefix.info = מידע:
semantic.prefix.timing = זמן:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# דוגמאות לצורות רבים עבור מתרגמים.
# העברית משתמשת בקטגוריות CLDR ‏`one`, ‏`two`, ‏`many` (עשרות עגולות מ‑20
# ומעלה) ו‑`other`.
example.files_processed = { $count ->
    [one] עובד קובץ אחד.
    [two] עובדו שני קבצים.
    [many] עובדו { $count } קבצים.
   *[other] עובדו { $count } קבצים.
}

example.errors_found = { $count ->
    [0] לא נמצאו שגיאות.
    [one] נמצאה שגיאה אחת.
    [two] נמצאו שתי שגיאות.
    [many] נמצאו { $count } שגיאות.
   *[other] נמצאו { $count } שגיאות.
}
manifest.budget.exceeded = ‏תקציב המשאבים של המניפסט אזל במהלך { $stage } לאחר שהגיע ל־{ $limit }.

cli.flag.env_allow_var.help = משתנה סביבה שמותר למסייע env() של המניפסט.
cli.flag.env_block_var.help = משתנה סביבה שחסום למסייע env() של המניפסט.

# בדיקת קובץ המניפסט (`netsuke check`).
cli.subcommand.check.about = בדוק את המניפסט בלי לייצר בנייה ובלי להריץ אותה.
cli.subcommand.check.long_about = סרוק את המניפסט הנבחר אחר מבנים שאמנם מנותחים תחבירית אך קרוב לוודאי שגויים, לא בטוחים, לא ניידים או פוגעים במטמון.
cli.subcommand.check.flag.rule.help = קבע את חומרת הכלל או הקטגוריה, בכתיב NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = החומרה שבה ממצאים מכשילים את הפקודה.
cli.subcommand.check.flag.limit.help = מספר הממצאים המרבי לדיווח; 0 מדווח על כולם.
cli.subcommand.check.flag.explain.help = הדפס את מדריך הכללים במקום לבדוק מניפסט.
check.threshold_exceeded = הממצאים הגיעו לסף { $severity }: { $failing } מתוך { $reported } שדווחו.
check.threshold_exceeded.help = תקן את הממצאים שדווחו, התאם את ‎--rule או הרפה את ‎--fail-on.
check.summary.counts = תוצאות הבדיקה — שגיאות: { $errors }, אזהרות: { $warnings }, המלצות: { $advice }, הושתקו: { $suppressed }.
check.summary.clean = אין ממצאים.
check.summary.truncated = { $shown ->
    [one] מוצג { $shown } ממצא; ‎--limit השמיט { $omitted } נוספים.
   *[other] מוצגים { $shown } ממצאים; ‎--limit השמיט { $omitted } נוספים.
}
check.rule.malformed = הבורר { $selector } אינו כתוב בכתיב NAME=SEVERITY.
check.rule.unknown = הבורר מציין את { $name }, שאינו כלל ואינו קטגוריה.
check.rule.severity = הבורר { $name } מציין את החומרה { $severity }; נדרש אחד מתוך { $values }.
check.fail_on.invalid = סף כישלון לא מוכר { $value }; נדרש אחד מתוך { $values }.
check.source_index = לא ניתן לאנדקס את { $path } לצורך אבחון בשורה { $line }: { $reason }.
status.tool.check = בדיקה

# הודעות גילוי תצורה אוטומטי.
config.discovery.dangling_link = היעד של הקישור הסמלי חסר.
config.discovery.present_without_layer = הרשומה קיימת אך לא סיפקה שכבת תצורה.
config.discovery.inspection_failed = לא ניתן היה לבדוק את הרשומה.

# פתרון מעטפת מהימן. אסימוני הבורר הם מזהי אבחון באותיות קטנות; הטקסט שסביבם מתורגם, והממלאי מקום מכילים קטעים שהתוכנית מציירת ושמילותיהם הפנימיות נשארות מזהים.
shell_selection.unknown = מעטפת „{ $name }” אינה מעטפת מובנית ואינה מעטפת שהמפעיל הצהיר עליה.
shell_selection.unsupported = המעטפת המובנית „{ $name }” אינה נתמכת במארח זה.
shell_selection.unavailable = { $cause ->
    [search_path_unset] ה־PATH המהימן אינו מוגדר, ולכן לא ניתן לפתור את המעטפת „{ $name }”.
    [no_admissible] אין רשומת PATH שהיא ספרייה מוחלטת קבילה, ולכן לא ניתן לפתור את המעטפת „{ $name }”. רשומות PATH שדולגו: { $skipped }.
    [not_on_search_path] הקובץ בר־ההפעלה „{ $executable }” עבור המעטפת „{ $name }” אינו נמצא באף ספריית PATH קבילה. רשומות PATH שדולגו: { $skipped }. הרשומה הראשונה שאינה שמישה: { $first_unusable }.
    [system_location_directory] המיקום המהימן של Windows PowerShell עבור המעטפת „{ $name }” אינו זמין במארח זה.
    [system_location_missing] הקובץ בר־ההפעלה המהימן של Windows PowerShell עבור המעטפת „{ $name }” חסר במיקום { $expected }.
    [system_location_not_regular] הנתיב המהימן של Windows PowerShell עבור המעטפת „{ $name }” אינו קובץ רגיל: { $expected }.
    [system_location_inspection] לא ניתן היה לבדוק את הנתיב המהימן של Windows PowerShell עבור המעטפת „{ $name }”.
    [missing] הקובץ בר־ההפעלה „{ $executable }” עבור המעטפת „{ $name }” אינו קיים.
    [unusable] לא ניתן להפעיל את הקובץ „{ $executable }” עבור המעטפת „{ $name }”: { $reason }.
    [unsafe_name] הקובץ בר־ההפעלה „{ $executable }” עבור המעטפת „{ $name }” אינו שם קובץ Windows בטוח. רשומות PATH שדולגו: { $skipped }.
   *[inspection] בדיקת הקובץ בר־ההפעלה עבור המעטפת „{ $name }” נכשלה. רשומות PATH שדולגו: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] הגדרת המעטפת במיקום { $key } מכנה את „{ $name }”, שהיא מעטפת מובנית.
    [duplicate] הגדרת המעטפת במיקום { $key } מכנה את „{ $name }”, שהגדרה קודמת כבר מצהירה עליה.
   *[spelling] הגדרת המעטפת במיקום { $key } מכנה את „{ $name }”, אך הקובץ בר־ההפעלה שלה אינו כתיב תקף במארח זה.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] הערך של { $variable } אינו Unicode תקף.
    [nul] הערך של { $variable } מכיל תו NUL.
   *[empty] הערך של { $variable } ריק.
}
shell_selection.environment.entry = { $fault ->
    [blank] הרשומה { $index } של { $variable } ריקה לאחר הסרת רווחים וטאבים.
   *[malformed] הרשומה { $index } של { $variable } אינה סיומת תקפה.
}
shell_selection.help.registry = בחרו מעטפת מובנית הנתמכת במארח זה ({ $builtins }), או הצהירו על מעטפת עם מפתח התצורה [[shells]].
shell_selection.help.install = התקינו את התוכנית שהמעטפת מכנה, או כוונו את ההגדרה לקובץ בר־הפעלה מוחלט עם מפתח התצורה [[shells]].
shell_selection.help.environment = פרטו את רשומות { $variable }, ממוספרות מאפס, באמצעות: { $command }
