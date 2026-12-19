# Netsuke 命令行的本地化资源（简体中文）。

runner.io.dyndep.retention = 无法应用 { $path } 处生成的 dyndep 保留设置。
runner.io.dyndep.alias = 生成的 dyndep 路径 { $path } 是符号链接、联接点或不是目录；请将其替换为真实目录。
runner.io.dyndep.open = 无法打开生成的 dyndep 目录 { $path }。
runner.io.phony.inspect = 无法检查 { $path } 处保留的 phony 状态。
runner.io.phony.reset = 无法清除 { $path } 处保留的 phony 状态。
cli.about = Netsuke 将 YAML + Jinja 清单编译为 Ninja 构建计划。
cli.long_about = Netsuke 把 YAML + Jinja 清单转换为可复现的 Ninja 图，并以安全的默认设置运行 Ninja。
cli.usage = { $usage }

# 全局选项的帮助文本。
cli.flag.file.help = 要使用的 Netsuke 清单文件路径。
cli.flag.directory.help = 按照在此目录中启动的方式运行。
cli.flag.config.help = 配置文件路径，跳过自动查找。
cli.flag.jobs.help = 设置并行构建任务的数量。
cli.flag.verbose.help = 启用详细的诊断日志和完成时的耗时摘要。
cli.flag.locale.help = 命令行文案的区域标记（例如：en-US、zh-Hans）。
cli.flag.fetch_allow_scheme.help = fetch 辅助函数额外允许的 URL 方案。
cli.flag.fetch_allow_host.help = 启用默认拒绝时仍然允许的主机名。
cli.flag.fetch_block_host.help = 始终阻止的主机名，即使在别处被允许。
cli.flag.fetch_default_deny.help = 默认拒绝所有主机；只放行声明的允许列表。
cli.flag.trust_project_fetch_policy.help = 允许项目配置扩大 fetch 策略的授权范围。

cli.flag.manifest_evaluation_fuel.help = 限制每次清单评估的 MiniJinja 指令数。
cli.flag.manifest_fuel.help = 限制单个清单中的 MiniJinja 指令总数。
cli.flag.manifest_rendered_value_bytes.help = 限制渲染到单个清单值中的字节数。
cli.flag.manifest_rendered_manifest_bytes.help = 限制渲染到单个清单中的总字节数。
cli.flag.manifest_source_bytes.help = 限制每个清单消耗的模板和宏源字节数。
cli.flag.manifest_foreach_cardinality.help = 限制单次 foreach 展开处理的值数量。
cli.flag.manifest_expanded_entries.help = 限制从单个清单展开的目标和操作数量。
cli.flag.manifest_expanded_bytes.help = 限制展开的 foreach 条目保留的字节数。
cli.flag.json.help = 输出机器可读的 JSON。
cli.flag.no_input.help = 绝不读取交互式输入。
cli.flag.color.help = 彩色输出策略（auto、always、never）。
cli.flag.emoji.help = 表情符号策略（auto、always、never）。
cli.flag.progress.help = 进度显示策略（auto、always、never）。
cli.flag.accessibility.help = 无障碍输出策略（auto、on、off）。
cli.flag.default_targets.help = 未指定目标时使用的默认构建目标。

# 子命令说明。
cli.subcommand.build.about = 构建清单中定义的目标（默认）。
cli.subcommand.build.long_about = 构建所请求的目标；若未指定，则使用清单中的默认目标。
cli.subcommand.clean.about = 通过 Ninja 删除构建产物。
cli.subcommand.clean.long_about = 生成临时 Ninja 文件，然后运行 `ninja -t clean`。
cli.subcommand.graph.about = 输出构建依赖图。默认格式为 DOT。
cli.subcommand.graph.long_about = 将解析后的 Netsuke 清单投影为规范的构建图，并写为 Graphviz DOT；使用 `--html` 时写为独立的 HTML 页面。使用 `--output <文件>` 写入文件；`-` 写入标准输出。
cli.subcommand.generate.about = 生成 Ninja 清单但不运行 Ninja。
cli.subcommand.generate.long_about = 将生成的 Ninja 清单写入标准输出，或写入用 `--output` 选定的文件。
cli.subcommand.help.about = 打印顶层帮助，或打印指定主题的帮助。
cli.subcommand.help.long_about = 没有主题时，此命令等价于 `--help`。使用 `help targets` 打印所选清单的目标和操作目录。

# Help catalogue headings and markers.
cli.help.actions_heading = 操作：
cli.help.targets_heading = 目标：
cli.help.targets.about = 列出所选清单中的目标和操作。
cli.help.targets.flag.edges.help = 在 JSON 输出中包含依赖边和原始配方。
cli.help.default_marker = 默认
cli.help.conditional_marker = 条件

# build 子命令选项的帮助文本。
cli.subcommand.build.flag.targets.help = 要构建的目标（省略时使用清单中的默认目标）。

# graph 子命令选项的帮助文本。
cli.subcommand.graph.flag.html.help = 将图渲染为独立的 HTML 页面，而不是 DOT。
cli.subcommand.graph.flag.output.help = 将图产物写入文件；标准输出请使用 `-`。

# generate 子命令选项的帮助文本。
cli.subcommand.generate.flag.output.help = 将生成的 Ninja 清单写入文件，而不是标准输出。

