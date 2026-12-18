# موارد التوطين لواجهة سطر الأوامر في Netsuke.

runner.io.dyndep.retention = ‏ تعذّر تطبيق الاحتفاظ بـ dyndep المُنشأ أسفل ‏{ $path }.
runner.io.dyndep.alias = مسار dyndep المُنشأ { $path } هو رابط رمزي أو نقطة وصل أو ليس دليلاً؛ استبدله بدليل حقيقي.
runner.io.dyndep.open = تعذّر فتح دليل dyndep المُنشأ { $path }.
runner.io.phony.inspect = ‏ تعذّر فحص حالة phony المحجوزة في ‏{ $path }.
runner.io.phony.reset = ‏ تعذّر مسح حالة phony المحجوزة في ‏{ $path }.
cli.about = يصرّف Netsuke بيانات YAML + Jinja إلى خطط بناء بصيغة Ninja.
cli.long_about = يحوّل Netsuke بيانات YAML + Jinja إلى رسوم Ninja قابلة لإعادة الإنتاج، ثم ينفّذ Ninja بإعدادات افتراضية آمنة.
cli.usage = { $usage }

# نص المساعدة للخيارات العامة.
cli.flag.file.help = مسار ملف بيانات Netsuke المطلوب استخدامه.
cli.flag.directory.help = التنفيذ كما لو كان البدء في هذا الدليل.
cli.flag.config.help = مسار ملف إعدادات، مع تجاوز البحث التلقائي.
cli.flag.jobs.help = تحديد عدد مهام البناء المتوازية.
cli.flag.verbose.help = تفعيل سجلات التشخيص المفصّلة وملخّصات الزمن عند الانتهاء.
cli.flag.locale.help = وسم اللغة لنصوص سطر الأوامر (مثل: en-US أو ar).
cli.flag.fetch_allow_scheme.help = مخطّطات URL إضافية مسموح بها لمساعد fetch.
cli.flag.fetch_allow_host.help = أسماء المضيفين المسموح بها عند تفعيل الرفض الافتراضي.
cli.flag.fetch_block_host.help = أسماء المضيفين المحجوبة دائمًا، حتى إن سُمح بها في موضع آخر.
cli.flag.fetch_default_deny.help = رفض جميع المضيفين افتراضيًا؛ والسماح بالقائمة المعلنة فقط.
cli.flag.trust_project_fetch_policy.help = ‏السماح لإعدادات المشروع بتوسيع منح سياسة fetch.

cli.flag.manifest_evaluation_fuel.help = ‏حدّ تعليمات MiniJinja لكل تقييم للبيان.
cli.flag.manifest_fuel.help = ‏حدّ تعليمات MiniJinja عبر بيان واحد.
cli.flag.manifest_rendered_value_bytes.help = ‏حدّ وحدات البايت المُخرَجة في قيمة بيان واحدة.
cli.flag.manifest_rendered_manifest_bytes.help = ‏حدّ إجمالي وحدات البايت المُخرَجة عبر بيان واحد.
cli.flag.manifest_source_bytes.help = ‏حدّ وحدات بايت مصدر القالب ووحدات الماكرو المستهلكة لكل بيان.
cli.flag.manifest_foreach_cardinality.help = ‏حدّ القيم المعالَجة في توسعة foreach واحدة.
cli.flag.manifest_expanded_entries.help = ‏حدّ الأهداف والإجراءات الموسَّعة من بيان واحد.
cli.flag.manifest_expanded_bytes.help = ‏حدّ البايتات المحتفظ بها من إدخالات ‎foreach الموسَّعة.
cli.flag.json.help = إخراج JSON قابل للقراءة آليًا.
cli.flag.no_input.help = عدم قراءة أي مدخلات تفاعلية أبدًا.
cli.flag.color.help = سياسة الإخراج الملوّن (auto أو always أو never).
cli.flag.emoji.help = سياسة الرموز التعبيرية (auto أو always أو never).
cli.flag.progress.help = سياسة عرض التقدّم (auto أو always أو never).
cli.flag.accessibility.help = سياسة الإخراج الميسّر (auto أو on أو off).
cli.flag.default_targets.help = أهداف البناء الافتراضية عند عدم تحديد أي هدف.

# أوصاف الأوامر الفرعية.
cli.subcommand.build.about = بناء الأهداف المعرّفة في ملف البيانات (الافتراضي).
cli.subcommand.build.long_about = بناء الأهداف المطلوبة؛ وإن لم يُحدَّد أي هدف تُستخدم أهداف ملف البيانات الافتراضية.
cli.subcommand.clean.about = إزالة مخرجات البناء عبر Ninja.
cli.subcommand.clean.long_about = إنشاء ملف Ninja مؤقت ثم تنفيذ `ninja -t clean`.
cli.subcommand.graph.about = إخراج رسم اعتماديات البناء. الصيغة الافتراضية هي DOT.
cli.subcommand.graph.long_about = إسقاط ملف بيانات Netsuke بعد تحليله إلى رسم بناء قياسي وكتابته بصيغة Graphviz DOT، أو صفحة HTML مكتفية بذاتها عند استخدام `--html`. استخدم `--output <ملف>` للكتابة إلى ملف؛ و`-` يكتب إلى المخرج القياسي.
cli.subcommand.generate.about = توليد ملف بيانات Ninja دون تنفيذ Ninja.
cli.subcommand.generate.long_about = كتابة ملف بيانات Ninja المولَّد إلى المخرج القياسي أو إلى ملف يُختار بـ `--output`.
cli.subcommand.help.about = اطبع التعليمات العامة، أو التعليمات لموضوع محدد.
cli.subcommand.help.long_about = بدون موضوع، يطابق هذا `--help`. استخدم `help targets` لطباعة كتالوج الأهداف والإجراءات للملف المحدد.

# Help catalogue headings and markers.
cli.help.actions_heading = الإجراءات:
cli.help.targets_heading = الأهداف:
cli.help.targets.about = سرد الأهداف والإجراءات في الملف المحدد.
cli.help.targets.flag.edges.help = تضمين حواف التبعيات والوصفات الخام في مخرجات JSON.
cli.help.default_marker = الافتراضي
cli.help.conditional_marker = مشروط

# نص المساعدة لخيارات الأمر الفرعي build.
cli.subcommand.build.flag.targets.help = الأهداف المطلوب بناؤها (تُستخدم افتراضيات ملف البيانات عند الإغفال).

# نص المساعدة لخيارات الأمر الفرعي graph.
cli.subcommand.graph.flag.html.help = عرض الرسم كصفحة HTML مكتفية بذاتها بدلًا من صيغة DOT.
cli.subcommand.graph.flag.output.help = كتابة مخرج الرسم إلى ملف؛ استخدم `-` للمخرج القياسي.

# نص المساعدة لخيارات الأمر الفرعي generate.
cli.subcommand.generate.flag.output.help = كتابة ملف بيانات Ninja المولَّد إلى ملف بدلًا من المخرج القياسي.

