# منابع بومی‌سازی خط فرمان Netsuke.

runner.io.dyndep.retention = ‏ اعمال نگه‌داری dyndep تولیدشده در زیر ‏{ $path } ممکن نبود.
runner.io.dyndep.alias = مسیر dyndep تولیدشده { $path } یک پیوند نمادین یا نقطه اتصال است، یا پوشه نیست؛ آن را با یک پوشه واقعی جایگزین کنید.
runner.io.dyndep.open = باز کردن پوشه dyndep تولیدشده { $path } ناموفق بود.
runner.io.phony.inspect = ‏ بررسی وضعیت phony رزروشده در ‏{ $path } ممکن نبود.
runner.io.phony.reset = ‏ پاک‌کردن وضعیت phony رزروشده در ‏{ $path } ممکن نبود.
cli.about = ‏Netsuke مانیفست‌های YAML + Jinja را به طرح‌های ساخت Ninja ترجمه می‌کند.
cli.long_about = ‏Netsuke مانیفست‌های YAML + Jinja را به گراف‌های تکرارپذیر Ninja تبدیل می‌کند و Ninja را با پیش‌فرض‌های ایمن اجرا می‌کند.
cli.usage = { $usage }

# متن راهنمای گزینه‌های عمومی.
cli.flag.file.help = مسیر پرونده مانیفست Netsuke که باید به کار رود.
cli.flag.directory.help = چنان اجرا کن که گویی در این شاخه آغاز شده است.
cli.flag.config.help = مسیر یک پرونده پیکربندی، با نادیده‌گرفتن جست‌وجوی خودکار.
cli.flag.jobs.help = تعیین شمار کارهای موازی ساخت.
cli.flag.verbose.help = فعال‌کردن گزارش تشخیصی مفصل و خلاصهٔ زمان در پایان کار.
cli.flag.locale.help = برچسب زبان برای متن‌های خط فرمان (برای نمونه: en-US یا fa).
cli.flag.fetch_allow_scheme.help = طرح‌های URL افزوده که برای یاور fetch مجازند.
cli.flag.fetch_allow_host.help = نام میزبان‌هایی که هنگام فعال‌بودن ردّ پیش‌فرض مجازند.
cli.flag.fetch_block_host.help = نام میزبان‌هایی که همیشه مسدودند، حتی اگر جای دیگری مجاز باشند.
cli.flag.fetch_default_deny.help = ردّ همهٔ میزبان‌ها به‌صورت پیش‌فرض؛ تنها فهرست اعلام‌شده مجاز است.
cli.flag.trust_project_fetch_policy.help = اجازه دهید پیکربندی پروژه مجوزهای سیاست fetch را گسترش دهد.

cli.flag.manifest_evaluation_fuel.help = ‏محدود کردن دستورهای MiniJinja برای هر ارزیابی مانیفست.
cli.flag.manifest_fuel.help = ‏محدود کردن دستورهای MiniJinja در یک مانیفست.
cli.flag.manifest_rendered_value_bytes.help = ‏محدود کردن بایت‌های رندرشده در یک مقدار مانیفست.
cli.flag.manifest_rendered_manifest_bytes.help = ‏محدود کردن مجموع بایت‌های رندرشده در یک مانیفست.
cli.flag.manifest_source_bytes.help = ‏محدود کردن بایت‌های منبع قالب و ماکروهای مصرف‌شده برای هر مانیفست.
cli.flag.manifest_foreach_cardinality.help = ‏محدود کردن مقادیر پردازش‌شده در یک گسترش foreach.
cli.flag.manifest_expanded_entries.help = ‏محدود کردن هدف‌ها و کنش‌های گسترش‌یافته از یک مانیفست.
cli.flag.manifest_expanded_bytes.help = ‏محدود کردن بایت‌های نگه‌داشته‌شده توسط ورودی‌های ‎foreach گسترش‌یافته.
cli.flag.json.help = خروجی JSON خوانا برای ماشین تولید کن.
cli.flag.no_input.help = هرگز ورودی تعاملی نخوان.
cli.flag.color.help = سیاست خروجی رنگی (auto، always، never).
cli.flag.emoji.help = سیاست ایموجی (auto، always، never).
cli.flag.progress.help = سیاست نمایش پیشرفت (auto، always، never).
cli.flag.accessibility.help = سیاست خروجی دسترس‌پذیر (auto، on، off).
cli.flag.default_targets.help = هدف‌های پیش‌فرض ساخت هنگامی که هدفی مشخص نشده باشد.

# شرح زیرفرمان‌ها.
cli.subcommand.build.about = ساخت هدف‌های تعریف‌شده در مانیفست (پیش‌فرض).
cli.subcommand.build.long_about = ساخت هدف‌های خواسته‌شده؛ اگر هدفی داده نشود، هدف‌های پیش‌فرض مانیفست به کار می‌روند.
cli.subcommand.clean.about = حذف فرآورده‌های ساخت از راه Ninja.
cli.subcommand.clean.long_about = ساختن یک پروندهٔ موقت Ninja و سپس اجرای `ninja -t clean`.
cli.subcommand.graph.about = چاپ گراف وابستگی‌های ساخت. قالب پیش‌فرض DOT است.
cli.subcommand.graph.long_about = تصویرکردن مانیفست تجزیه‌شدهٔ Netsuke به یک گراف ساخت متعارف و نوشتن آن به شکل Graphviz DOT، یا با `--html` به شکل یک صفحهٔ HTML خودبسنده. برای نوشتن در پرونده از `--output <پرونده>` استفاده کنید؛ `-` در خروجی استاندارد می‌نویسد.
cli.subcommand.generate.about = تولید مانیفست Ninja بدون اجرای Ninja.
cli.subcommand.generate.long_about = نوشتن مانیفست Ninja تولیدشده در خروجی استاندارد یا در پرونده‌ای که با `--output` برگزیده می‌شود.
cli.subcommand.help.about = راهنمای سطح بالا یا راهنمای یک موضوع مشخص را چاپ کنید.
cli.subcommand.help.long_about = بدون موضوع، این با `--help` یکسان است. از `help targets` برای چاپ فهرست اهداف و اقدامات پرونده انتخاب‌شده استفاده کنید.

# Help catalogue headings and markers.
cli.help.actions_heading = اقدامات:
cli.help.targets_heading = اهداف:
cli.help.targets.about = فهرست کردن اهداف و اقدامات در پروندهٔ انتخاب‌شده.
cli.help.targets.flag.edges.help = یال‌های وابستگی و دستورالعمل‌های خام ساخت را در خروجی JSON بگنجانید.
cli.help.default_marker = پیش‌فرض
cli.help.conditional_marker = مشروط

# متن راهنمای گزینه‌های زیرفرمان build.
cli.subcommand.build.flag.targets.help = هدف‌هایی که باید ساخته شوند (در صورت نیامدن، پیش‌فرض‌های مانیفست به کار می‌روند).

# متن راهنمای گزینه‌های زیرفرمان graph.
cli.subcommand.graph.flag.html.help = نمایش گراف به شکل صفحهٔ HTML خودبسنده به‌جای قالب DOT.
cli.subcommand.graph.flag.output.help = نوشتن فرآوردهٔ گراف در پرونده؛ برای خروجی استاندارد از `-` استفاده کنید.

# متن راهنمای گزینه‌های زیرفرمان generate.
cli.subcommand.generate.flag.output.help = نوشتن مانیفست Ninja تولیدشده در پرونده به‌جای خروجی استاندارد.