# 命令行校验错误。
cli.validation.jobs.invalid_number = { $value } 不是有效的数字。
cli.validation.jobs.out_of_range = 任务数必须介于 { $min } 与 { $max } 之间。
cli.validation.scheme.empty = 方案不能为空。
cli.validation.scheme.invalid_start = 方案“{ $scheme }”必须以 ASCII 字母开头。
cli.validation.scheme.invalid = 无效的方案“{ $scheme }”。
cli.validation.locale.empty = 区域标记不能为空。
cli.validation.locale.invalid = 无效的区域标记“{ $locale }”。
cli.validation.color.invalid = 无效的颜色策略“{ $value }”。有效取值：auto、always、never。
cli.validation.emoji.invalid = 无效的表情符号策略“{ $value }”。有效取值：auto、always、never。
cli.validation.progress.invalid = 无效的进度策略“{ $value }”。有效取值：auto、always、never。
cli.validation.accessibility.invalid = 无效的无障碍策略“{ $value }”。有效取值：auto、on、off。
cli.validation.config.expected_object = 命令行的值本应序列化为对象，却得到 { $value }。

# Clap 的错误消息。
clap-error-missing-argument = 缺少必需的参数：{ $argument }
clap-error-missing-subcommand = 缺少子命令。可用选项：{ $valid_subcommands }
clap-error-unknown-argument = 未知参数：{ $argument }
clap-error-invalid-value = { $argument } 的取值无效：{ $value }
clap-error-too-many-values = { $argument } 的值出乎意料：{ $value }
clap-error-invalid-subcommand = 未知子命令：{ $subcommand }
# 注意：value-validation 的措辞与 invalid-value 不同，以便区分自定义校验器的
# 失败（ErrorKind::ValueValidation）与类型不匹配（ErrorKind::InvalidValue）。
clap-error-value-validation = { $argument } 校验失败：{ $value }
clap-error-invalid-utf8 = 在一个或多个参数中检测到无效的 UTF-8。

# 运行时的错误与上下文。
runner.manifest.not_found = 在 { $directory } 中找不到清单“{ $manifest_name }”。
runner.manifest.not_found.help = 请确认清单存在，或用正确的路径指定 `--file`。
runner.manifest.path_missing_name = 清单路径“{ $path }”没有文件名。
cli.file.non_utf8 = 清单路径“{ $path }”不是有效的 UTF-8。
runner.manifest.directory_label = 目录 `{ $directory }`
runner.manifest.current_directory_label = 当前目录
runner.manifest.default_not_declared = 清单默认值“{ $default }”未指定已声明的操作或目标。
runner.context.network_policy = 无法构建网络策略。
runner.context.load_manifest = 无法加载 { $path } 处的清单。
runner.context.build_graph = 无法根据清单构建图。
runner.context.generate_ninja = 无法生成 Ninja 清单。
runner.context.render_graph = 无法渲染图产物。
runner.help.targets_edges_require_json = --edges 选项需要在顶层指定 --json。
runner.ninja.spawn_failed = 无法启动 Ninja 程序 `{ $program }`。
runner.ninja.spawn_failed.help = 请安装 Ninja 并确保 `{ $program }` 可执行，或将 NETSUKE_NINJA 设置为 Ninja 可执行文件的路径。
runner.ninja.build_failed = Ninja 报告了构建失败{ $status }。
runner.ninja.tool_failed = Ninja 工具 `{ $tool }` 报告了失败{ $status }。

runner.io.create_temp_file = 无法创建临时 Ninja 文件。
runner.io.write_temp_ninja = 无法写入临时 Ninja 文件。
runner.io.flush_temp_ninja = 无法刷新临时 Ninja 文件的缓冲区。
runner.io.sync_temp_ninja = 无法同步临时 Ninja 文件。
runner.io.create_parent_dir = 无法创建父目录 { $path }。
runner.io.create_ninja_file = 无法在 { $path } 创建 Ninja 文件。
runner.io.write_ninja_file = 无法写入 { $path } 处的 Ninja 文件。
runner.io.flush_ninja_file = 无法刷新 { $path } 处 Ninja 文件的缓冲区。
runner.io.sync_ninja_file = 无法同步 { $path } 处的 Ninja 文件。
runner.io.open_ambient_dir = 无法打开周围目录。
cli.directory.non_utf8 = 工作目录路径不是有效的 UTF-8。 ({ $path })
runner.io.no_existing_ancestor = { $path } 没有已存在的上级目录。
runner.io.derive_relative_path = 无法推导 Ninja 的相对路径。
runner.io.non_utf8_path = 不支持非 UTF-8 路径（路径：{ $path }）。
runner.io.write_stdout = 无法将 Ninja 清单写入标准输出。
runner.io.flush_stdout = 无法刷新标准输出的缓冲区。
runner.io.dyndep.create_dir = 无法创建 dyndep 目录 { $path }。
runner.io.dyndep.read = 无法读取 { $path } 处生成的 dyndep 文件。
runner.io.dyndep.write = 无法写入 { $path } 处生成的 dyndep 文件。
runner.io.dyndep.rename = 无法重命名在 { $path } 处生成的 dyndep 文件。
runner.io.dyndep.corrupt = { $path } 处生成的 dyndep 文件与预期内容不匹配；请仅删除该文件后重试。
runner.io.dyndep.temp_collisions = 多次发生名称冲突后，仍无法为 { $path } 创建唯一的临时 dyndep 文件。
runner.io.dyndep.too_large = { $path } 处生成的 dyndep 文件超过 { $limit } 字节的验证上限。