# أخطاء التحقق في سطر الأوامر.
cli.validation.jobs.invalid_number = ‏{ $value } ليس عددًا صالحًا.
cli.validation.jobs.out_of_range = يجب أن يقع عدد المهام بين { $min } و{ $max }.
cli.validation.scheme.empty = يجب ألّا يكون المخطّط فارغًا.
cli.validation.scheme.invalid_start = يجب أن يبدأ المخطّط «{ $scheme }» بحرف من ASCII.
cli.validation.scheme.invalid = مخطّط غير صالح: «{ $scheme }».
cli.validation.locale.empty = يجب ألّا يكون وسم اللغة فارغًا.
cli.validation.locale.invalid = وسم لغة غير صالح: «{ $locale }».
cli.validation.color.invalid = سياسة ألوان غير صالحة: «{ $value }». القيم الصالحة: auto وalways وnever.
cli.validation.emoji.invalid = سياسة رموز تعبيرية غير صالحة: «{ $value }». القيم الصالحة: auto وalways وnever.
cli.validation.progress.invalid = سياسة تقدّم غير صالحة: «{ $value }». القيم الصالحة: auto وalways وnever.
cli.validation.accessibility.invalid = سياسة تيسير غير صالحة: «{ $value }». القيم الصالحة: auto وon وoff.
cli.validation.config.expected_object = كان يُنتظر أن تُسلسَل قيم سطر الأوامر إلى كائن، لكن ورد { $value }.

# رسائل الخطأ من Clap.
clap-error-missing-argument = مُعامل مطلوب مفقود: { $argument }
clap-error-missing-subcommand = الأمر الفرعي مفقود. الخيارات المتاحة: { $valid_subcommands }
clap-error-unknown-argument = مُعامل غير معروف: { $argument }
clap-error-invalid-value = قيمة غير صالحة للمُعامل { $argument }: { $value }
clap-error-too-many-values = قيمة غير متوقعة للمُعامل { $argument }: { $value }
clap-error-invalid-subcommand = أمر فرعي غير معروف: { $subcommand }
# ملاحظة: صيغة value-validation تختلف عن invalid-value لتمييز إخفاقات
# المدقّقات المخصّصة (ErrorKind::ValueValidation) عن عدم تطابق الأنواع
# (ErrorKind::InvalidValue).
clap-error-value-validation = فشل التحقق من { $argument }: { $value }
clap-error-invalid-utf8 = تم اكتشاف ترميز UTF-8 غير صالح في مُعامل واحد أو أكثر.

# أخطاء التنفيذ وسياقه.
runner.manifest.not_found = تعذّر العثور على ملف البيانات «{ $manifest_name }» في { $directory }.
runner.manifest.not_found.help = تأكّد من وجود ملف البيانات أو مرّر `--file` مع المسار الصحيح.
runner.manifest.path_missing_name = مسار ملف البيانات «{ $path }» لا يتضمّن اسم ملف.
cli.file.non_utf8 = مسار ملف البيانات «{ $path }» ليس UTF-8 صالحًا.
runner.manifest.directory_label = الدليل `{ $directory }`
runner.manifest.current_directory_label = الدليل الحالي
runner.manifest.default_not_declared = الافتراضي للبيان «{ $default }» لا يسمّي إجراءً أو هدفًا معلنًا.
runner.context.network_policy = تعذّر بناء سياسة الشبكة.
runner.context.load_manifest = تعذّر تحميل ملف البيانات من { $path }.
runner.context.build_graph = تعذّر بناء الرسم من ملف البيانات.
runner.context.generate_ninja = تعذّر توليد ملف بيانات Ninja.
runner.context.render_graph = تعذّر عرض مخرج الرسم.
runner.help.targets_edges_require_json = يتطلب الخيار --edges وجود --json على المستوى الأعلى.
runner.ninja.spawn_failed = تعذّر تشغيل برنامج Ninja `{ $program }`.
runner.ninja.spawn_failed.help = ثبّت Ninja وتأكد من أن `{ $program }` قابل للتنفيذ، أو اضبط ‎NETSUKE_NINJA على مسار ملف Ninja قابل للتنفيذ.
runner.ninja.build_failed = أبلغ Ninja عن فشل في البناء { $status }.
runner.ninja.tool_failed = أبلغت أداة Ninja `{ $tool }` عن فشل { $status }.

runner.io.create_temp_file = تعذّر إنشاء ملف Ninja المؤقت.
runner.io.write_temp_ninja = تعذّرت الكتابة إلى ملف Ninja المؤقت.
runner.io.flush_temp_ninja = تعذّر إفراغ ذاكرة ملف Ninja المؤقت.
runner.io.sync_temp_ninja = تعذّرت مزامنة ملف Ninja المؤقت.
runner.io.create_parent_dir = تعذّر إنشاء الدليل الأصل { $path }.
runner.io.create_ninja_file = تعذّر إنشاء ملف Ninja في { $path }.
runner.io.write_ninja_file = تعذّرت الكتابة إلى ملف Ninja في { $path }.
runner.io.flush_ninja_file = تعذّر إفراغ ذاكرة ملف Ninja في { $path }.
runner.io.sync_ninja_file = تعذّرت مزامنة ملف Ninja في { $path }.
runner.io.open_ambient_dir = تعذّر فتح الدليل المحيط.
cli.directory.non_utf8 = ‏ مسار دليل العمل غير صالح بترميز UTF-8. ({ $path })
runner.io.no_existing_ancestor = لا يوجد دليل أعلى قائم للمسار { $path }.
runner.io.derive_relative_path = تعذّر اشتقاق مسار Ninja النسبي.
runner.io.non_utf8_path = المسارات غير المرمّزة بـ UTF-8 غير مدعومة (المسار: { $path }).
runner.io.write_stdout = تعذّرت كتابة ملف بيانات Ninja إلى المخرج القياسي.
runner.io.flush_stdout = تعذّر إفراغ ذاكرة المخرج القياسي.
runner.io.dyndep.create_dir = ‏ تعذّر إنشاء دليل dyndep ‏{ $path }.
runner.io.dyndep.read = ‏ تعذّرت قراءة ملف dyndep المُنشأ في ‏{ $path }.
runner.io.dyndep.write = ‏ تعذّرت كتابة ملف dyndep المُنشأ في ‏{ $path }.
runner.io.dyndep.rename = ‏ تعذّر إنهاء ملف dyndep المُنشأ في ‏{ $path }.
runner.io.dyndep.corrupt = ‏ ملف dyndep المُنشأ في ‏{ $path } لا يطابق المحتوى المتوقع؛ أزل ذلك الملف وحده وأعد المحاولة.
runner.io.dyndep.temp_collisions = ‏ تعذّر إنشاء ملف dyndep مؤقت وفريد لـ ‏{ $path } بعد اصطدامات متكرّرة في الأسماء.
runner.io.dyndep.too_large = ‏ يتجاوز ملف dyndep المُنشأ في ‏{ $path } حدّ التحقّق البالغ ‏{ $limit } بايت.