# خطاهای اعتبارسنجی خط فرمان.
cli.validation.jobs.invalid_number = ‏{ $value } عدد معتبری نیست.
cli.validation.jobs.out_of_range = شمار کارها باید میان { $min } و { $max } باشد.
cli.validation.scheme.empty = طرح نباید تهی باشد.
cli.validation.scheme.invalid_start = طرح «{ $scheme }» باید با یک حرف ASCII آغاز شود.
cli.validation.scheme.invalid = طرح نامعتبر: «{ $scheme }».
cli.validation.locale.empty = برچسب زبان نباید تهی باشد.
cli.validation.locale.invalid = برچسب زبان نامعتبر: «{ $locale }».
cli.validation.color.invalid = سیاست رنگ نامعتبر: «{ $value }». مقادیر معتبر: auto، always، never.
cli.validation.emoji.invalid = سیاست ایموجی نامعتبر: «{ $value }». مقادیر معتبر: auto، always، never.
cli.validation.progress.invalid = سیاست پیشرفت نامعتبر: «{ $value }». مقادیر معتبر: auto، always، never.
cli.validation.accessibility.invalid = سیاست دسترس‌پذیری نامعتبر: «{ $value }». مقادیر معتبر: auto، on، off.
cli.validation.config.expected_object = انتظار می‌رفت مقادیر خط فرمان به یک شیء تبدیل شوند، اما { $value } به دست آمد.

# پیام‌های خطای Clap.
clap-error-missing-argument = آرگومان الزامی ارائه نشده است: { $argument }
clap-error-missing-subcommand = زیرفرمان وجود ندارد. گزینه‌های در دسترس: { $valid_subcommands }
clap-error-unknown-argument = آرگومان ناشناخته: { $argument }
clap-error-invalid-value = مقدار نامعتبر برای { $argument }: { $value }
clap-error-too-many-values = مقدار غیرمنتظره برای { $argument }: { $value }
clap-error-invalid-subcommand = زیرفرمان ناشناخته: { $subcommand }
# یادداشت: عبارت value-validation از invalid-value متمایز است تا خطای
# اعتبارسنج‌های سفارشی (ErrorKind::ValueValidation) از ناسازگاری نوع
# (ErrorKind::InvalidValue) بازشناخته شود.
clap-error-value-validation = اعتبارسنجی { $argument } ناکام ماند: { $value }
clap-error-invalid-utf8 = در یک یا چند آرگومان UTF-8 نامعتبر شناسایی شد.

# خطاها و بافتار زمان اجرا.
runner.manifest.not_found = مانیفست «{ $manifest_name }» در { $directory } یافت نشد.
runner.manifest.not_found.help = از وجود مانیفست مطمئن شوید یا `--file` را با مسیر درست بدهید.
runner.manifest.path_missing_name = مسیر مانیفست «{ $path }» نام پرونده ندارد.
cli.file.non_utf8 = مسیر مانیفست «{ $path }» ‏UTF-8 معتبر نیست.
runner.manifest.directory_label = شاخهٔ `{ $directory }`
runner.manifest.current_directory_label = شاخهٔ کنونی
runner.manifest.default_not_declared = پیش‌فرض مانیفست «{ $default }» نام یک کنش یا هدف اعلام‌شده نیست.
runner.context.network_policy = ساخت سیاست شبکه ممکن نشد.
runner.context.load_manifest = بارگذاری مانیفست از { $path } ممکن نشد.
runner.context.build_graph = ساخت گراف از روی مانیفست ممکن نشد.
runner.context.generate_ninja = تولید مانیفست Ninja ممکن نشد.
runner.context.render_graph = نمایش فرآوردهٔ گراف ممکن نشد.
runner.help.targets_edges_require_json = گزینهٔ --edges به --json در سطح اصلی نیاز دارد.
runner.ninja.spawn_failed = اجرای برنامهٔ Ninja با نشانی `{ $program }` ممکن نشد.
runner.ninja.spawn_failed.help = ‏Ninja را نصب کنید و مطمئن شوید `{ $program }` اجراپذیر است، یا NETSUKE_NINJA را به نشانی یک پروندهٔ اجراپذیر Ninja تنظیم کنید.
runner.ninja.build_failed = ‏Ninja یک شکست ساخت گزارش داد { $status }.
runner.ninja.tool_failed = ابزار Ninja با نام `{ $tool }` شکستی گزارش داد { $status }.

runner.io.create_temp_file = ساخت پروندهٔ موقت Ninja ممکن نشد.
runner.io.write_temp_ninja = نوشتن در پروندهٔ موقت Ninja ممکن نشد.
runner.io.flush_temp_ninja = تخلیهٔ میان‌گیر پروندهٔ موقت Ninja ممکن نشد.
runner.io.sync_temp_ninja = همگام‌سازی پروندهٔ موقت Ninja ممکن نشد.
runner.io.create_parent_dir = ساخت شاخهٔ والد { $path } ممکن نشد.
runner.io.create_ninja_file = ساخت پروندهٔ Ninja در { $path } ممکن نشد.
runner.io.write_ninja_file = نوشتن در پروندهٔ Ninja در { $path } ممکن نشد.
runner.io.flush_ninja_file = تخلیهٔ میان‌گیر پروندهٔ Ninja در { $path } ممکن نشد.
runner.io.sync_ninja_file = همگام‌سازی پروندهٔ Ninja در { $path } ممکن نشد.
runner.io.open_ambient_dir = گشودن شاخهٔ پیرامون ممکن نشد.
cli.directory.non_utf8 = ‏ مسیر شاخهٔ کاری UTF-8 معتبر نیست. ({ $path })
runner.io.no_existing_ancestor = برای { $path } هیچ شاخهٔ والد موجودی نیست.
runner.io.derive_relative_path = استخراج مسیر نسبی Ninja ممکن نشد.
runner.io.non_utf8_path = مسیرهایی که UTF-8 نیستند پشتیبانی نمی‌شوند (مسیر: { $path }).
runner.io.write_stdout = نوشتن مانیفست Ninja در خروجی استاندارد ممکن نشد.
runner.io.flush_stdout = تخلیهٔ میان‌گیر خروجی استاندارد ممکن نشد.
runner.io.dyndep.create_dir = ‏ ایجاد پوشهٔ dyndep در ‏{ $path } ممکن نبود.
runner.io.dyndep.read = ‏ خواندن فایل dyndep تولیدشده در ‏{ $path } ممکن نبود.
runner.io.dyndep.write = ‏ نوشتن فایل dyndep تولیدشده در ‏{ $path } ممکن نبود.
runner.io.dyndep.rename = ‏ نهایی‌کردن فایل dyndep تولیدشده در ‏{ $path } ممکن نبود.
runner.io.dyndep.corrupt = ‏ فایل dyndep تولیدشده در ‏{ $path } با محتوای مورد انتظار مطابقت ندارد؛ فقط همان فایل را حذف کنید و دوباره تلاش کنید.
runner.io.dyndep.temp_collisions = ‏ پس از برخوردهای مکرر نام‌ها، ایجاد فایل موقت و یکتای dyndep برای ‏{ $path } ممکن نشد.
runner.io.dyndep.too_large = ‏ فایل dyndep تولیدشده در ‏{ $path } از حدّ تأیید ‏{ $limit } بایت فراتر می‌رود.