# 清单诊断。
manifest.parse = 清单解析失败。
manifest.schema_version.missing = [netsuke::manifest::schema_version] 清单必须声明 'netsuke_version'。
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' 必须是 MAJOR.MINOR.0 格式的语义版本正式发行版。
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } 声明的清单架构为 { $declared }，但 Netsuke 支持的架构为 { $supported }。
manifest.schema_version.help = 请以 MAJOR.MINOR.0 格式准确声明受支持的架构正式发行版，不得包含预发行版或构建元数据。
manifest.structure_error = 清单在 { $name } 处存在结构错误：{ $details }
manifest.yaml.parse = 第 { $line } 行第 { $column } 列出现 YAML 解析错误：{ $details }
manifest.yaml.label = 无效的 YAML
manifest.yaml.hint.tabs = YAML 不允许制表符；缩进请使用空格。
manifest.yaml.hint.list_item = YAML 列表项必须以“-”开头并正确缩进。
manifest.yaml.hint.expected_colon = 这看起来是映射条目；键后缺少“:”。
manifest.yaml.hint.mapping_values = YAML 映射在“:”之后需要一个值（或嵌套块）。
manifest.yaml.hint.invalid_token = YAML 记号无效或出乎意料。
manifest.yaml.hint.escape = 请转义反斜杠，或删除无效的转义序列。
manifest.env.missing = 未设置必需的环境变量。
manifest.env.invalid_utf8 = 环境变量包含无效的 UTF-8。
manifest.env.blocked = 对环境变量的访问已被阻止。
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = env 的 default 必须是字符串，但收到了 { $kind }。
manifest.vars.not_object = 清单的 `vars` 必须是映射或对象。
manifest.vars.reserved_name = 清单的 `vars` 键 '{ $name }' 已保留给内置模板辅助函数；请重命名该变量。
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] 模板覆盖 '{ $name }' 与 { $kind } 命名空间冲突；请重命名该覆盖。
manifest.read_failed = 无法读取 { $path } 处的清单。
manifest.resolve_workspace_root = 无法确定工作区根目录。
manifest.workspace_non_utf8 = 工作区根路径“{ $path }”不是有效的 UTF-8。
manifest.path_non_utf8 = 清单“{ $manifest }”的路径不是有效的 UTF-8：{ $path }。
manifest.path_missing_name = 清单路径“{ $path }”没有文件名。
manifest.open_workspace_failed = 无法为清单 { $manifest } 打开工作区 { $workspace }。
manifest.foreach.not_iterable = `foreach` 表达式不可迭代。
manifest.foreach.serialise_item = 无法序列化 `foreach` 的元素。
manifest.when.empty = `when` 表达式不能为空。
manifest.when.eval_error = 无法求值 `when` 表达式“{ $expr }”。
manifest.when.template_error = 无法渲染 `when` 模板“{ $expr }”。
manifest.target.vars_not_object = 目标的 `vars` 必须是对象，却得到 { $value }。
manifest.vars.entry_not_object = 清单的 `vars` 条目必须是对象。
manifest.field_not_string = 字段“{ $field }”必须是字符串。
manifest.expression.parse_error = 无法解析 { $name } 表达式。
manifest.expression.eval_error = 无法求值 { $name } 表达式。

# 清单宏的诊断。
manifest.macro.signature_missing_identifier = 宏签名缺少标识符。
manifest.macro.signature_missing_params = 宏签名缺少参数。
manifest.macro.compile_failed = 无法编译宏 { $name }。
manifest.macro.sequence_invalid = 宏必须定义为从名称到模板的映射。
manifest.macro.register_failed = 无法注册清单中的宏。
manifest.macro.not_initialised = 宏环境尚未初始化。
manifest.macro.caller_invalid = 宏的调用方必须是字符串。
manifest.macro.template_load_failed = 无法加载宏模板。
manifest.macro.init_failed = 无法初始化宏环境。
manifest.macro.missing = 缺少宏 { $name }。
manifest.macro.call_block_order_hint = 调用块到达了全局宏回退路径。请将稍后定义的被调用宏移到调用它的宏之前。重新排序无法修复从 `when` 表达式到达的调用块；请在该路径上避免使用调用块。

# 清单的 glob 错误。
manifest.glob.unmatched_brace = 无效的 glob 模式“{ $pattern }”：位置 { $position } 处的“{ $character }”没有配对。
manifest.glob.invalid_pattern = 无效的 glob 模式“{ $pattern }”：{ $detail }。
manifest.glob.unknown_pattern_error = 未知的模式错误。
manifest.glob.io_failed = 对“{ $pattern }”执行 glob 失败：{ $detail }。
manifest.glob.unknown_io_error = 未知的输入输出错误。
manifest.command_list_empty = “command”字段不能为空：请提供命令字符串或非空列表。
manifest.command_isolation_recipe = “command_isolation”字段需要包含命令列表的配方。
manifest.command_isolation_scalar = “command_isolation: isolated”需要命令列表。
manifest.console_dependency_only = 仅声明依赖项的条目无法选择控制台池。