# تشخيصات ملف البيانات.
manifest.parse = فشل تحليل ملف البيانات.
manifest.schema_version.missing = ‏ [netsuke::manifest::schema_version] يجب أن يعلن ملف البيانات عن 'netsuke_version'.
manifest.schema_version.invalid = ‏ [netsuke::manifest::schema_version] يجب أن تكون 'netsuke_version' إصدارًا دلاليًا بصيغة MAJOR.MINOR.0.
manifest.schema_version.unsupported = ‏ [netsuke::manifest::schema_version] يعلن { $name } عن مخطط البيان بالإصدار { $declared }، لكن Netsuke يدعم المخطط بالإصدار { $supported }.
manifest.schema_version.help = أعلن إصدار المخطط المدعوم كما هو تمامًا بصيغة MAJOR.MINOR.0، من دون بيانات إصدار تمهيدي أو بيانات بناء.
manifest.structure_error = خطأ في بنية ملف البيانات عند { $name }: { $details }
manifest.yaml.parse = خطأ في تحليل YAML في السطر { $line } والعمود { $column }: { $details }
manifest.yaml.label = ‏YAML غير صالح
manifest.yaml.hint.tabs = لا يسمح YAML بمحارف الجدولة؛ استخدم المسافات في الإزاحة.
manifest.yaml.hint.list_item = يجب أن تبدأ عناصر قوائم YAML بـ «-» وأن تكون مُزاحة بشكل صحيح.
manifest.yaml.hint.expected_colon = يبدو هذا مدخلًا في تخطيط؛ ينقص «:» بعد المفتاح.
manifest.yaml.hint.mapping_values = تتطلّب تخطيطات YAML قيمة بعد «:» (أو كتلة متداخلة).
manifest.yaml.hint.invalid_token = رمز YAML غير صالح أو غير متوقّع.
manifest.yaml.hint.escape = هرّب الشرطات المائلة العكسية أو احذف تسلسلات التهريب غير الصالحة.
manifest.env.missing = متغيّر بيئة مطلوب غير مضبوط.
manifest.env.invalid_utf8 = يتضمّن متغيّر بيئة ترميز UTF-8 غير صالح.
manifest.env.blocked = تم حظر الوصول إلى متغير بيئة.
manifest.env.args_error = ‏[netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = يجب أن تكون قيمة default في env سلسلة نصية، وتم تلقّي { $kind }.
manifest.vars.not_object = يجب أن يكون `vars` في ملف البيانات تخطيطًا أو كائنًا.
manifest.vars.reserved_name = يُعدّ مفتاح `vars` المسمّى '{ $name }' في ملف البيانات محجوزًا لدالة قوالب مدمجة؛ أعد تسمية المتغيّر.
manifest.overlay.name_collision = ‏[netsuke::manifest::overlay::collision] يتعارض تراكب القالب '{ $name }' مع نطاق { $kind }؛ أعد تسمية التراكب.
manifest.read_failed = تعذّرت قراءة ملف البيانات من { $path }.
manifest.resolve_workspace_root = تعذّر تحديد جذر مساحة العمل.
manifest.workspace_non_utf8 = مسار جذر مساحة العمل «{ $path }» ليس UTF-8 صالحًا.
manifest.path_non_utf8 = مسار ملف البيانات «{ $manifest }» ليس UTF-8 صالحًا: { $path }.
manifest.path_missing_name = مسار ملف البيانات «{ $path }» لا يتضمّن اسم ملف.
manifest.open_workspace_failed = تعذّر فتح مساحة العمل { $workspace } لأجل ملف البيانات { $manifest }.
manifest.foreach.not_iterable = تعبير `foreach` غير قابل للتكرار.
manifest.foreach.serialise_item = تعذّرت سَلسَلة عنصر `foreach`.
manifest.when.empty = يجب ألّا يكون تعبير `when` فارغًا.
manifest.when.eval_error = تعذّر تقييم تعبير `when` «{ $expr }».
manifest.when.template_error = تعذّر عرض قالب `when` «{ $expr }».
manifest.target.vars_not_object = يجب أن يكون `vars` الخاص بالهدف كائنًا، لكن ورد { $value }.
manifest.vars.entry_not_object = يجب أن يكون مدخل `vars` في ملف البيانات كائنًا.
manifest.field_not_string = يجب أن يكون الحقل «{ $field }» سلسلة نصية.
manifest.expression.parse_error = تعذّر تحليل تعبير { $name }.
manifest.expression.eval_error = تعذّر تقييم تعبير { $name }.

# تشخيصات ماكروهات ملف البيانات.
manifest.macro.signature_missing_identifier = ينقص توقيع الماكرو مُعرّفًا.
manifest.macro.signature_missing_params = تنقص توقيع الماكرو مُعاملات.
manifest.macro.compile_failed = تعذّر تصريف الماكرو { $name }.
manifest.macro.sequence_invalid = يجب تعريف الماكروهات كتخطيط من الأسماء إلى القوالب.
manifest.macro.register_failed = تعذّر تسجيل ماكروهات ملف البيانات.
manifest.macro.not_initialised = بيئة الماكروهات غير مهيّأة.
manifest.macro.caller_invalid = يجب أن يكون مُستدعي الماكرو سلسلة نصية.
manifest.macro.template_load_failed = تعذّر تحميل قالب الماكرو.
manifest.macro.init_failed = تعذّرت تهيئة بيئة الماكروهات.
manifest.macro.missing = الماكرو { $name } مفقود.
manifest.macro.call_block_order_hint = وصلت كتلة استدعاء إلى الاحتياطي العام للماكرو. انقل ماكرو مستدعى معرّفاً لاحقاً إلى ما قبل المستدعي. لا يمكن لإعادة الترتيب إصلاح كتلة استدعاء تصل من تعبير `when`؛ تجنّبها على هذا المسار.

# أخطاء أنماط glob في ملف البيانات.
manifest.glob.unmatched_brace = نمط glob غير صالح «{ $pattern }»: المحرف «{ $character }» بلا مقابل في الموضع { $position }.
manifest.glob.invalid_pattern = نمط glob غير صالح «{ $pattern }»: { $detail }.
manifest.glob.unknown_pattern_error = خطأ نمط غير معروف.
manifest.glob.io_failed = فشل glob للنمط «{ $pattern }»: { $detail }.
manifest.glob.unknown_io_error = خطأ إدخال/إخراج غير معروف.
manifest.command_list_empty = يجب ألّا يكون الحقل «command» فارغًا: قدِّم سلسلة أمر أو قائمة غير فارغة.
manifest.command_isolation_recipe = يتطلب الحقل «command_isolation» وصفةً تتضمن قائمة أوامر.
manifest.command_isolation_scalar = يتطلب «command_isolation: isolated» قائمة أوامر.
manifest.console_dependency_only = لا يمكن للإدخالات التي تقتصر على التبعيات اختيار مجموعة وحدة التحكم.

# أخطاء التمثيل الوسيط.
ir.rule_not_found = تعذّر العثور على القاعدة «{ $rule }» التي يشير إليها الهدف «{ $target }».
ir.multiple_rules = يجب أن يشير الهدف «{ $target }» إلى قاعدة واحدة فقط، لكن ورد { $rules }.
ir.multiple_rules_truncated = ‏يجب أن يشير الهدف «{ $target }» إلى قاعدة واحدة فقط، لكن ورد { $rules } و{ $omitted ->
    [zero] ‏لا أسماء إضافية.
    [one] ‏اسم إضافي واحد.
    [two] ‏اسمان إضافيان.
    [few] ‏{ $omitted } أسماء إضافية.
    [many] ‏{ $omitted } اسمًا إضافيًا.
   *[other] ‏{ $omitted } اسم إضافي.
}
ir.empty_rule = يجب أن يشير الهدف «{ $target }» إلى قاعدة.
ir.duplicate_outputs = رُصدت مخرجات مكرّرة: { $outputs }.
ir.circular_dependency = رُصد اعتماد دائري: { $cycle }.
ir.action_serialisation = تعذّرت سَلسَلة الإجراء: { $details }.
ir.invalid_command = إقحام غير صالح داخل الأمر: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = علامة وصفة داخل منطقة محمية من الصدفة
ir.invalid_command_reason.marker_in_here_string = علامة وصفة داخل سلسلة ⁦here-string⁩ في ⁦PowerShell⁩
ir.invalid_command_reason.marker_in_raw_argument = علامة وصفة داخل وسائط خام لأمر أصلي
ir.invalid_command_reason.escape_before_marker = تسلسل هروب قبل علامة وصفة
ir.invalid_command_reason.unsupported_marker_position = علامة وصفة في موضع غير مدعوم من النص المصدري
ir.invalid_command_reason.unmatched_backtick = علامة اقتباس عكسية غير متطابقة
ir.invalid_command_reason.unparseable_command = صياغة صدفة يتعذر تحليلها
ir.invalid_command_reason.ambiguous_ansi_c_quote = سلسلة مقتبسة بأسلوب ⁦ANSI-C⁩ تحتوي على تسلسل هروب
ir.heredoc_delimiter_reason.missing_delimiter = صياغة محدد ⁦heredoc⁩ غير مدعومة: محدد مفقود
ir.heredoc_delimiter_reason.unclosed_quote = صياغة محدد ⁦heredoc⁩ غير مدعومة: علامة اقتباس غير مغلقة
ir.heredoc_delimiter_reason.trailing_backslash = صياغة محدد ⁦heredoc⁩ غير مدعومة: شرطة مائلة عكسية في النهاية
ir.heredoc_delimiter_reason.line_continuation = صياغة محدد ⁦heredoc⁩ غير مدعومة: استمرار سطر
ir.heredoc_delimiter_reason.unsupported_expansion = صياغة محدد ⁦heredoc⁩ غير مدعومة: توسيع
ir.heredoc_delimiter_reason.unsupported_command_substitution = صياغة محدد ⁦heredoc⁩ غير مدعومة: استبدال أمر
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = صياغة محدد ⁦heredoc⁩ غير مدعومة: محدد بعد التصيير
ir.heredoc_boundary_reason.foreign_frame = حد ⁦heredoc⁩ غير مدعوم: التصريح وسطر الأوامر يمتدان عبر مناطق مختلفة
ir.heredoc_boundary_reason.backtick_newline = حد ⁦heredoc⁩ غير مدعوم: سطر جديد في استبدال أمر
ir.heredoc_boundary_reason.arithmetic_newline = حد ⁦heredoc⁩ غير مدعوم: سطر جديد في توسيع حسابي
ir.heredoc_boundary_reason.parameter_expansion_newline = حد ⁦heredoc⁩ غير مدعوم: سطر جديد في توسيع معامل
ir.unplaced_case = استبدال أمر غير مدعوم: ‎'case'‎ خارج موضع أمر معروف (اكتبه أولاً في الاستبدال، أو بعد فاصل، أو في بداية مجموعة أقواس).
ir.ambiguous_substitution_boundary = حد غير واضح لاستبدال الأمر عند المحرف { $position }؛ افصل قوس إغلاق الاستبدال عن علامة '#' التالية.
ir.unfinished_power_shell_region = إدخال { $entry } في قائمة أوامر PowerShell ينتهي داخل { $region }؛ أغلق المنطقة أو ادمج الإدخال مع الإدخال التالي.
ir.recipe_expansion_budget_exceeded = ‏تجاوز توسيع الوصفة ميزانية بايتات ملف البيان عند الحد { $limit }.

# أخطاء توليد ملفات Ninja.
ninja_gen.missing_action = الإجراء «{ $id }» الذي تشير إليه حافة بناء مفقود.
ninja_gen.invalid_action_id = معرّف الإجراء «{ $id }» ليس اسم قاعدة ‏Ninja صالحًا؛ يجب أن تكون المعرّفات غير فارغة وأن تستخدم فقط أحرف وأرقام ‏ASCII و‏'_' و‏'.' و‏'-'.
ninja_gen.reserved_action_id = معرّف الإجراء «{ $id }» يسمّي قاعدة ‏Ninja المدمجة؛ اختر مفتاح إجراء مختلفًا.
ninja_gen.console_dependency_only = ‏لا يمكن لحافة البناء «{ $output }» اختيار مجموعة وحدة التحكم لأن إجراءها يقتصر على التبعيات.
ninja_gen.console_pool_conflict = ‏تختار حافة البناء «{ $output }» مجموعة وحدة التحكم، لكن إجراءها يطلب مجموعة مخصصة «{ $pool }».
ninja_gen.format = تعذّر تنسيق مخرجات ملف بيانات Ninja.
ninja_gen.dyndep_files_required = ‏ يتطلّب هذا البناء حزمة Ninja مُنشأة؛ استخدم `netsuke build` أو `netsuke clean` أو `netsuke generate` لتجهيز ملفات dyndep.
ninja_gen.reserved_output_path = ‏ المسار '{ $path }' محجوز لحالة البناء المُنشأة الخاصة بـ Netsuke.
ninja_gen.unsupported_path_character = ‏ يحتوي المسار '{ $path }' على محرف مسار Ninja غير مدعوم هو '{ $character }'.
ninja_gen.progress.inline = ‏بناء { $name }
ninja_gen.progress.command_list = { $count ->
    [zero] ‏بناء { $name } ({ $count } أمر)
    [one] ‏بناء { $name } ({ $count } أمر)
    [two] ‏بناء { $name } ({ $count } أمران)
    [few] ‏بناء { $name } ({ $count } أوامر)
    [many] ‏بناء { $name } ({ $count } أمرًا)
   *[other] ‏بناء { $name } ({ $count } أمر)
}

# التحقق من أنماط المضيفين.
host_pattern.empty = يجب ألّا يكون نمط المضيف فارغًا.
host_pattern.contains_scheme = يجب ألّا يتضمّن نمط المضيف «{ $pattern }» مخطّط URL.
host_pattern.contains_slash = يجب ألّا يتضمّن نمط المضيف «{ $pattern }» المحرف «/».
host_pattern.missing_suffix = يجب أن يتضمّن نمط المضيف «{ $pattern }» لاحقة بعد «*.».
host_pattern.empty_label = يتضمّن نمط المضيف «{ $pattern }» تسمية فارغة.
host_pattern.invalid_chars = يتضمّن نمط المضيف «{ $pattern }» محارف غير صالحة.
host_pattern.invalid_label_edge = يجب ألّا تبدأ تسميات نمط المضيف «{ $pattern }» بـ «-» أو تنتهي به.
host_pattern.label_too_long = يتضمّن نمط المضيف «{ $pattern }» تسمية تتجاوز 63 محرفًا.
host_pattern.too_long = يتجاوز نمط المضيف «{ $pattern }» حدّ 255 محرفًا.

# سياسة الشبكة.
network_policy.scheme.empty = يجب ألّا يكون المخطّط فارغًا.
network_policy.scheme.invalid = يتضمّن المخطّط «{ $scheme }» محارف غير صالحة.
network_policy.allowlist.empty = يجب ألّا تكون قائمة المضيفين المسموح بهم فارغة.
network_policy.scheme.not_allowed = المخطّط «{ $scheme }» غير مسموح به.
network_policy.missing_host = لا يتضمّن العنوان URL مضيفًا.
network_policy.host.blocked = المضيف «{ $host }» محجوب بموجب السياسة.
network_policy.host.not_allowlisted = المضيف «{ $host }» ليس ضمن قائمة المسموح بهم.

# إعدادات المكتبة القياسية.
stdlib.config.default_fetch_cache_invalid = يجب أن يكون المسار الافتراضي لذاكرة fetch المخبّأة نسبيًا.
stdlib.config.default_which_cache_invalid = يجب أن تكون السعة الافتراضية لذاكرة which المخبّأة موجبة.
stdlib.config.workspace_root_absolute = يجب أن يكون مسار جذر مساحة العمل مطلقًا.
stdlib.config.file_read_limit_positive = يجب أن يكون حدّ قراءة الملفات موجبًا.
stdlib.config.fetch_response_limit_positive = يجب أن يكون حدّ استجابة fetch موجبًا.
stdlib.config.command_output_limit_positive = يجب أن يكون حدّ التقاط مخرجات الأوامر موجبًا.
stdlib.config.command_stream_limit_positive = يجب أن يكون حدّ تدفّق الأوامر موجبًا.
stdlib.config.which_cache_capacity_positive = يجب أن تكون سعة ذاكرة which المخبّأة موجبة.
stdlib.config.skip_dir_empty = يجب ألّا تكون مداخل الأدلة المتجاوَزة فارغة.
stdlib.config.skip_dir_navigation = يجب ألّا تتضمّن مداخل الأدلة المتجاوَزة «..».
stdlib.config.skip_dir_separator = يجب ألّا تتضمّن مداخل الأدلة المتجاوَزة فواصل مسار.
stdlib.config.fetch_cache_empty = يجب ألّا يكون مسار ذاكرة fetch المخبّأة فارغًا.
stdlib.config.fetch_cache_not_relative = يجب أن يكون مسار ذاكرة fetch المخبّأة نسبيًا، لكن ورد { $path }.
stdlib.config.fetch_cache_escapes = يجب ألّا يخرج مسار ذاكرة fetch المخبّأة عن مساحة العمل: { $path }.
stdlib.config.open_workspace_root = تعذّر فتح الدليل الحالي بوصفه جذر مساحة عمل stdlib.
stdlib.config.resolve_cwd = تعذّر تحديد الدليل الحالي بوصفه جذر مساحة عمل stdlib.
stdlib.config.cwd_non_utf8 = يتضمّن الدليل الحالي أجزاءً ليست UTF-8: { $path }.

# تشخيصات مساعد fetch.
stdlib.fetch.url_invalid = عنوان URL غير صالح «{ $url }»: { $details }.
stdlib.fetch.disallowed = العنوان URL «{ $url }» غير مسموح به: { $details }.
stdlib.fetch.failed = تعذّر جلب «{ $url }»: { $details }.
stdlib.fetch.redirect_loop = اكتُشفت حلقة إعادة توجيه عند «{ $url }».
stdlib.fetch.redirect_limit_exceeded = تجاوز عدد عمليات إعادة التوجيه حدّ { $limit } أثناء جلب «{ $url }».
stdlib.fetch.redirect_location_invalid = وجهة إعادة توجيه غير صالحة «{ $location }» من «{ $url }»: { $details }.
stdlib.fetch.redirect_disallowed = عنوان URL لإعادة التوجيه «{ $url }» غير مسموح به: { $details }.
stdlib.fetch.redirect_location_missing = لم تتضمّن استجابة إعادة التوجيه من «{ $url }» ترويسة Location.
stdlib.fetch.cache_read_failed = تعذّرت قراءة مدخل الذاكرة المخبّأة «{ $name }»: { $details }.
stdlib.fetch.cache_open_failed = تعذّر فتح مدخل الذاكرة المخبّأة «{ $name }»: { $details }.
stdlib.fetch.response_read_failed = تعذّرت قراءة الاستجابة من «{ $url }»: { $details }.
stdlib.fetch.response_buffer_overflow = فاض المخزن المؤقت أثناء قراءة «{ $url }».
stdlib.fetch.cache_write_failed = تعذّرت كتابة الذاكرة المخبّأة لـ «{ $url }»: { $details }.
stdlib.fetch.response_limit_exceeded = تجاوزت الاستجابة من «{ $url }» حدّ { $limit } بايت.
stdlib.fetch.cache_limit_exceeded = تجاوزت الاستجابة المخبّأة «{ $name }» حدّ { $limit } بايت.
stdlib.fetch.io_failed = فشل الإجراء «{ $action }» على { $path }: { $details }.
stdlib.fetch.action.sync_cache = مزامنة ذاكرة fetch المخبّأة
stdlib.fetch.action.create_cache_dir = إنشاء دليل ذاكرة fetch المخبّأة
stdlib.fetch.action.open_cache_dir = فتح دليل ذاكرة fetch المخبّأة
stdlib.fetch.action.stat_cache = قراءة بيانات مدخل ذاكرة fetch المخبّأة
stdlib.fetch.action.open_cache_entry = فتح مدخل ذاكرة fetch المخبّأة

# تشخيصات مساعد الأوامر.
stdlib.command.location = الأمر «{ $command }» في القالب «{ $template }»
stdlib.command.spawn_failed = تعذّر تشغيل { $location }: { $details }.
stdlib.command.io_failed = فشل { $location }: { $details }.
stdlib.command.closed_input_early = أُغلق المدخل قبل اكتمال الكتابة إلى الأمر.
stdlib.command.broken_pipe = انقطعت الأنبوبة أثناء تنفيذ { $location }: { $details }.
stdlib.command.terminated_by_signal = أُنهي { $location } بإشارة.
stdlib.command.exited_with_status = انتهى { $location } بالحالة { $status }.
stdlib.command.output_limit_exceeded = تجاوز { $location } حدّ { $mode } البالغ { $limit } بايت للتدفّق { $stream }.
stdlib.command.timeout = تجاوز { $location } المهلة البالغة { $seconds } ثانية.
stdlib.command.exit_status_suffix = ‏(حالة الخروج { $status })
stdlib.command.signal_suffix = ‏(أُنهي بإشارة)
stdlib.command.shell.empty = يجب ألّا يكون أمر الصدفة فارغًا.
stdlib.command.grep.empty_pattern = يجب ألّا يكون نمط grep فارغًا.
stdlib.command.grep.flags_not_string = يجب أن تكون رايات grep سلاسل نصية.
stdlib.command.quote.invalid = تعذّر وضع { $arg } بين علامتي اقتباس: { $details }.
stdlib.command.quote.line_break = لا يمكن وضع المعاملات التي تتضمّن إرجاع أوّل السطر أو تغذية السطر بين علامتي اقتباس بأمان.
stdlib.command.input_undefined = قيمة المدخل غير معرّفة.
stdlib.command.tempfile.root_required = يلزم جذر مساحة العمل لإنشاء ملفات الأوامر المؤقتة.
stdlib.command.tempfile.create_failed = تعذّر إنشاء الملف المؤقت للأمر: { $details }.
stdlib.command.options.invalid_utf8 = يجب أن يكون مفتاح خيار الأمر بترميز UTF-8 صالح.
stdlib.command.option.mode_not_string = يجب أن يكون وضع الإخراج سلسلة نصية.
stdlib.command.options.invalid_type = يجب أن تكون خيارات الأمر كائنًا.
stdlib.command.output.mode_unsupported = وضع إخراج غير مدعوم: «{ $mode }».
stdlib.command.output.mode.capture = الالتقاط
stdlib.command.output.mode.streaming = التدفّق
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = ‏[netsuke::jinja::test_mode::unavailable] { $operation } غير متاح ضمن `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = ‏[netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = ‏[netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = يتوقّع shell_quote سلسلة نصية لكنه تلقّى { $kind }.
stdlib.shell.quote.control_character = لا يمكن وضع قيمة تتضمّن بايتاً صفرياً أو إرجاع أوّل السطر أو تغذية السطر بين علامتي اقتباس.
stdlib.shell.dialect_invalid = لهجة صدفة غير معروفة { $dialect }؛ المتوقّع أحد هذه: { $accepted }.
stdlib.shell.dialect_not_string = يجب أن يكون خيار dialect في shell سلسلة نصية، وتم تلقّي { $kind }.
stdlib.shell.join.not_sequence = يتوقّع shell_join تسلسلاً لكنه تلقّى { $kind }.
stdlib.shell.join.item_not_string = العنصر { $index } في shell_join نوعه { $kind } وليس سلسلة نصية.
stdlib.shell.join.limit = ‏[netsuke::jinja::shell::join_limit] سيتجاوز shell_join سقف مخرجات الترميز البالغ { $limit } بايت عند العنصر { $index }. اختصر التسلسل المدمج.
stdlib.shell.positional_option = ‏{ $filter } يتلقّى خياراته ككلمات مفتاحية؛ اكتب { $example }.

# تشخيصات مساعد المسارات.
stdlib.path.io.failed = فشل الإجراء «{ $action }» على { $path } ({ $label }).
stdlib.path.io.failed_with_detail = فشل الإجراء «{ $action }» على { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = فشل الإجراء «{ $action }» على { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = غير موجود
stdlib.path.io.permission_denied = رُفض الإذن
stdlib.path.io.already_exists = موجود سلفًا
stdlib.path.io.invalid_input = مدخل غير صالح
stdlib.path.io.invalid_data = بيانات غير صالحة
stdlib.path.io.timed_out = انتهت المهلة
stdlib.path.io.interrupted = قوطع
stdlib.path.io.would_block = سيؤدي إلى التعليق
stdlib.path.io.write_zero = كُتبت صفر بايت
stdlib.path.io.unexpected_eof = نهاية ملف غير متوقّعة
stdlib.path.io.broken_pipe = انقطاع الأنبوبة
stdlib.path.io.connection_refused = رُفض الاتصال
stdlib.path.io.connection_reset = أُعيد ضبط الاتصال
stdlib.path.io.connection_aborted = أُجهض الاتصال
stdlib.path.io.not_connected = غير متّصل
stdlib.path.io.addr_in_use = العنوان قيد الاستخدام
stdlib.path.io.addr_not_available = العنوان غير متاح
stdlib.path.io.out_of_memory = نفدت الذاكرة
stdlib.path.io.unsupported = غير مدعوم
stdlib.path.io.file_too_large = الملف أكبر من اللازم
stdlib.path.io.resource_busy = المورد مشغول
stdlib.path.io.executable_busy = الملف التنفيذي مشغول
stdlib.path.io.deadlock = تعطّل متبادل
stdlib.path.io.crosses_devices = يعبر حدود الأجهزة
stdlib.path.io.too_many_links = روابط أكثر من اللازم
stdlib.path.io.invalid_filename = اسم ملف غير صالح
stdlib.path.io.arg_list_too_long = قائمة المعاملات أطول من اللازم
stdlib.path.io.stale_handle = مقبض ملف شبكي قديم
stdlib.path.io.storage_full = مساحة التخزين ممتلئة
stdlib.path.io.not_seekable = لا يقبل تحديد الموضع
stdlib.path.io.network_down = الشبكة متوقّفة
stdlib.path.io.network_unreachable = تعذّر الوصول إلى الشبكة
stdlib.path.io.host_unreachable = تعذّر الوصول إلى المضيف
stdlib.path.io.other = خطأ إدخال/إخراج
stdlib.path.action.canonicalize = التقييس
stdlib.path.action.open_directory = فتح الدليل
stdlib.path.action.stat = قراءة البيانات
stdlib.path.action.read = القراءة
stdlib.path.action.open_file = فتح الملف
stdlib.path.with_suffix.empty_separator = يتطلّب with_suffix فاصلًا غير فارغ.
stdlib.path.relative_to.mismatch = المسار { $path } ليس نسبيًا إلى { $root }.
stdlib.path.expanduser.unsupported = توسيع ~ لمستخدم بعينه غير مدعوم.
stdlib.path.expanduser.no_home = تعذّر توسيع ~: لم يُضبط أي متغيّر بيئة لدليل المنزل.
stdlib.path.contents.file_too_large = تجاوز الملف '{ $path }' حدّ القراءة البالغ { $limit } بايت.
stdlib.path.contents.not_regular_file = الملف '{ $path }' ليس ملفًا عاديًا.
stdlib.path.contents.outside_workspace = الملف '{ $path }' خارج مساحة العمل؛ تقرأ مرشّحات قراءة الملفات داخل جذر مساحة العمل المُهيّأ فقط.
stdlib.path.contents.unsupported_encoding = ترميز غير مدعوم: «{ $encoding }».
stdlib.path.contents.utf8_decoder_stalled = تعذّر فك ترميز '{ $path }' بترميز UTF-8: توقّف وحدة فك الترميز.
stdlib.path.hash.unsupported_algorithm = خوارزمية تلبيد غير مدعومة: «{ $algorithm }».
stdlib.path.hash.unsupported_algorithm_legacy = خوارزمية تلبيد غير مدعومة: «{ $algorithm }» (فعّل الميزة «{ $feature }»).

# تشخيصات مساعدات المجموعات.
stdlib.collections.flatten.expected_sequence = توقّع flatten عناصر متتالية لكنه وجد { $kind }.
stdlib.collections.flatten.depth_limit = ‏flatten تجاوز حد عمق التداخل { $limit }.
stdlib.collections.flatten.item_limit = ‏flatten تجاوز حد العناصر المحتفظ بها { $limit }.
stdlib.collections.flatten.visit_limit = ‏flatten تجاوز حد زيارات الاجتياز { $limit }.
stdlib.collections.compact.not_sequence = يتطلّب compact تسلسلاً لكنه وجد { $kind }.
stdlib.collections.group_by.empty_attribute = يتطلّب group_by سمة غير فارغة.
stdlib.collections.group_by.unresolved = تعذّر على group_by إيجاد «{ $attr }» في عنصر من النوع { $kind }.
stdlib.collections.key.invalid_value = ‏{ $filter } رفض قيمة وسمها المحرك بأنها غير صالحة.
stdlib.collections.key.occurrence_limit = ‏{ $filter } رفض مفتاحًا لأن مخصص التجزئة البنيوية البالغ { $limit } من تكرارات القيمة قد استُنفد.
stdlib.collections.key.depth_limit = ‏{ $filter } رفض مفتاحًا متداخلًا أعمق من { $limit } مستوى.
stdlib.collections.key.byte_limit = ‏{ $filter } رفض مفتاحًا لأن مخصص التجزئة البنيوية البالغ { $limit } بايت قد استُنفد.

# تشخيصات مساعدات الزمن.
stdlib.time.offset.invalid = إزاحة now «{ $offset }» غير صالحة: المتوقّع «+HH:MM[:SS]» أو «Z».
stdlib.time.timedelta.overflow = فاض timedelta عند إضافة { $component }.
stdlib.time.label.weeks = أسابيع
stdlib.time.label.days = أيام
stdlib.time.label.hours = ساعات
stdlib.time.label.minutes = دقائق
stdlib.time.label.seconds = ثوانٍ
stdlib.time.label.milliseconds = أجزاء من الألف من الثانية
stdlib.time.label.microseconds = أجزاء من المليون من الثانية
stdlib.time.label.nanoseconds = أجزاء من المليار من الثانية

# تشخيصات مساعد which.
stdlib.which.not_found = ‏[netsuke::jinja::which::not_found] تعذّر العثور على الأمر «{ $command }» بعد فحص { $count } من مداخل PATH. معاينة: { $preview }
stdlib.which.not_found.hint.cwd_auto = ‏يبحث وضع auto فقط في الأدلة المسماة صراحةً في PATH.
stdlib.which.not_found.hint.cwd_always = ‏يبحث وضع always فقط في الدليل الحالي قبل الأدلة المسماة في PATH.
stdlib.which.not_found.hint.workspace = ‏للبحث التكراري في شجرة مساحة العمل، استخدم cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = ‏[netsuke::jinja::which::not_found] الأمر «{ $command }» في «{ $path }» غير موجود أو غير قابل للتنفيذ.
stdlib.which.args_error = ‏[netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = ‏<فارغ>
stdlib.which.path_entry.non_utf8 = يتضمّن المدخل رقم { $index } في PATH محارف ليست UTF-8؛ ويتطلّب Netsuke مسارات بترميز UTF-8.
stdlib.which.command.empty = يتطلّب which سلسلة نصية غير فارغة.
stdlib.which.cwd_mode.invalid = ‏يجب أن يكون cwd_mode هو 'auto' أو 'always' أو 'never' أو 'workspace-recursive'؛ ولكن القيمة هي '{ $mode }'.
stdlib.which.cwd.resolve_failed = تعذّر تحديد الدليل الحالي: { $details }.
stdlib.which.cwd.non_utf8 = يتضمّن الدليل الحالي أجزاءً ليست UTF-8.
stdlib.which.canonicalize_failed = تعذّر تقييس «{ $path }»: { $details }.
stdlib.which.is_executable = تعذّر التحقق ممّا إذا كان «{ $path }» قابلًا للتنفيذ: { $details }.
stdlib.which.canonicalize_non_utf8 = يتضمّن المسار المقيَّس أجزاءً ليست UTF-8.
stdlib.which.workspace_non_utf8 = يتضمّن مسار مساحة العمل أجزاءً ليست UTF-8 أثناء تحديد الأمر «{ $command }»: { $path }.
stdlib.which.walkdir_error = خطأ أثناء اجتياز مساحة العمل بحثًا عن الأمر: { $details }.

# تسجيل المكتبة القياسية.
stdlib.register.open_dir = تعذّر فتح الدليل الحالي لتسجيل stdlib.
stdlib.register.resolve_dir = تعذّر تحديد الدليل الحالي لتسجيل stdlib.
stdlib.register.dir_non_utf8 = يتضمّن الدليل الحالي أجزاءً ليست UTF-8: { $path }.

# تقارير الحالة لوضع الإخراج الميسّر.
status.state.pending = في الانتظار
status.state.running = قيد التنفيذ
status.state.done = مكتملة
status.state.failed = فاشلة
status.stage.label = المرحلة { $current }/{ $total }: { $description }
status.stage.summary = ‏[{ $state }] { $label }
status.stage.summary_with_task = ‏[{ $state }] { $label } ({ $task_progress })
status.task.progress_label = المهمة { $current }/{ $total }
status.task.progress_update = ‏{ $task }: { $description }
status.stage.manifest_ingestion = قراءة ملف البيانات
status.stage.initial_yaml_parsing = تحليل مستند YAML
status.stage.template_expansion = توسيع توجيهات القوالب
status.stage.final_rendering = فكّ سَلسَلة قيم ملف البيانات وعرضها
status.stage.ir_generation_validation = بناء رسم الاعتماديات والتحقق منه
status.stage.ninja_synthesis = تركيب خطة بناء Ninja
status.stage.ninja_synthesis_execute = تركيب خطة Ninja وتنفيذ { $tool }
status.stage.graph_rendering = عرض مخرج الرسم
status.stage.graph_rendering_with_tool = عرض { $tool }
status.complete = اكتمل { $tool }.
status.timing.summary_header = ملخّص الزمن حسب المرحلة:
status.timing.stage_line = ‏- { $label }: { $duration }
status.timing.total_line = الزمن الكلي لسلسلة المعالجة: { $duration }
status.tool.build = البناء
status.tool.clean = التنظيف
status.tool.graph = الرسم
status.tool.graph_html = الرسم (HTML)
status.tool.generate = التوليد
status.tool.help_targets = فهرس الأهداف

# نصوص عرض الرسم بصيغة HTML.
graph.html.title = رسم بناء Netsuke
graph.html.heading = رسم بناء Netsuke
graph.html.description = رسم بناء عرضه Netsuke
graph.html.outline.summary = الأهداف والاعتماديات (مخطّط نصي)
graph.html.outline.no_inputs = لا توجد مدخلات
graph.html.noscript.notice = ‏JavaScript معطّلة. المخطّط النصي أعلاه هو الرسم كاملًا، ويليه مصدر DOT.
graph.projection.edge_budget_exceeded = يتطلب إسقاط الرسم البياني { $required } من حواف التبعية إلى المخرجات، لكن الحد هو { $limit }.
graph.projection.byte_budget_exceeded = يتطلب إسقاط الرسم البياني نحو { $required } بايت، لكن الحد هو { $limit }.
graph.projection.reference_budget_exceeded = يتطلب إسقاط الرسم البياني { $required } من مراجع العُقد أو الأهداف الافتراضية، لكن الحد هو { $limit }.
graph.render.budget_exceeded = يحتاج أثر الرسم البياني المُصيَّر إلى { $required } بايت على الأقل، لكن الحد هو { $limit } بايت.

# البادئات الدلالية للإخراج الميسّر.
semantic.prefix.error = خطأ:
semantic.prefix.warning = تحذير:
semantic.prefix.success = نجاح:
semantic.prefix.info = معلومة:
semantic.prefix.timing = الزمن:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# أمثلة على صيغ الجمع للمترجمين.
# تستخدم العربية فئات CLDR الست: `zero` و`one` و`two` و`few` (3–10)
# و`many` (11–99) و`other`، ويتغيّر تمييز العدد بينها.
example.files_processed = { $count ->
    [zero] لم تُعالَج أي ملفات.
    [one] عولج ملف واحد.
    [two] عولج ملفان.
    [few] عولجت { $count } ملفات.
    [many] عولج { $count } ملفًا.
   *[other] عولج { $count } ملف.
}

example.errors_found = { $count ->
    [0] لم يُعثر على أي أخطاء.
    [one] عُثر على خطأ واحد.
    [two] عُثر على خطأين.
    [few] عُثر على { $count } أخطاء.
    [many] عُثر على { $count } خطأً.
   *[other] عُثر على { $count } خطأ.
}
manifest.budget.exceeded = ‏استُنفدت ميزانية موارد البيان أثناء { $stage } بعد بلوغ { $limit }.

cli.flag.env_allow_var.help = متغير البيئة المسموح به لمساعد env() في البيان.
cli.flag.env_block_var.help = متغير البيئة المحظور على مساعد env() في البيان.

# فحص ملف البيان (`netsuke check`).
cli.subcommand.check.about = افحص ملف البيان دون توليد بناء أو تشغيله.
cli.subcommand.check.long_about = افحص ملف البيان المحدد بحثًا عن تراكيب تُحلَّل نحويًا لكنها على الأرجح خاطئة أو غير آمنة أو غير قابلة للنقل أو ضارة بالتخزين المؤقت.
cli.subcommand.check.flag.rule.help = اضبط درجة خطورة قاعدة أو فئة، مكتوبة بالصيغة NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = درجة الخطورة التي تجعل النتائج تُفشل الأمر.
cli.subcommand.check.flag.limit.help = الحد الأقصى للنتائج المُبلَّغ عنها؛ القيمة 0 تُبلغ عنها جميعًا.
cli.subcommand.check.flag.explain.help = اطبع مرجع القواعد بدلًا من فحص ملف بيان.
check.threshold_exceeded = بلغت النتائج عتبة { $severity }: { $failing } من أصل { $reported } نتيجة مُبلَّغ عنها.
check.threshold_exceeded.help = أصلح النتائج المُبلَّغ عنها، أو عدّل ‎--rule، أو خفّف ‎--fail-on.
check.summary.counts = نتائج الفحص — أخطاء: { $errors }، تحذيرات: { $warnings }، إرشادات: { $advice }، مكبوتة: { $suppressed }.
check.summary.clean = لا توجد نتائج.
check.summary.truncated = { $shown ->
    [one] يجري عرض نتيجة واحدة؛ أسقط ‎--limit عدد { $omitted } نتيجة أخرى.
    [two] يجري عرض نتيجتين؛ أسقط ‎--limit عدد { $omitted } نتيجة أخرى.
    [few] يجري عرض { $shown } نتائج؛ أسقط ‎--limit عدد { $omitted } نتيجة أخرى.
    [many] يجري عرض { $shown } نتيجةً؛ أسقط ‎--limit عدد { $omitted } نتيجة أخرى.
   *[other] يجري عرض { $shown } نتيجة؛ أسقط ‎--limit عدد { $omitted } نتيجة أخرى.
}
check.rule.malformed = المُحدِّد { $selector } غير مكتوب بالصيغة NAME=SEVERITY.
check.rule.unknown = يسمي المُحدِّد { $name }، وهو ليس قاعدة ولا فئة.
check.rule.severity = يسمي المُحدِّد { $name } درجة الخطورة { $severity }؛ كان المتوقع إحدى القيم { $values }.
check.fail_on.invalid = عتبة إخفاق غير معروفة { $value }؛ كان المتوقع إحدى القيم { $values }.
check.source_index = تعذّرت فهرسة { $path } للتشخيص عند السطر { $line }: { $reason }.
status.tool.check = فحص

# رسائل اكتشاف الإعدادات التلقائي.
config.discovery.dangling_link = هدف الرابط الرمزي مفقود.
config.discovery.present_without_layer = الموجود قائم لكنه لم يوفّر أي طبقة إعدادات.
config.discovery.inspection_failed = تعذّر فحص الموجود.

# حلّ الصدفة الموثوق. رموز المحدّد معرّفات تشخيصية بحروف صغيرة؛ تُترجم النثرية المحيطة بها، وتحمل العناصر النائبة مقاطع يعرضها البرنامج تبقى كلماتها الداخلية معرّفات.
shell_selection.unknown = صدفة «{ $name }» ليست صدفة مدمجة ولا صدفة أعلنها المشغّل.
shell_selection.unsupported = الصدفة المدمجة «{ $name }» غير مدعومة على هذا المضيف.
shell_selection.unavailable = { $cause ->
    [search_path_unset] لم يُضبط PATH الموثوق، لذا يتعذّر حلّ الصدفة «{ $name }».
    [no_admissible] لا يوجد أي مدخل في PATH يمثل دليلًا مطلقًا مقبولًا، لذا يتعذّر حلّ الصدفة «{ $name }». مداخل PATH المتجاوَزة: { $skipped }.
    [not_on_search_path] الملف التنفيذي «{ $executable }» للصدفة «{ $name }» ليس في أي دليل PATH مقبول. مداخل PATH المتجاوَزة: { $skipped }. أول مدخل غير قابل للاستخدام: { $first_unusable }.
    [system_location_directory] موقع Windows PowerShell الموثوق للصدفة «{ $name }» غير متاح على هذا المضيف.
    [system_location_missing] الملف التنفيذي الموثوق الخاص بـ Windows PowerShell للصدفة «{ $name }» مفقود في { $expected }.
    [system_location_not_regular] مسار Windows PowerShell الموثوق للصدفة «{ $name }» ليس ملفًا عاديًا: { $expected }.
    [system_location_inspection] تعذّر فحص مسار Windows PowerShell الموثوق للصدفة «{ $name }».
    [missing] الملف التنفيذي «{ $executable }» للصدفة «{ $name }» غير موجود.
    [unusable] الملف التنفيذي «{ $executable }» للصدفة «{ $name }» غير قابل للتنفيذ: { $reason }.
    [unsafe_name] الملف التنفيذي «{ $executable }» للصدفة «{ $name }» ليس اسم ملف Windows آمنًا. مداخل PATH المتجاوَزة: { $skipped }.
   *[inspection] فشل فحص الملف التنفيذي للصدفة «{ $name }». مداخل PATH المتجاوَزة: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] تعريف الصدفة عند { $key } يسمّي «{ $name }»، وهي صدفة مدمجة.
    [duplicate] تعريف الصدفة عند { $key } يسمّي «{ $name }»، وقد أعلن تعريف سابق هذا الاسم.
   *[spelling] تعريف الصدفة عند { $key } يسمّي «{ $name }»، لكن ملفه التنفيذي ليس كتابة صالحة على هذا المضيف.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] قيمة { $variable } ليست Unicode صالحًا.
    [nul] قيمة { $variable } تحتوي على محرف NUL.
   *[empty] قيمة { $variable } فارغة.
}
shell_selection.environment.entry = { $fault ->
    [blank] المدخل { $index } من { $variable } فارغ بعد إزالة المسافات وعلامات الجدولة.
   *[malformed] المدخل { $index } من { $variable } ليس امتدادًا صالحًا.
}
shell_selection.help.registry = اختر صدفة مدمجة مدعومة على هذا المضيف ({ $builtins })، أو أعلن صدفة بمفتاح التهيئة [[shells]].
shell_selection.help.install = ثبّت البرنامج الذي تسمّيه الصدفة، أو وجّه التعريف إلى ملف تنفيذي مطلق بمفتاح التهيئة [[shells]].
shell_selection.help.environment = اسرد مداخل { $variable }، مرقّمة من الصفر، بالأمر: { $command }