# تشخیص‌های مانیفست.
manifest.parse = تجزیهٔ مانیفست ناکام ماند.
manifest.schema_version.missing = ‏ [netsuke::manifest::schema_version] مانیفست باید 'netsuke_version' را اعلام کند.
manifest.schema_version.invalid = ‏ [netsuke::manifest::schema_version] 'netsuke_version' باید یک نسخهٔ انتشار معنایی به‌شکل MAJOR.MINOR.0 باشد.
manifest.schema_version.unsupported = ‏ [netsuke::manifest::schema_version] { $name } طرح‌وارهٔ مانیفست { $declared } را اعلام می‌کند، اما Netsuke از طرح‌وارهٔ { $supported } پشتیبانی می‌کند.
manifest.schema_version.help = نسخهٔ انتشار دقیق طرح‌وارهٔ پشتیبانی‌شده را به‌شکل MAJOR.MINOR.0 و بدون فرادادهٔ پیش‌انتشار یا ساخت اعلام کنید.
manifest.structure_error = خطای ساختاری مانیفست در { $name }: { $details }
manifest.yaml.parse = خطای تجزیهٔ YAML در سطر { $line }، ستون { $column }: { $details }
manifest.yaml.label = ‏YAML نامعتبر
manifest.yaml.hint.tabs = ‏YAML نویسهٔ تب را نمی‌پذیرد؛ برای تورفتگی از فاصله استفاده کنید.
manifest.yaml.hint.list_item = عضوهای فهرست YAML باید با «-» آغاز شوند و تورفتگی درست داشته باشند.
manifest.yaml.hint.expected_colon = این شبیه یک مدخل نگاشت است؛ «:» بعد از کلید جا افتاده است.
manifest.yaml.hint.mapping_values = نگاشت‌های YAML پس از «:» به یک مقدار (یا بلوک تودرتو) نیاز دارند.
manifest.yaml.hint.invalid_token = نشانهٔ YAML نامعتبر یا نابه‌جاست.
manifest.yaml.hint.escape = ممیزهای وارونه را بگریزانید یا دنباله‌های گریز نامعتبر را بردارید.
manifest.env.missing = یک متغیر محیطی الزامی تنظیم نشده است.
manifest.env.invalid_utf8 = یک متغیر محیطی دربردارندهٔ UTF-8 نامعتبر است.
manifest.env.blocked = دسترسی به یک متغیر محیطی مسدود شده است.
manifest.env.args_error = ‏[netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = مقدار default در env باید رشته باشد، اما { $kind } دریافت شد.
manifest.vars.not_object = ‏`vars` در مانیفست باید نگاشت یا شیء باشد.
manifest.vars.reserved_name = کلید `vars` با نام '{ $name }' در مانیفست برای یک کمک‌کننده داخلی قالب رزرو شده است؛ نام متغیر را تغییر دهید.
manifest.overlay.name_collision = ‏[netsuke::manifest::overlay::collision] هم‌پوشانی قالب '{ $name }' با فضای نام { $kind } تعارض دارد؛ نام هم‌پوشانی را تغییر دهید.
manifest.read_failed = خواندن مانیفست از { $path } ممکن نشد.
manifest.resolve_workspace_root = تعیین ریشهٔ فضای کاری ممکن نشد.
manifest.workspace_non_utf8 = مسیر ریشهٔ فضای کاری «{ $path }» ‏UTF-8 معتبر نیست.
manifest.path_non_utf8 = مسیر مانیفست «{ $manifest }» ‏UTF-8 معتبر نیست: { $path }.
manifest.path_missing_name = مسیر مانیفست «{ $path }» نام پرونده ندارد.
manifest.open_workspace_failed = گشودن فضای کاری { $workspace } برای مانیفست { $manifest } ممکن نشد.
manifest.foreach.not_iterable = عبارت `foreach` پیمایش‌پذیر نیست.
manifest.foreach.serialise_item = تبدیل عضو `foreach` به داده‌های پیاپی ممکن نشد.
manifest.when.empty = عبارت `when` نباید تهی باشد.
manifest.when.eval_error = ارزیابی عبارت `when` «{ $expr }» ممکن نشد.
manifest.when.template_error = نمایش قالب `when` «{ $expr }» ممکن نشد.
manifest.target.vars_not_object = ‏`vars` هدف باید شیء باشد، اما { $value } به دست آمد.
manifest.vars.entry_not_object = مدخل `vars` مانیفست باید شیء باشد.
manifest.field_not_string = میدان «{ $field }» باید رشته باشد.
manifest.expression.parse_error = تجزیهٔ عبارت { $name } ممکن نشد.
manifest.expression.eval_error = ارزیابی عبارت { $name } ممکن نشد.

# تشخیص‌های ماکروهای مانیفست.
manifest.macro.signature_missing_identifier = امضای ماکرو شناسه ندارد.
manifest.macro.signature_missing_params = امضای ماکرو پارامتر ندارد.
manifest.macro.compile_failed = ترجمهٔ ماکروی { $name } ممکن نشد.
manifest.macro.sequence_invalid = ماکروها باید به شکل نگاشتی از نام‌ها به قالب‌ها تعریف شوند.
manifest.macro.register_failed = ثبت ماکروهای مانیفست ممکن نشد.
manifest.macro.not_initialised = محیط ماکروها راه‌اندازی نشده است.
manifest.macro.caller_invalid = فراخوانندهٔ ماکرو باید رشته باشد.
manifest.macro.template_load_failed = بارگذاری قالب ماکرو ممکن نشد.
manifest.macro.init_failed = راه‌اندازی محیط ماکروها ممکن نشد.
manifest.macro.missing = ماکروی { $name } وجود ندارد.
manifest.macro.call_block_order_hint = یک بلوک فراخوانی به جایگزین سراسری ماکرو رسید. ماکروی فراخوانی‌شده‌ای را که بعداً تعریف می‌شود پیش از ماکروی فراخواننده قرار دهید. بازچینش نمی‌تواند بلوک فراخوانی‌ای را که از عبارت `when` می‌رسد درست کند؛ در آن مسیر از آن پرهیز کنید.

# خطاهای الگوهای glob در مانیفست.
manifest.glob.unmatched_brace = الگوی glob نامعتبر «{ $pattern }»: نویسهٔ «{ $character }» در جایگاه { $position } جفت ندارد.
manifest.glob.invalid_pattern = الگوی glob نامعتبر «{ $pattern }»: { $detail }.
manifest.glob.unknown_pattern_error = خطای الگوی ناشناخته.
manifest.glob.io_failed = ‏glob برای «{ $pattern }» ناکام ماند: { $detail }.
manifest.glob.unknown_io_error = خطای ورودی/خروجی ناشناخته.
manifest.command_list_empty = فیلد «command» نباید خالی باشد: یک رشتهٔ فرمان یا فهرستی ناتهی ارائه دهید.
manifest.command_isolation_recipe = فیلد «command_isolation» به دستوری با فهرست فرمان‌ها نیاز دارد.
manifest.command_isolation_scalar = ‏«command_isolation: isolated» به فهرست فرمان‌ها نیاز دارد.
manifest.console_dependency_only = ورودی‌هایی که فقط وابستگی‌ها را اعلام می‌کنند نمی‌توانند مخزن کنسول را انتخاب کنند.

# خطاهای بازنمایی میانی.
ir.rule_not_found = قاعدهٔ «{ $rule }» که هدف «{ $target }» به آن ارجاع می‌دهد یافت نشد.
ir.multiple_rules = هدف «{ $target }» باید تنها به یک قاعده ارجاع دهد، اما { $rules } به دست آمد.
ir.multiple_rules_truncated = ‏هدف «{ $target }» باید تنها به یک قاعده ارجاع دهد؛ { $rules } دریافت شد و { $omitted ->
    [one] ‏{ $omitted } نام دیگر.
   *[other] ‏{ $omitted } نام دیگر.
}
ir.empty_rule = هدف «{ $target }» باید به یک قاعده ارجاع دهد.
ir.duplicate_outputs = خروجی‌های تکراری یافت شد: { $outputs }.
ir.circular_dependency = وابستگی چرخه‌ای یافت شد: { $cycle }.
ir.action_serialisation = تبدیل کنش به داده‌های پیاپی ممکن نشد: { $details }.
ir.invalid_command = درج نامعتبر در فرمان: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = نشانگر دستور ساخت در ناحیهٔ محافظت‌شدهٔ پوسته
ir.invalid_command_reason.marker_in_here_string = نشانگر دستور ساخت در رشتهٔ ⁦here-string⁩ در ⁦PowerShell⁩
ir.invalid_command_reason.marker_in_raw_argument = نشانگر دستور ساخت در آرگومان‌های خام فرمان بومی
ir.invalid_command_reason.escape_before_marker = دنبالهٔ گریز پیش از نشانگر دستور ساخت
ir.invalid_command_reason.unsupported_marker_position = نشانگر دستور ساخت در موقعیت پشتیبانی‌نشدهٔ متن مبدأ
ir.invalid_command_reason.unmatched_backtick = نقل‌قول معکوس بدون جفت
ir.invalid_command_reason.unparseable_command = نحو پوستهٔ تجزیه‌ناپذیر
ir.invalid_command_reason.ambiguous_ansi_c_quote = رشتهٔ نقل‌قول‌شدهٔ ⁦ANSI-C⁩ دارای دنبالهٔ گریز
ir.heredoc_delimiter_reason.missing_delimiter = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: جداکنندهٔ مفقود
ir.heredoc_delimiter_reason.unclosed_quote = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: نقل‌قول بسته‌نشده
ir.heredoc_delimiter_reason.trailing_backslash = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: ممیز وارون در انتها
ir.heredoc_delimiter_reason.line_continuation = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: ادامهٔ خط
ir.heredoc_delimiter_reason.unsupported_expansion = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: بسط
ir.heredoc_delimiter_reason.unsupported_command_substitution = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: جایگزینی فرمان
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = نحو جداکنندهٔ ⁦heredoc⁩ پشتیبانی نمی‌شود: جداکنندهٔ رندرشده
ir.heredoc_boundary_reason.foreign_frame = مرز ⁦heredoc⁩ پشتیبانی نمی‌شود: اعلان و خط فرمان در ناحیه‌های متفاوت قرار دارند
ir.heredoc_boundary_reason.backtick_newline = مرز ⁦heredoc⁩ پشتیبانی نمی‌شود: خط جدید در جایگزینی فرمان
ir.heredoc_boundary_reason.arithmetic_newline = مرز ⁦heredoc⁩ پشتیبانی نمی‌شود: خط جدید در بسط حسابی
ir.heredoc_boundary_reason.parameter_expansion_newline = مرز ⁦heredoc⁩ پشتیبانی نمی‌شود: خط جدید در بسط پارامتر
ir.unplaced_case = جایگزینی فرمان پشتیبانی‌نشده: 'case' بیرون از موقعیت فرمان شناخته‌شده (آن را نخست در جایگزینی، پس از یک جداکننده یا در آغاز گروه آکولاد بنویسید).
ir.ambiguous_substitution_boundary = مرز مبهم جایگزینی فرمان در نویسه { $position }؛ پرانتز بستن جایگزینی را از '#' بعدی جدا کنید.
ir.unfinished_power_shell_region = ورودی { $entry } فهرست فرمان PowerShell درون { $region } پایان می‌یابد؛ محدوده را ببندید یا ورودی را با ورودی بعدی ادغام کنید.
ir.recipe_expansion_budget_exceeded = ‏گسترش دستور از بودجهٔ بایتی مانیفست در حد { $limit } فراتر رفت.

# خطاهای تولید پرونده‌های Ninja.
ninja_gen.missing_action = کنش «{ $id }» که یک یال ساخت به آن ارجاع می‌دهد وجود ندارد.
ninja_gen.invalid_action_id = شناسه کنش '{ $id }' نام قاعده معتبر Ninja نیست؛ شناسه‌ها باید غیرخالی باشند و فقط از حروف و ارقام ASCII و '_'، '.' و '-' استفاده کنند.
ninja_gen.reserved_action_id = شناسه کنش '{ $id }' با قاعده توکار Ninja همنام است؛ کلید کنش دیگری انتخاب کنید.
ninja_gen.console_dependency_only = ‏یال ساخت «{ $output }» نمی‌تواند مخزن کنسول را انتخاب کند، زیرا کنش آن فقط شامل وابستگی‌هاست.
ninja_gen.console_pool_conflict = ‏یال ساخت «{ $output }» مخزن کنسول را انتخاب می‌کند، اما کنش آن مخزن سفارشی «{ $pool }» را درخواست می‌کند.
ninja_gen.format = قالب‌بندی خروجی مانیفست Ninja ممکن نشد.
ninja_gen.dyndep_files_required = ‏ این ساخت به بستهٔ تولیدشدهٔ Ninja نیاز دارد؛ از `netsuke build`، `netsuke clean` یا `netsuke generate` استفاده کنید تا فایل‌های dyndep ایجاد شوند.
ninja_gen.reserved_output_path = ‏ مسیر '{ $path }' برای وضعیت ساخت تولید‌شده Netsuke رزرو شده است.
ninja_gen.unsupported_path_character = ‏ مسیر '{ $path }' شامل نویسهٔ مسیر پشتیبانی‌نشدهٔ Ninja یعنی '{ $character }' است.
ninja_gen.progress.inline = ‏ساخت { $name }
ninja_gen.progress.command_list = { $count ->
    [one] ‏ساخت { $name } ({ $count } فرمان)
   *[other] ‏ساخت { $name } ({ $count } فرمان)
}

# اعتبارسنجی الگوهای میزبان.
host_pattern.empty = الگوی میزبان نباید تهی باشد.
host_pattern.contains_scheme = الگوی میزبان «{ $pattern }» نباید طرح URL داشته باشد.
host_pattern.contains_slash = الگوی میزبان «{ $pattern }» نباید «/» داشته باشد.
host_pattern.missing_suffix = الگوی میزبان «{ $pattern }» باید پس از «*.» پسوند داشته باشد.
host_pattern.empty_label = الگوی میزبان «{ $pattern }» برچسبی تهی دارد.
host_pattern.invalid_chars = الگوی میزبان «{ $pattern }» نویسه‌های نامعتبر دارد.
host_pattern.invalid_label_edge = برچسب‌های الگوی میزبان «{ $pattern }» نباید با «-» آغاز یا پایان یابند.
host_pattern.label_too_long = الگوی میزبان «{ $pattern }» برچسبی بلندتر از ۶۳ نویسه دارد.
host_pattern.too_long = الگوی میزبان «{ $pattern }» از مرز ۲۵۵ نویسه فراتر می‌رود.

# سیاست شبکه.
network_policy.scheme.empty = طرح نباید تهی باشد.
network_policy.scheme.invalid = طرح «{ $scheme }» نویسه‌های نامعتبر دارد.
network_policy.allowlist.empty = فهرست میزبان‌های مجاز نباید تهی باشد.
network_policy.scheme.not_allowed = طرح «{ $scheme }» مجاز نیست.
network_policy.missing_host = نشانی URL میزبان ندارد.
network_policy.host.blocked = میزبان «{ $host }» بر پایهٔ سیاست مسدود است.
network_policy.host.not_allowlisted = میزبان «{ $host }» در فهرست مجاز نیست.

# پیکربندی کتابخانهٔ استاندارد.
stdlib.config.default_fetch_cache_invalid = مسیر پیش‌فرض نهانگاه fetch باید نسبی باشد.
stdlib.config.default_which_cache_invalid = ظرفیت پیش‌فرض نهانگاه which باید مثبت باشد.
stdlib.config.workspace_root_absolute = مسیر ریشهٔ فضای کاری باید مطلق باشد.
stdlib.config.file_read_limit_positive = کران خواندن پرونده باید مثبت باشد.
stdlib.config.fetch_response_limit_positive = کران پاسخ fetch باید مثبت باشد.
stdlib.config.command_output_limit_positive = کران ضبط خروجی فرمان‌ها باید مثبت باشد.
stdlib.config.command_stream_limit_positive = کران جریان فرمان‌ها باید مثبت باشد.
stdlib.config.which_cache_capacity_positive = ظرفیت نهانگاه which باید مثبت باشد.
stdlib.config.skip_dir_empty = مدخل‌های شاخه‌های نادیده‌گرفته‌شده نباید تهی باشند.
stdlib.config.skip_dir_navigation = مدخل‌های شاخه‌های نادیده‌گرفته‌شده نباید «..» داشته باشند.
stdlib.config.skip_dir_separator = مدخل‌های شاخه‌های نادیده‌گرفته‌شده نباید جداکنندهٔ مسیر داشته باشند.
stdlib.config.fetch_cache_empty = مسیر نهانگاه fetch نباید تهی باشد.
stdlib.config.fetch_cache_not_relative = مسیر نهانگاه fetch باید نسبی باشد، اما { $path } به دست آمد.
stdlib.config.fetch_cache_escapes = مسیر نهانگاه fetch نباید از فضای کاری بیرون رود: { $path }.
stdlib.config.open_workspace_root = گشودن شاخهٔ کنونی به‌عنوان ریشهٔ فضای کاری stdlib ممکن نشد.
stdlib.config.resolve_cwd = تعیین شاخهٔ کنونی به‌عنوان ریشهٔ فضای کاری stdlib ممکن نشد.
stdlib.config.cwd_non_utf8 = شاخهٔ کنونی بخش‌هایی دارد که UTF-8 نیستند: { $path }.

# تشخیص‌های یاور fetch.
stdlib.fetch.url_invalid = نشانی URL نامعتبر «{ $url }»: { $details }.
stdlib.fetch.disallowed = نشانی URL «{ $url }» مجاز نیست: { $details }.
stdlib.fetch.failed = گرفتن «{ $url }» ممکن نشد: { $details }.
stdlib.fetch.redirect_loop = حلقهٔ تغییر مسیر در «{ $url }» شناسایی شد.
stdlib.fetch.redirect_limit_exceeded = گرفتن «{ $url }» از کران { $limit } تغییر مسیر فراتر رفت.
stdlib.fetch.redirect_location_invalid = مکان تغییر مسیر نامعتبر «{ $location }» از «{ $url }»: { $details }.
stdlib.fetch.redirect_disallowed = نشانی تغییر مسیر «{ $url }» مجاز نیست: { $details }.
stdlib.fetch.redirect_location_missing = پاسخ تغییر مسیر از «{ $url }» سرصفحهٔ Location را ندارد.
stdlib.fetch.cache_read_failed = خواندن مدخل نهانگاه «{ $name }» ممکن نشد: { $details }.
stdlib.fetch.cache_open_failed = گشودن مدخل نهانگاه «{ $name }» ممکن نشد: { $details }.
stdlib.fetch.response_read_failed = خواندن پاسخ از «{ $url }» ممکن نشد: { $details }.
stdlib.fetch.response_buffer_overflow = سرریز میان‌گیر هنگام خواندن «{ $url }».
stdlib.fetch.cache_write_failed = نوشتن نهانگاه برای «{ $url }» ممکن نشد: { $details }.
stdlib.fetch.response_limit_exceeded = پاسخ «{ $url }» از کران { $limit } بایت فراتر رفت.
stdlib.fetch.cache_limit_exceeded = پاسخ نهان‌شدهٔ «{ $name }» از کران { $limit } بایت فراتر رفت.
stdlib.fetch.io_failed = کنش «{ $action }» برای { $path } ناکام ماند: { $details }.
stdlib.fetch.action.sync_cache = همگام‌سازی نهانگاه fetch
stdlib.fetch.action.create_cache_dir = ساخت شاخهٔ نهانگاه fetch
stdlib.fetch.action.open_cache_dir = گشودن شاخهٔ نهانگاه fetch
stdlib.fetch.action.stat_cache = خواندن مشخصات مدخل نهانگاه fetch
stdlib.fetch.action.open_cache_entry = گشودن مدخل نهانگاه fetch

# تشخیص‌های یاور فرمان‌ها.
stdlib.command.location = فرمان «{ $command }» در قالب «{ $template }»
stdlib.command.spawn_failed = راه‌اندازی { $location } ممکن نشد: { $details }.
stdlib.command.io_failed = ‏{ $location } ناکام ماند: { $details }.
stdlib.command.closed_input_early = ورودی پیش از پایان نوشتن به فرمان بسته شد.
stdlib.command.broken_pipe = گسست لوله هنگام اجرای { $location }: { $details }.
stdlib.command.terminated_by_signal = ‏{ $location } با یک سیگنال پایان یافت.
stdlib.command.exited_with_status = ‏{ $location } با وضعیت { $status } پایان یافت.
stdlib.command.output_limit_exceeded = ‏{ $location } از کران { $mode } برابر { $limit } بایت برای { $stream } فراتر رفت.
stdlib.command.timeout = ‏{ $location } از مهلت { $seconds } ثانیه فراتر رفت.
stdlib.command.exit_status_suffix = ‏(وضعیت خروج { $status })
stdlib.command.signal_suffix = ‏(با سیگنال پایان یافت)
stdlib.command.shell.empty = فرمان پوسته نباید تهی باشد.
stdlib.command.grep.empty_pattern = الگوی grep نباید تهی باشد.
stdlib.command.grep.flags_not_string = پرچم‌های grep باید رشته باشند.
stdlib.command.quote.invalid = نهادن { $arg } میان گیومه ممکن نشد: { $details }.
stdlib.command.quote.line_break = آرگومان‌هایی که بازگشت به ابتدای خط یا شکست سطر دارند به‌شکل ایمن میان گیومه نمی‌گنجند.
stdlib.command.input_undefined = مقدار ورودی تعریف نشده است.
stdlib.command.tempfile.root_required = ساخت پرونده‌های موقت فرمان به ریشهٔ فضای کاری نیاز دارد.
stdlib.command.tempfile.create_failed = ساخت پروندهٔ موقت فرمان ممکن نشد: { $details }.
stdlib.command.options.invalid_utf8 = کلید گزینهٔ فرمان باید UTF-8 معتبر باشد.
stdlib.command.option.mode_not_string = حالت خروجی باید رشته باشد.
stdlib.command.options.invalid_type = گزینه‌های فرمان باید شیء باشند.
stdlib.command.output.mode_unsupported = حالت خروجی پشتیبانی‌نشده: «{ $mode }».
stdlib.command.output.mode.capture = ضبط
stdlib.command.output.mode.streaming = جریان
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = ‏[netsuke::jinja::test_mode::unavailable] { $operation } در `netsuke test` در دسترس نیست.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = ‏[netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = ‏[netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = ‏shell_quote یک رشته انتظار داشت اما { $kind } دریافت کرد.
stdlib.shell.quote.control_character = مقداری که شامل بایت صفر، بازگشت به ابتدای خط یا شکست سطر باشد را نمی‌توان میان گیومه گذاشت.
stdlib.shell.dialect_invalid = لهجهٔ پوستهٔ ناشناخته { $dialect }؛ یکی از { $accepted } انتظار می‌رفت.
stdlib.shell.dialect_not_string = گزینه dialect در shell باید رشته باشد، اما { $kind } دریافت شد.
stdlib.shell.join.not_sequence = ‏shell_join یک دنباله انتظار داشت اما { $kind } دریافت کرد.
stdlib.shell.join.item_not_string = آیتم { $index } در shell_join از نوع { $kind } است، نه رشته.
stdlib.shell.join.limit = ‏[netsuke::jinja::shell::join_limit] shell_join از سقف { $limit } بایتی خروجی کدگذاری‌شده در آیتم { $index } فراتر می‌رود. دنبالهٔ به‌هم‌پیوسته را کوتاه کنید.
stdlib.shell.positional_option = ‏{ $filter } گزینه‌های خود را به‌صورت کلیدواژه می‌گیرد؛ { $example } بنویسید.

# تشخیص‌های یاور مسیرها.
stdlib.path.io.failed = کنش «{ $action }» برای { $path } ناکام ماند ({ $label }).
stdlib.path.io.failed_with_detail = کنش «{ $action }» برای { $path } ناکام ماند: { $detail }.
stdlib.path.io.failed_with_label_and_detail = کنش «{ $action }» برای { $path } ناکام ماند ({ $label }): { $detail }.
stdlib.path.io.not_found = یافت نشد
stdlib.path.io.permission_denied = دسترسی رد شد
stdlib.path.io.already_exists = از پیش هست
stdlib.path.io.invalid_input = ورودی نامعتبر
stdlib.path.io.invalid_data = دادهٔ نامعتبر
stdlib.path.io.timed_out = مهلت به سر رسید
stdlib.path.io.interrupted = گسسته شد
stdlib.path.io.would_block = سبب انسداد می‌شد
stdlib.path.io.write_zero = صفر بایت نوشته شد
stdlib.path.io.unexpected_eof = پایان نابه‌هنگام پرونده
stdlib.path.io.broken_pipe = گسست لوله
stdlib.path.io.connection_refused = اتصال رد شد
stdlib.path.io.connection_reset = اتصال بازنشانی شد
stdlib.path.io.connection_aborted = اتصال لغو شد
stdlib.path.io.not_connected = بدون اتصال
stdlib.path.io.addr_in_use = نشانی در حال استفاده است
stdlib.path.io.addr_not_available = نشانی در دسترس نیست
stdlib.path.io.out_of_memory = حافظه به پایان رسید
stdlib.path.io.unsupported = پشتیبانی نمی‌شود
stdlib.path.io.file_too_large = پرونده بسیار بزرگ است
stdlib.path.io.resource_busy = منبع مشغول است
stdlib.path.io.executable_busy = پروندهٔ اجرایی مشغول است
stdlib.path.io.deadlock = بن‌بست
stdlib.path.io.crosses_devices = از مرز دستگاه‌ها می‌گذرد
stdlib.path.io.too_many_links = پیوندهای بیش از اندازه
stdlib.path.io.invalid_filename = نام پروندهٔ نامعتبر
stdlib.path.io.arg_list_too_long = فهرست آرگومان‌ها بیش از اندازه بلند است
stdlib.path.io.stale_handle = دستگیرهٔ پروندهٔ شبکه‌ای کهنه
stdlib.path.io.storage_full = فضای ذخیره‌سازی پر است
stdlib.path.io.not_seekable = جای‌گذاری در آن ممکن نیست
stdlib.path.io.network_down = شبکه از کار افتاده است
stdlib.path.io.network_unreachable = شبکه دسترس‌پذیر نیست
stdlib.path.io.host_unreachable = میزبان دسترس‌پذیر نیست
stdlib.path.io.other = خطای ورودی/خروجی
stdlib.path.action.canonicalize = متعارف‌سازی
stdlib.path.action.open_directory = گشودن شاخه
stdlib.path.action.stat = خواندن مشخصات
stdlib.path.action.read = خواندن
stdlib.path.action.open_file = گشودن پرونده
stdlib.path.with_suffix.empty_separator = ‏with_suffix به جداکننده‌ای ناتهی نیاز دارد.
stdlib.path.relative_to.mismatch = ‏{ $path } نسبت به { $root } نسبی نیست.
stdlib.path.expanduser.unsupported = گسترش ~ برای کاربری معین پشتیبانی نمی‌شود.
stdlib.path.expanduser.no_home = گسترش ~ ممکن نیست: هیچ متغیر محیطی برای شاخهٔ خانگی تنظیم نشده است.
stdlib.path.contents.file_too_large = پرونده '{ $path }' از کران خواندن { $limit } بایتی فراتر رفت.
stdlib.path.contents.not_regular_file = پرونده '{ $path }' یک پرونده معمولی نیست.
stdlib.path.contents.outside_workspace = پرونده '{ $path }' خارج از فضای کاری است؛ فیلترهای خواندن پرونده فقط درون ریشهٔ فضای کاری پیکربندیشده می‌خوانند.
stdlib.path.contents.unsupported_encoding = رمزگذاری پشتیبانی‌نشده: «{ $encoding }».
stdlib.path.contents.utf8_decoder_stalled = رمزگشایی '{ $path }' به‌صورت UTF-8 ممکن نشد: رمزگشا متوقف شد.
stdlib.path.hash.unsupported_algorithm = الگوریتم درهم‌سازی پشتیبانی‌نشده: «{ $algorithm }».
stdlib.path.hash.unsupported_algorithm_legacy = الگوریتم درهم‌سازی پشتیبانی‌نشده: «{ $algorithm }» (ویژگی «{ $feature }» را فعال کنید).

# تشخیص‌های یاورهای گردایه‌ها.
stdlib.collections.flatten.expected_sequence = ‏flatten عضوهای یک دنباله را انتظار داشت اما { $kind } یافت.
stdlib.collections.flatten.depth_limit = ‏flatten از حد عمق تودرتویی { $limit } فراتر رفت.
stdlib.collections.flatten.item_limit = ‏flatten از حد { $limit } مورد نگه‌داشته‌شده فراتر رفت.
stdlib.collections.flatten.visit_limit = ‏flatten از حد بازدید پیمایش { $limit } فراتر رفت.
stdlib.collections.compact.not_sequence = ‏compact یک دنباله را انتظار داشت اما { $kind } یافت.
stdlib.collections.group_by.empty_attribute = ‏group_by به ویژگی‌ای ناتهی نیاز دارد.
stdlib.collections.group_by.unresolved = ‏group_by نتوانست «{ $attr }» را روی عضوی از گونهٔ { $kind } بیابد.
stdlib.collections.key.invalid_value = ‏{ $filter } مقداری را رد کرد که موتور آن را نامعتبر علامت زده بود.
stdlib.collections.key.occurrence_limit = ‏{ $filter } کلیدی را رد کرد زیرا سهمیه درهم‌سازی ساختاری { $limit } رخداد مقدار تمام شده است.
stdlib.collections.key.depth_limit = ‏{ $filter } کلیدی را رد کرد که عمیق‌تر از { $limit } سطح تودرتو شده است.
stdlib.collections.key.byte_limit = ‏{ $filter } کلیدی را رد کرد زیرا سهمیه درهم‌سازی ساختاری { $limit } بایت تمام شده است.

# تشخیص‌های یاورهای زمان.
stdlib.time.offset.invalid = اختلاف زمانی now «{ $offset }» نامعتبر است: «+HH:MM[:SS]» یا «Z» انتظار می‌رفت.
stdlib.time.timedelta.overflow = سرریز timedelta هنگام افزودن { $component }.
stdlib.time.label.weeks = هفته
stdlib.time.label.days = روز
stdlib.time.label.hours = ساعت
stdlib.time.label.minutes = دقیقه
stdlib.time.label.seconds = ثانیه
stdlib.time.label.milliseconds = میلی‌ثانیه
stdlib.time.label.microseconds = میکروثانیه
stdlib.time.label.nanoseconds = نانوثانیه

# تشخیص‌های یاور which.
stdlib.which.not_found = ‏[netsuke::jinja::which::not_found] فرمان «{ $command }» پس از بررسی { $count } مدخل PATH یافت نشد. پیش‌نمایش: { $preview }
stdlib.which.not_found.hint.cwd_auto = ‏حالت auto فقط در پوشه‌هایی جست‌وجو می‌کند که صراحتاً در PATH نام برده شده‌اند.
stdlib.which.not_found.hint.cwd_always = ‏حالت always فقط پیش از پوشه‌های نام‌برده در PATH، پوشهٔ فعلی را جست‌وجو می‌کند.
stdlib.which.not_found.hint.workspace = ‏برای جست‌وجوی بازگشتی در درخت فضای کار، از cwd_mode="workspace-recursive" استفاده کنید.
stdlib.which.direct_not_found = ‏[netsuke::jinja::which::not_found] فرمان «{ $command }» در «{ $path }» وجود ندارد یا اجراشدنی نیست.
stdlib.which.args_error = ‏[netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = ‏<تهی>
stdlib.which.path_entry.non_utf8 = مدخل شمارهٔ { $index } در PATH نویسه‌هایی دارد که UTF-8 نیستند؛ ‏Netsuke به مسیرهای UTF-8 نیاز دارد.
stdlib.which.command.empty = ‏which به رشته‌ای ناتهی نیاز دارد.
stdlib.which.cwd_mode.invalid = ‏cwd_mode باید 'auto'، 'always'، 'never' یا 'workspace-recursive' باشد؛ مقدار '{ $mode }' دریافت شد.
stdlib.which.cwd.resolve_failed = تعیین شاخهٔ کنونی ممکن نشد: { $details }.
stdlib.which.cwd.non_utf8 = شاخهٔ کنونی بخش‌هایی دارد که UTF-8 نیستند.
stdlib.which.canonicalize_failed = متعارف‌سازی «{ $path }» ممکن نشد: { $details }.
stdlib.which.is_executable = بررسی اجراشدنی‌بودن «{ $path }» ممکن نشد: { $details }.
stdlib.which.canonicalize_non_utf8 = مسیر متعارف بخش‌هایی دارد که UTF-8 نیستند.
stdlib.which.workspace_non_utf8 = مسیر فضای کاری هنگام یافتن فرمان «{ $command }» بخش‌هایی دارد که UTF-8 نیستند: { $path }.
stdlib.which.walkdir_error = خطا هنگام پیمایش فضای کاری برای یافتن فرمان: { $details }.

# ثبت کتابخانهٔ استاندارد.
stdlib.register.open_dir = گشودن شاخهٔ کنونی برای ثبت stdlib ممکن نشد.
stdlib.register.resolve_dir = تعیین شاخهٔ کنونی برای ثبت stdlib ممکن نشد.
stdlib.register.dir_non_utf8 = شاخهٔ کنونی بخش‌هایی دارد که UTF-8 نیستند: { $path }.

# گزارش وضعیت برای حالت خروجی دسترس‌پذیر.
status.state.pending = در انتظار
status.state.running = در جریان
status.state.done = انجام شد
status.state.failed = ناکام
status.stage.label = مرحلهٔ { $current }/{ $total }: { $description }
status.stage.summary = ‏[{ $state }] { $label }
status.stage.summary_with_task = ‏[{ $state }] { $label } ({ $task_progress })
status.task.progress_label = کار { $current }/{ $total }
status.task.progress_update = ‏{ $task }: { $description }
status.stage.manifest_ingestion = خواندن پروندهٔ مانیفست
status.stage.initial_yaml_parsing = تجزیهٔ سند YAML
status.stage.template_expansion = گسترش دستورهای قالب
status.stage.final_rendering = بازگرداندن و نمایش مقادیر مانیفست
status.stage.ir_generation_validation = ساخت و بررسی گراف وابستگی‌ها
status.stage.ninja_synthesis = ترکیب طرح ساخت Ninja
status.stage.ninja_synthesis_execute = ترکیب طرح Ninja و اجرای { $tool }
status.stage.graph_rendering = نمایش فرآوردهٔ گراف
status.stage.graph_rendering_with_tool = نمایش { $tool }
status.complete = ‏{ $tool } به پایان رسید.
status.timing.summary_header = خلاصهٔ زمان به تفکیک مرحله:
status.timing.stage_line = ‏- { $label }: { $duration }
status.timing.total_line = زمان کل خط پردازش: { $duration }
status.tool.build = ساخت
status.tool.clean = پاک‌سازی
status.tool.graph = گراف
status.tool.graph_html = گراف (HTML)
status.tool.generate = تولید
status.tool.help_targets = راهنمای اهداف

# رشته‌های نمایش گراف به شکل HTML.
graph.html.title = گراف ساخت Netsuke
graph.html.heading = گراف ساخت Netsuke
graph.html.description = گراف ساختی که Netsuke نمایش داده است
graph.html.outline.summary = هدف‌ها و وابستگی‌ها (طرح متنی)
graph.html.outline.no_inputs = بدون ورودی
graph.html.noscript.notice = ‏JavaScript از کار افتاده است. طرح متنی بالا همان گراف کامل است؛ کد DOT در پی می‌آید.
graph.projection.edge_budget_exceeded = طرح‌ریزی گراف به { $required } یال وابستگی به خروجی نیاز دارد، اما حد { $limit } است.
graph.projection.byte_budget_exceeded = طرح‌ریزی گراف به حدود { $required } بایت نیاز دارد، اما حد { $limit } است.
graph.projection.reference_budget_exceeded = طرح‌ریزی گراف به { $required } ارجاع گره یا هدف پیش‌فرض نیاز دارد، اما حد { $limit } است.
graph.render.budget_exceeded = مصنوع گراف رندرشده به دست‌کم { $required } بایت نیاز دارد، اما حد { $limit } بایت است.

# پیشوندهای معنایی برای خروجی دسترس‌پذیر.
semantic.prefix.error = خطا:
semantic.prefix.warning = هشدار:
semantic.prefix.success = موفق:
semantic.prefix.info = آگاهی:
semantic.prefix.timing = زمان:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# نمونه‌های صورت جمع برای مترجمان.
# فارسی در CLDR دو ردهٔ `one` و `other` دارد، ولی اسم پس از عدد مفرد می‌ماند.
example.files_processed = { $count ->
    [one] ‏{ $count } پرونده پردازش شد.
   *[other] ‏{ $count } پرونده پردازش شد.
}

example.errors_found = { $count ->
    [0] هیچ خطایی یافت نشد.
    [one] ‏{ $count } خطا یافت شد.
   *[other] ‏{ $count } خطا یافت شد.
}
manifest.budget.exceeded = ‏بودجهٔ منابع مانیفست هنگام { $stage } پس از رسیدن به { $limit } به پایان رسید.

cli.flag.env_allow_var.help = متغیر محیطی مجاز برای دستیار env() مانیفست.
cli.flag.env_block_var.help = متغیر محیطی مسدودشده برای دستیار env() مانیفست.

# بررسی پروندهٔ مانیفست (`netsuke check`).
cli.subcommand.check.about = مانیفست را بدون ساخت یا اجرای بیلد بررسی کن.
cli.subcommand.check.long_about = مانیفست انتخاب‌شده را برای ساختارهایی وارسی کن که تجزیه می‌شوند اما به احتمال زیاد نادرست، ناایمن، ناهمگام با سکوهای دیگر یا زیان‌بار برای حافظهٔ نهان‌اند.
cli.subcommand.check.flag.rule.help = شدت یک قاعده یا دسته را به شکل NAME=SEVERITY تعیین کن.
cli.subcommand.check.flag.fail_on.help = شدتی که در آن یافته‌ها فرمان را ناموفق می‌کنند.
cli.subcommand.check.flag.limit.help = بیشینهٔ یافته‌های گزارش‌شده؛ ۰ همهٔ آن‌ها را گزارش می‌کند.
cli.subcommand.check.flag.explain.help = به‌جای بررسی مانیفست، مرجع قواعد را چاپ کن.
check.threshold_exceeded = یافته‌ها به آستانهٔ { $severity } رسیدند: { $failing } از { $reported } یافتهٔ گزارش‌شده.
check.threshold_exceeded.help = یافته‌های گزارش‌شده را برطرف کنید، ‎--rule را تنظیم کنید یا ‎--fail-on را آسان‌تر بگیرید.
check.summary.counts = نتایج بررسی — خطاها: { $errors }، هشدارها: { $warnings }، توصیه‌ها: { $advice }، سرکوب‌شده: { $suppressed }.
check.summary.clean = هیچ یافته‌ای نیست.
check.summary.truncated = ‏{ $shown } یافته نمایش داده می‌شود؛ ‎--limit تعداد { $omitted } یافتهٔ دیگر را حذف کرد.
check.rule.malformed = گزینشگر { $selector } به شکل NAME=SEVERITY نوشته نشده است.
check.rule.unknown = گزینشگر { $name } را نام می‌برد که نه قاعده است و نه دسته.
check.rule.severity = گزینشگر { $name } شدت { $severity } را نام می‌برد؛ یکی از { $values } انتظار می‌رفت.
check.fail_on.invalid = آستانهٔ شکست ناشناخته { $value }؛ یکی از { $values } انتظار می‌رفت.
check.source_index = نمایه‌سازی { $path } برای تشخیص در خط { $line } ممکن نشد: { $reason }.
status.tool.check = بررسی

# پیام‌های کشف خودکار پیکربندی.
config.discovery.dangling_link = هدف پیوند نمادین وجود ندارد.
config.discovery.present_without_layer = ورودی وجود دارد اما هیچ لایه پیکربندی ارائه نکرد.
config.discovery.inspection_failed = ورودی بررسی نشد.

# حل پوستهٔ مورد اعتماد. نشانه‌های انتخابگر شناسه‌های تشخیصی با حروف کوچک هستند؛ متن پیرامون آن‌ها ترجمه می‌شود و جانگهدارها قطعه‌های تولیدشده توسط برنامه را در خود دارند که واژه‌های درونی آن‌ها شناسه می‌مانند.
shell_selection.unknown = پوستهٔ «{ $name }» نه یک پوستهٔ داخلی است و نه پوسته‌ای که اپراتور اعلام کرده است.
shell_selection.unsupported = پوستهٔ داخلی «{ $name }» روی این میزبان پشتیبانی نمی‌شود.
shell_selection.unavailable = { $cause ->
    [search_path_unset] مقدار PATH مورد اعتماد تعیین نشده است، بنابراین پوستهٔ «{ $name }» قابل حل نیست.
    [no_admissible] هیچ مدخلی از PATH یک شاخهٔ مطلق پذیرفتنی نیست، بنابراین پوستهٔ «{ $name }» قابل حل نیست. مدخل‌های نادیده‌گرفته‌شدهٔ PATH: { $skipped }.
    [not_on_search_path] پروندهٔ اجراپذیر «{ $executable }» برای پوستهٔ «{ $name }» در هیچ شاخهٔ پذیرفتنیِ PATH نیست. مدخل‌های نادیده‌گرفته‌شدهٔ PATH: { $skipped }. نخستین مدخل غیرقابل‌استفاده: { $first_unusable }.
    [system_location_directory] مکان مورد اعتماد Windows PowerShell برای پوستهٔ «{ $name }» روی این میزبان در دسترس نیست.
    [system_location_missing] پروندهٔ اجراپذیر مورد اعتماد Windows PowerShell برای پوستهٔ «{ $name }» در { $expected } موجود نیست.
    [system_location_not_regular] مسیر مورد اعتماد Windows PowerShell برای پوستهٔ «{ $name }» یک پروندهٔ معمولی نیست: { $expected }.
    [system_location_inspection] بررسی مسیر مورد اعتماد Windows PowerShell برای پوستهٔ «{ $name }» ممکن نشد.
    [missing] پروندهٔ اجراپذیر «{ $executable }» برای پوستهٔ «{ $name }» وجود ندارد.
    [unusable] پروندهٔ اجراپذیر «{ $executable }» برای پوستهٔ «{ $name }» قابل اجرا نیست: { $reason }.
    [unsafe_name] پروندهٔ اجراپذیر «{ $executable }» برای پوستهٔ «{ $name }» نام فایل امن ویندوز نیست. مدخل‌های نادیده‌گرفته‌شدهٔ PATH: { $skipped }.
   *[inspection] بررسی پروندهٔ اجراپذیر برای پوستهٔ «{ $name }» ناموفق بود. مدخل‌های نادیده‌گرفته‌شدهٔ PATH: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] تعریف پوسته در { $key } نام «{ $name }» را می‌آورد که یک پوستهٔ داخلی است.
    [duplicate] تعریف پوسته در { $key } نام «{ $name }» را می‌آورد که تعریفی پیشین آن را اعلام کرده است.
   *[spelling] تعریف پوسته در { $key } نام «{ $name }» را می‌آورد، اما پروندهٔ اجراپذیر آن روی این میزبان املای معتبری نیست.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] مقدار { $variable } Unicode معتبر نیست.
    [nul] مقدار { $variable } دارای نویسهٔ NUL است.
   *[empty] مقدار { $variable } تهی است.
}
shell_selection.environment.entry = { $fault ->
    [blank] مدخل { $index } از { $variable } پس از حذف فاصله‌ها و تب‌ها تهی است.
   *[malformed] مدخل { $index } از { $variable } پسوند معتبری نیست.
}
shell_selection.help.registry = یک پوستهٔ داخلی پشتیبانی‌شده روی این میزبان انتخاب کنید ({ $builtins })، یا پوسته‌ای را با کلید تنظیمات [[shells]] اعلام کنید.
shell_selection.help.install = برنامه‌ای را که پوسته نام می‌برد نصب کنید، یا تعریف را با کلید تنظیمات [[shells]] به یک پروندهٔ اجراپذیر مطلق اشاره دهید.
shell_selection.help.environment = مدخل‌های { $variable } را که از صفر شماره‌گذاری شده‌اند با این دستور فهرست کنید: { $command }