# 中间表示的错误。
ir.rule_not_found = 找不到目标“{ $target }”引用的规则“{ $rule }”。
ir.multiple_rules = 目标“{ $target }”必须只引用一条规则，却得到 { $rules }。
ir.multiple_rules_truncated = 目标“{ $target }”必须只引用一条规则，却得到 { $rules }。{ $omitted ->
   *[other] 另外还有 { $omitted } 个名称。
}
ir.empty_rule = 目标“{ $target }”必须引用一条规则。
ir.duplicate_outputs = 检测到重复输出：{ $outputs }。
ir.circular_dependency = 检测到循环依赖：{ $cycle }。
ir.action_serialisation = 无法序列化操作：{ $details }。
ir.invalid_command = 命令中的插值无效：{ $reason }。
ir.invalid_command_reason.marker_in_protected_region = 受保护的 shell 区域内的配方标记
ir.invalid_command_reason.marker_in_here_string = PowerShell here-string 内的配方标记
ir.invalid_command_reason.marker_in_raw_argument = 原生命令的原始参数内的配方标记
ir.invalid_command_reason.escape_before_marker = 配方标记前的转义序列
ir.invalid_command_reason.unsupported_marker_position = 源文本中不支持的位置上的配方标记
ir.invalid_command_reason.unmatched_backtick = 未配对的反引号
ir.invalid_command_reason.unparseable_command = 无法解析的 shell 语法
ir.invalid_command_reason.ambiguous_ansi_c_quote = 含转义序列的 ANSI-C 引号字符串
ir.heredoc_delimiter_reason.missing_delimiter = 不支持的 heredoc 分隔符语法：缺少分隔符
ir.heredoc_delimiter_reason.unclosed_quote = 不支持的 heredoc 分隔符语法：未闭合的引号
ir.heredoc_delimiter_reason.trailing_backslash = 不支持的 heredoc 分隔符语法：末尾的反斜杠
ir.heredoc_delimiter_reason.line_continuation = 不支持的 heredoc 分隔符语法：续行
ir.heredoc_delimiter_reason.unsupported_expansion = 不支持的 heredoc 分隔符语法：展开
ir.heredoc_delimiter_reason.unsupported_command_substitution = 不支持的 heredoc 分隔符语法：命令替换
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = 不支持的 heredoc 分隔符语法：渲染后的分隔符
ir.heredoc_boundary_reason.foreign_frame = 不支持的 heredoc 边界：声明和命令行跨越不同区域
ir.heredoc_boundary_reason.backtick_newline = 不支持的 heredoc 边界：命令替换中的换行
ir.heredoc_boundary_reason.arithmetic_newline = 不支持的 heredoc 边界：算术展开中的换行
ir.heredoc_boundary_reason.parameter_expansion_newline = 不支持的 heredoc 边界：参数展开中的换行
ir.unplaced_case = 不支持的命令替换：'case' 位于可识别的命令位置之外（请将其写在替换的开头、分隔符之后或花括号组的开头）。
ir.ambiguous_substitution_boundary = 字符 { $position } 处的命令替换边界不明确；请将替换的右括号与后面的 '#' 分开。
ir.unfinished_power_shell_region = PowerShell 命令列表的第 { $entry } 项在 { $region } 内结束；请闭合该区域，或将该项与下一项合并。
ir.recipe_expansion_budget_exceeded = 配方展开超过了清单的字节预算上限 { $limit }。

# Ninja 生成错误。
ninja_gen.missing_action = 缺少构建边引用的操作“{ $id }”。
ninja_gen.invalid_action_id = 操作标识符 '{ $id }' 不是有效的 Ninja 规则名称；标识符必须非空，且只能使用 ASCII 字母、数字以及 '_'、'.' 和 '-'。
ninja_gen.reserved_action_id = 操作标识符 '{ $id }' 是 Ninja 内置规则的名称；请选择其他操作键。
ninja_gen.console_dependency_only = 构建边“{ $output }”无法选择控制台池，因为它的操作仅包含依赖项。
ninja_gen.console_pool_conflict = 构建边“{ $output }”选择了控制台池，但它的操作请求自定义池“{ $pool }”。
ninja_gen.format = 无法格式化 Ninja 清单的输出。
ninja_gen.dyndep_files_required = 此操作需要生成的 Ninja dyndep 文件；请使用 `netsuke build`、`netsuke clean` 或 `netsuke generate` 以生成这些文件。
ninja_gen.reserved_output_path = 路径“{ $path }”已保留给Netsuke生成的构建状态。
ninja_gen.unsupported_path_character = 路径“{ $path }”包含不支持的 Ninja 路径字符“{ $character }”。
ninja_gen.progress.inline = 正在构建 { $name }
ninja_gen.progress.command_list = { $count ->
   *[other] 正在构建 { $name } ({ $count } 条命令)
}

# 主机模式校验。
host_pattern.empty = 主机模式不能为空。
host_pattern.contains_scheme = 主机模式“{ $pattern }”不能包含 URL 方案。
host_pattern.contains_slash = 主机模式“{ $pattern }”不能包含“/”。
host_pattern.missing_suffix = 主机模式“{ $pattern }”必须在“*.”之后带有后缀。
host_pattern.empty_label = 主机模式“{ $pattern }”包含空标签。
host_pattern.invalid_chars = 主机模式“{ $pattern }”包含无效字符。
host_pattern.invalid_label_edge = 主机模式“{ $pattern }”的标签不能以“-”开头或结尾。
host_pattern.label_too_long = 主机模式“{ $pattern }”包含超过 63 个字符的标签。
host_pattern.too_long = 主机模式“{ $pattern }”超出 255 个字符的上限。

# 网络策略。
network_policy.scheme.empty = 方案不能为空。
network_policy.scheme.invalid = 方案“{ $scheme }”包含无效字符。
network_policy.allowlist.empty = 主机允许列表不能为空。
network_policy.scheme.not_allowed = 不允许使用方案“{ $scheme }”。
network_policy.missing_host = URL 缺少主机。
network_policy.host.blocked = 主机“{ $host }”已被策略阻止。
network_policy.host.not_allowlisted = 主机“{ $host }”不在允许列表中。

# 标准库配置。
stdlib.config.default_fetch_cache_invalid = fetch 缓存的默认路径必须是相对路径。
stdlib.config.default_which_cache_invalid = which 缓存的默认容量必须为正数。
stdlib.config.workspace_root_absolute = 工作区根路径必须是绝对路径。
stdlib.config.file_read_limit_positive = 文件读取上限必须为正数。
stdlib.config.fetch_response_limit_positive = fetch 的响应上限必须为正数。
stdlib.config.command_output_limit_positive = 命令输出的捕获上限必须为正数。
stdlib.config.command_stream_limit_positive = 命令的流式上限必须为正数。
stdlib.config.which_cache_capacity_positive = which 缓存的容量必须为正数。
stdlib.config.skip_dir_empty = 跳过目录的条目不能为空。
stdlib.config.skip_dir_navigation = 跳过目录的条目不能包含“..”。
stdlib.config.skip_dir_separator = 跳过目录的条目不能包含路径分隔符。
stdlib.config.fetch_cache_empty = fetch 缓存的路径不能为空。
stdlib.config.fetch_cache_not_relative = fetch 缓存的路径必须是相对路径，却得到 { $path }。
stdlib.config.fetch_cache_escapes = fetch 缓存的路径不能越出工作区：{ $path }。
stdlib.config.open_workspace_root = 无法将当前目录作为 stdlib 工作区根目录打开。
stdlib.config.resolve_cwd = 无法将当前目录确定为 stdlib 工作区根目录。
stdlib.config.cwd_non_utf8 = 当前目录包含非 UTF-8 的部分：{ $path }。

# fetch 辅助函数的诊断。
stdlib.fetch.url_invalid = 无效的 URL“{ $url }”：{ $details }。
stdlib.fetch.disallowed = 不允许使用 URL“{ $url }”：{ $details }。
stdlib.fetch.failed = 无法获取“{ $url }”：{ $details }。
stdlib.fetch.redirect_loop = 检测到重定向循环：“{ $url }”。
stdlib.fetch.redirect_limit_exceeded = 获取“{ $url }”时超过了 { $limit } 次重定向上限。
stdlib.fetch.redirect_location_invalid = 来自“{ $url }”的重定向位置“{ $location }”无效：{ $details }。
stdlib.fetch.redirect_disallowed = 不允许使用重定向 URL“{ $url }”：{ $details }。
stdlib.fetch.redirect_location_missing = 来自“{ $url }”的重定向响应没有包含 Location 标头。
stdlib.fetch.cache_read_failed = 无法读取缓存条目“{ $name }”：{ $details }。
stdlib.fetch.cache_open_failed = 无法打开缓存条目“{ $name }”：{ $details }。
stdlib.fetch.response_read_failed = 无法读取来自“{ $url }”的响应：{ $details }。
stdlib.fetch.response_buffer_overflow = 读取“{ $url }”时缓冲区溢出。
stdlib.fetch.cache_write_failed = 无法写入“{ $url }”的缓存：{ $details }。
stdlib.fetch.response_limit_exceeded = 来自“{ $url }”的响应超过 { $limit } 字节的上限。
stdlib.fetch.cache_limit_exceeded = 缓存的响应“{ $name }”超过 { $limit } 字节的上限。
stdlib.fetch.io_failed = 对 { $path } 执行“{ $action }”失败：{ $details }。
stdlib.fetch.action.sync_cache = 同步 fetch 缓存
stdlib.fetch.action.create_cache_dir = 创建 fetch 缓存目录
stdlib.fetch.action.open_cache_dir = 打开 fetch 缓存目录
stdlib.fetch.action.stat_cache = 查询 fetch 缓存条目信息
stdlib.fetch.action.open_cache_entry = 打开 fetch 缓存条目

# 命令辅助函数的诊断。
stdlib.command.location = 模板“{ $template }”中的命令“{ $command }”
stdlib.command.spawn_failed = 无法启动 { $location }：{ $details }。
stdlib.command.io_failed = { $location } 失败：{ $details }。
stdlib.command.closed_input_early = 尚未写完命令，输入就已关闭。
stdlib.command.broken_pipe = 运行 { $location } 时管道中断：{ $details }。
stdlib.command.terminated_by_signal = { $location } 被信号终止。
stdlib.command.exited_with_status = { $location } 以状态 { $status } 退出。
stdlib.command.output_limit_exceeded = { $location } 对 { $stream } 超过了 { $mode } 的 { $limit } 字节上限。
stdlib.command.timeout = { $location } 超过 { $seconds } 秒的时限。
stdlib.command.exit_status_suffix = （退出状态 { $status }）
stdlib.command.signal_suffix = （被信号终止）
stdlib.command.shell.empty = shell 命令不能为空。
stdlib.command.grep.empty_pattern = grep 模式不能为空。
stdlib.command.grep.flags_not_string = grep 的标志必须是字符串。
stdlib.command.quote.invalid = 无法为 { $arg } 加引号：{ $details }。
stdlib.command.quote.line_break = 含有回车或换行的参数无法安全加引号。
stdlib.command.input_undefined = 输入值未定义。
stdlib.command.tempfile.root_required = 创建命令临时文件需要工作区根目录。
stdlib.command.tempfile.create_failed = 无法创建命令临时文件：{ $details }。
stdlib.command.options.invalid_utf8 = 命令选项的键必须是有效的 UTF-8。
stdlib.command.option.mode_not_string = 输出模式必须是字符串。
stdlib.command.options.invalid_type = 命令选项必须是对象。
stdlib.command.output.mode_unsupported = 不支持的输出模式“{ $mode }”。
stdlib.command.output.mode.capture = 捕获
stdlib.command.output.mode.streaming = 流式
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } 在 `netsuke test` 下不可用。


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote 期望字符串，却收到 { $kind }。
stdlib.shell.quote.control_character = 含有空字节、回车或换行的值无法加引号。
stdlib.shell.dialect_invalid = 未知的 shell 方言 { $dialect }；应为 { $accepted } 之一。
stdlib.shell.dialect_not_string = shell 的 dialect 选项必须是字符串，但收到了 { $kind }。
stdlib.shell.join.not_sequence = shell_join 期望序列，却收到 { $kind }。
stdlib.shell.join.item_not_string = shell_join 的第 { $index } 项为 { $kind }，不是字符串。
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join 将在索引为 { $index } 的项超过 { $limit } 字节的编码输出上限。请缩短要连接的序列。
stdlib.shell.positional_option = { $filter } 以关键字接收选项；请写作 { $example }。

# 路径辅助函数的诊断。
stdlib.path.io.failed = 对 { $path } 执行“{ $action }”失败（{ $label }）。
stdlib.path.io.failed_with_detail = 对 { $path } 执行“{ $action }”失败：{ $detail }。
stdlib.path.io.failed_with_label_and_detail = 对 { $path } 执行“{ $action }”失败（{ $label }）：{ $detail }。
stdlib.path.io.not_found = 未找到
stdlib.path.io.permission_denied = 权限被拒绝
stdlib.path.io.already_exists = 已存在
stdlib.path.io.invalid_input = 无效输入
stdlib.path.io.invalid_data = 无效数据
stdlib.path.io.timed_out = 已超时
stdlib.path.io.interrupted = 已中断
stdlib.path.io.would_block = 将会阻塞
stdlib.path.io.write_zero = 写入零字节
stdlib.path.io.unexpected_eof = 意外的文件结尾
stdlib.path.io.broken_pipe = 管道中断
stdlib.path.io.connection_refused = 连接被拒绝
stdlib.path.io.connection_reset = 连接被重置
stdlib.path.io.connection_aborted = 连接被中止
stdlib.path.io.not_connected = 尚未连接
stdlib.path.io.addr_in_use = 地址已被占用
stdlib.path.io.addr_not_available = 地址不可用
stdlib.path.io.out_of_memory = 内存不足
stdlib.path.io.unsupported = 不受支持
stdlib.path.io.file_too_large = 文件过大
stdlib.path.io.resource_busy = 资源忙
stdlib.path.io.executable_busy = 可执行文件忙
stdlib.path.io.deadlock = 死锁
stdlib.path.io.crosses_devices = 跨越设备
stdlib.path.io.too_many_links = 链接过多
stdlib.path.io.invalid_filename = 无效的文件名
stdlib.path.io.arg_list_too_long = 参数列表过长
stdlib.path.io.stale_handle = 失效的网络文件句柄
stdlib.path.io.storage_full = 存储空间已满
stdlib.path.io.not_seekable = 无法定位
stdlib.path.io.network_down = 网络已中断
stdlib.path.io.network_unreachable = 网络不可达
stdlib.path.io.host_unreachable = 主机不可达
stdlib.path.io.other = 输入输出错误
stdlib.path.action.canonicalize = 规范化
stdlib.path.action.open_directory = 打开目录
stdlib.path.action.stat = 查询信息
stdlib.path.action.read = 读取
stdlib.path.action.open_file = 打开文件
stdlib.path.with_suffix.empty_separator = with_suffix 需要非空的分隔符。
stdlib.path.relative_to.mismatch = { $path } 不是相对于 { $root } 的路径。
stdlib.path.expanduser.unsupported = 不支持针对特定用户展开 ~。
stdlib.path.expanduser.no_home = 无法展开 ~：未设置任何主目录环境变量。
stdlib.path.contents.file_too_large = 文件“{ $path }”超过 { $limit } 字节的读取上限。
stdlib.path.contents.not_regular_file = 文件“{ $path }”不是普通文件。
stdlib.path.contents.outside_workspace = 文件“{ $path }”位于工作区之外；文件读取过滤器仅在配置的工作区根目录内读取。
stdlib.path.contents.unsupported_encoding = 不支持的编码“{ $encoding }”。
stdlib.path.contents.utf8_decoder_stalled = 无法将“{ $path }”解码为 UTF-8：解码器停滞。
stdlib.path.hash.unsupported_algorithm = 不支持的散列算法“{ $algorithm }”。
stdlib.path.hash.unsupported_algorithm_legacy = 不支持的散列算法“{ $algorithm }”（请启用特性“{ $feature }”）。

# 集合辅助函数的诊断。
stdlib.collections.flatten.expected_sequence = flatten 期望序列元素，却发现 { $kind }。
stdlib.collections.flatten.depth_limit = flatten 超过了 { $limit } 的嵌套深度限制。
stdlib.collections.flatten.item_limit = flatten 超过了 { $limit } 个保留项的限制。
stdlib.collections.flatten.visit_limit = flatten 超过了 { $limit } 个遍历访问的限制。
stdlib.collections.compact.not_sequence = compact 期望序列，却发现 { $kind }。
stdlib.collections.group_by.empty_attribute = group_by 需要非空的属性。
stdlib.collections.group_by.unresolved = group_by 无法在类型为 { $kind } 的元素上解析“{ $attr }”。
stdlib.collections.key.invalid_value = { $filter } 拒绝了一个被引擎标记为无效的值。
stdlib.collections.key.occurrence_limit = { $filter } 拒绝了一个键：候选键的结构哈希访问的值出现总数超过 { $limit }。
stdlib.collections.key.depth_limit = { $filter } 拒绝了一个嵌套深度超过 { $limit } 层的键。
stdlib.collections.key.byte_limit = { $filter } 拒绝了一个键：候选键的结构哈希所处理的字符串和字节内容总计超过 { $limit } 字节。

# 时间辅助函数的诊断。
stdlib.time.offset.invalid = now 的偏移“{ $offset }”无效：应为“+HH:MM[:SS]”或“Z”。
stdlib.time.timedelta.overflow = 累加 { $component } 时 timedelta 溢出。
stdlib.time.label.weeks = 周
stdlib.time.label.days = 天
stdlib.time.label.hours = 小时
stdlib.time.label.minutes = 分钟
stdlib.time.label.seconds = 秒
stdlib.time.label.milliseconds = 毫秒
stdlib.time.label.microseconds = 微秒
stdlib.time.label.nanoseconds = 纳秒

# which 辅助函数的诊断。
stdlib.which.not_found = [netsuke::jinja::which::not_found] 检查了 { $count } 个 PATH 条目后仍未找到命令“{ $command }”。预览：{ $preview }
stdlib.which.not_found.hint.cwd_auto = auto 模式仅搜索 PATH 中明确指定的目录。
stdlib.which.not_found.hint.cwd_always = always 模式先搜索当前目录，再搜索 PATH 中指定的目录。
stdlib.which.not_found.hint.workspace = 要递归搜索工作区树，请使用 cwd_mode="workspace-recursive"。
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] “{ $path }”中的命令“{ $command }”不存在或不可执行。
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <空>
stdlib.which.path_entry.non_utf8 = 第 { $index } 个 PATH 条目包含非 UTF-8 字符；Netsuke 需要 UTF-8 路径。
stdlib.which.command.empty = which 需要非空的字符串。
stdlib.which.cwd_mode.invalid = cwd_mode 必须为 'auto'、'always'、'never' 或 'workspace-recursive'；得到的是 '{ $mode }'。
stdlib.which.cwd.resolve_failed = 无法确定当前目录：{ $details }。
stdlib.which.cwd.non_utf8 = 当前目录包含非 UTF-8 的部分。
stdlib.which.canonicalize_failed = 无法规范化“{ $path }”：{ $details }。
stdlib.which.is_executable = 无法判断“{ $path }”是否可执行：{ $details }。
stdlib.which.canonicalize_non_utf8 = 规范路径包含非 UTF-8 的部分。
stdlib.which.workspace_non_utf8 = 解析命令“{ $command }”时，工作区路径包含非 UTF-8 的部分：{ $path }。
stdlib.which.walkdir_error = 解析命令时遍历工作区出错：{ $details }。

# 标准库注册。
stdlib.register.open_dir = 无法为注册 stdlib 打开当前目录。
stdlib.register.resolve_dir = 无法为注册 stdlib 确定当前目录。
stdlib.register.dir_non_utf8 = 当前目录包含非 UTF-8 的部分：{ $path }。

# 无障碍输出模式的状态报告。
status.state.pending = 等待中
status.state.running = 进行中
status.state.done = 已完成
status.state.failed = 已失败
status.stage.label = 阶段 { $current }/{ $total }：{ $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label }（{ $task_progress }）
status.task.progress_label = 任务 { $current }/{ $total }
status.task.progress_update = { $task }：{ $description }
status.stage.manifest_ingestion = 正在读取清单文件
status.stage.initial_yaml_parsing = 正在解析 YAML 文档
status.stage.template_expansion = 正在展开模板指令
status.stage.final_rendering = 正在反序列化并渲染清单的取值
status.stage.ir_generation_validation = 正在构建并校验依赖图
status.stage.ninja_synthesis = 正在合成 Ninja 构建计划
status.stage.ninja_synthesis_execute = 正在合成 Ninja 计划并运行 { $tool }
status.stage.graph_rendering = 正在渲染图产物
status.stage.graph_rendering_with_tool = 正在渲染 { $tool }
status.complete = { $tool } 已完成。
status.timing.summary_header = 各阶段耗时汇总：
status.timing.stage_line = - { $label }：{ $duration }
status.timing.total_line = 流水线总耗时：{ $duration }
status.tool.build = 构建
status.tool.clean = 清理
status.tool.graph = 图
status.tool.graph_html = 图（HTML）
status.tool.generate = 生成
status.tool.help_targets = 目标帮助

# 图的 HTML 渲染文案。
graph.html.title = Netsuke 构建图
graph.html.heading = Netsuke 构建图
graph.html.description = 由 Netsuke 渲染的构建图
graph.html.outline.summary = 目标与依赖（文本大纲）
graph.html.outline.no_inputs = 无输入
graph.html.noscript.notice = JavaScript 已禁用。上面的文本大纲即完整的图；其后是 DOT 源码。
graph.projection.edge_budget_exceeded = 图投影需要 { $required } 条依赖到输出的边，但上限是 { $limit }。
graph.projection.byte_budget_exceeded = 图投影需要大约 { $required } 字节，但上限是 { $limit }。
graph.projection.reference_budget_exceeded = 图投影需要 { $required } 个节点或默认目标引用，但上限是 { $limit }。
graph.render.budget_exceeded = 渲染后的图产物至少需要 { $required } 字节，但上限为 { $limit } 字节。

# 无障碍输出的语义前缀。
semantic.prefix.error = 错误：
semantic.prefix.warning = 警告：
semantic.prefix.success = 成功：
semantic.prefix.info = 信息：
semantic.prefix.timing = 耗时：
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# 供译者参考的复数形式示例。
# 中文没有语法上的复数变化，因此 CLDR 只有 `other` 一个类别。
example.files_processed = { $count ->
   *[other] 已处理 { $count } 个文件。
}

example.errors_found = { $count ->
    [0] 未发现错误。
   *[other] 发现 { $count } 个错误。
}
manifest.budget.exceeded = 清单资源预算在 { $stage } 阶段达到 { $limit } 后耗尽。

cli.flag.env_allow_var.help = 允许清单 env() 助手使用的环境变量。
cli.flag.env_block_var.help = 清单 env() 助手阻止使用的环境变量。

# 清单静态检查（`netsuke check`）。
cli.subcommand.check.about = 在不生成或运行构建的情况下检查清单。
cli.subcommand.check.long_about = 检查所选清单中虽能解析、但很可能有误、不安全、不可移植或不利于缓存的写法。
cli.subcommand.check.flag.rule.help = 以 NAME=SEVERITY 的形式设置规则或类别的严重级别。
cli.subcommand.check.flag.fail_on.help = 使发现项导致命令失败的严重级别。
cli.subcommand.check.flag.limit.help = 报告的发现项上限；0 表示全部报告。
cli.subcommand.check.flag.explain.help = 输出规则参考，而不检查清单。
check.threshold_exceeded = 发现项已达到 { $severity } 阈值：已报告 { $reported } 项中的 { $failing } 项。
check.threshold_exceeded.help = 请修正已报告的发现项，调整 --rule，或放宽 --fail-on。
check.summary.counts = 检查结果 — 错误：{ $errors }，警告：{ $warnings }，建议：{ $advice }，已抑制：{ $suppressed }。
check.summary.clean = 没有发现项。
check.summary.truncated = 显示 { $shown } 项发现；--limit 略去了另外 { $omitted } 项。
check.rule.malformed = 选择器 { $selector } 未写成 NAME=SEVERITY 的形式。
check.rule.unknown = 选择器指定的 { $name } 既不是规则也不是类别。
check.rule.severity = 选择器 { $name } 指定的严重级别 { $severity } 无效；应为 { $values } 之一。
check.fail_on.invalid = 未知的失败阈值 { $value }；应为 { $values } 之一。
check.source_index = 无法为诊断在第 { $line } 行索引 { $path }：{ $reason }。
status.tool.check = 检查

# 自动配置发现消息。
config.discovery.dangling_link = 符号链接的目标缺失。
config.discovery.present_without_layer = 条目存在但未提供任何配置层。
config.discovery.inspection_failed = 无法检查该条目。

# 受信任的 shell 解析。选择器标记是小写诊断标识符；其周围的文字会被翻译，占位符承载程序生成的片段，其中的内部词语保持为标识符。
shell_selection.unknown = shell“{ $name }”既不是内置 shell，也不是操作员声明的 shell。
shell_selection.unsupported = 内置 shell“{ $name }”在此主机上不受支持。
shell_selection.unavailable = { $cause ->
    [search_path_unset] 受信任的 PATH 未设置，因此无法解析 shell“{ $name }”。
    [no_admissible] 没有任何 PATH 条目是可接受的绝对目录，因此无法解析 shell“{ $name }”。跳过的 PATH 条目：{ $skipped }。
    [not_on_search_path] shell“{ $name }”的可执行文件“{ $executable }”不在任何可接受的 PATH 目录中。跳过的 PATH 条目：{ $skipped }。第一个不可用的条目：{ $first_unusable }。
    [system_location_directory] shell“{ $name }”的受信任 Windows PowerShell 位置在此主机上不可用。
    [system_location_missing] shell“{ $name }”的受信任 Windows PowerShell 可执行文件在 { $expected } 处缺失。
    [system_location_not_regular] shell“{ $name }”的受信任 Windows PowerShell 路径不是普通文件：{ $expected }。
    [system_location_inspection] 无法检查 shell“{ $name }”的受信任 Windows PowerShell 路径。
    [missing] shell“{ $name }”的可执行文件“{ $executable }”不存在。
    [unusable] 无法执行 shell“{ $name }”的可执行文件“{ $executable }”：{ $reason }。
    [unsafe_name] shell“{ $name }”的可执行文件“{ $executable }”不是安全的 Windows 文件名。跳过的 PATH 条目：{ $skipped }。
   *[inspection] 检查 shell“{ $name }”的可执行文件失败。跳过的 PATH 条目：{ $skipped }。
}
shell_selection.misconfigured = { $fault ->
    [reserved] { $key } 处的 shell 定义将名称指定为“{ $name }”，而这是内置 shell。
    [duplicate] { $key } 处的 shell 定义将名称指定为“{ $name }”，而较早的定义已声明该名称。
   *[spelling] { $key } 处的 shell 定义将名称指定为“{ $name }”，但其可执行文件在此主机上不是有效拼写。
}
shell_selection.environment.value = { $fault ->
    [not_unicode] { $variable } 的值不是有效的 Unicode。
    [nul] { $variable } 的值包含 NUL 字符。
   *[empty] { $variable } 的值为空。
}
shell_selection.environment.entry = { $fault ->
    [blank] 去除空格和制表符后，{ $variable } 的第 { $index } 个条目为空。
   *[malformed] { $variable } 的第 { $index } 个条目不是有效的扩展名。
}
shell_selection.help.registry = 请选择此主机支持的内置 shell（{ $builtins }），或使用 [[shells]] 配置键声明一个 shell。
shell_selection.help.install = 请安装该 shell 指定的程序，或使用 [[shells]] 配置键将定义指向绝对可执行文件。
shell_selection.help.environment = 请用以下命令列出 { $variable } 的条目（从零开始编号）：{ $command }
