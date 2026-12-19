# Netsuke CLI localisation resources.

runner.io.dyndep.retention = Failed to apply generated dyndep retention beneath { $path }.
runner.io.dyndep.alias = The generated dyndep path { $path } is a symbolic link, junction, or not a directory; replace it with a real directory.
runner.io.dyndep.open = Failed to open the generated dyndep directory { $path }.
runner.io.phony.inspect = Failed to inspect the reserved phony state at { $path }.
runner.io.phony.reset = Failed to clear the reserved phony state at { $path }.
cli.about = Netsuke compiles YAML + Jinja manifests into Ninja build plans.
cli.long_about = Netsuke transforms YAML + Jinja manifests into reproducible Ninja graphs and runs Ninja with safe defaults.
cli.usage = { $usage }

# Root-level flag help text.
cli.flag.file.help = Path to the Netsuke manifest file to use.
cli.flag.directory.help = Run as if started in this directory.
cli.flag.config.help = Path to a configuration file, bypassing automatic discovery.
cli.flag.jobs.help = Set the number of parallel build jobs.
cli.flag.verbose.help = Enable verbose diagnostic logging and completion timing summaries.
cli.flag.locale.help = Locale tag for CLI copy (for example: en-US, es-ES).
cli.flag.fetch_allow_scheme.help = Additional URL schemes allowed for the fetch helper.
cli.flag.fetch_allow_host.help = Hostnames that are permitted when default deny is enabled.
cli.flag.fetch_block_host.help = Hostnames that are always blocked, even when allowed elsewhere.
cli.flag.fetch_default_deny.help = Deny all hosts by default; only allow the declared allowlist.
cli.flag.trust_project_fetch_policy.help = Allow project configuration to widen fetch-policy grants.

cli.flag.manifest_evaluation_fuel.help = Limit MiniJinja instructions for each manifest evaluation.
cli.flag.manifest_fuel.help = Limit MiniJinja instructions across one manifest.
cli.flag.manifest_rendered_value_bytes.help = Limit bytes rendered into one manifest value.
cli.flag.manifest_rendered_manifest_bytes.help = Limit total bytes rendered across one manifest.
cli.flag.manifest_source_bytes.help = Limit template and macro source bytes consumed per manifest.
cli.flag.manifest_foreach_cardinality.help = Limit values processed by one foreach expansion.
cli.flag.manifest_expanded_entries.help = Limit targets and actions expanded from one manifest.
cli.flag.manifest_expanded_bytes.help = Limit bytes retained by expanded foreach entries.
cli.flag.json.help = Emit machine-readable JSON output.
cli.flag.no_input.help = Never read interactive input.
cli.flag.color.help = Colour output policy (auto, always, never).
cli.flag.emoji.help = Emoji policy (auto, always, never).
cli.flag.progress.help = Progress rendering policy (auto, always, never).
cli.flag.accessibility.help = Accessible output policy (auto, on, off).
cli.flag.default_targets.help = Default build targets when none are specified.

# Subcommand descriptions.
cli.subcommand.build.about = Build targets defined in the manifest (default).
cli.subcommand.build.long_about = Build the requested targets; when none are provided, use the manifest defaults.
cli.subcommand.clean.about = Remove build artefacts via Ninja.
cli.subcommand.clean.long_about = Generate a temporary Ninja file, then run `ninja -t clean`.
cli.subcommand.graph.about = Emit the build dependency graph. Default format is DOT.
cli.subcommand.graph.long_about = Project the parsed Netsuke manifest into a canonical build graph and write it as Graphviz DOT, or as a self-contained HTML page with `--html`. Use `--output <FILE>` to write to a file; `-` writes to stdout.
cli.subcommand.generate.about = Generate the Ninja manifest without running Ninja.
cli.subcommand.generate.long_about = Write the generated Ninja manifest to stdout, or to a file selected with `--output`.
cli.subcommand.help.about = Print the top-level help, or the help for a named topic.
cli.subcommand.help.long_about = With no topic this matches `--help`. Use `help targets` to print the target and action catalogue for the selected manifest.

# Help catalogue headings and markers.
cli.help.actions_heading = Actions:
cli.help.targets_heading = Targets:
cli.help.targets.about = List targets and actions in the selected manifest.
cli.help.targets.flag.edges.help = Include dependency edges and raw recipes in JSON output.
cli.help.default_marker = default
cli.help.conditional_marker = conditional

# Build subcommand flag help text.
cli.subcommand.build.flag.targets.help = Targets to build (uses manifest defaults if omitted).

# Graph subcommand flag help text.
cli.subcommand.graph.flag.html.help = Render the graph as a self-contained HTML page instead of DOT.
cli.subcommand.graph.flag.output.help = Write the graph artefact to FILE; use `-` for stdout.

# Generate subcommand flag help text.
cli.subcommand.generate.flag.output.help = Write the generated Ninja manifest to FILE instead of stdout.

# CLI validation errors.
cli.validation.jobs.invalid_number = { $value } is not a valid number.
cli.validation.jobs.out_of_range = Jobs must be between { $min } and { $max }.
cli.validation.scheme.empty = Scheme must not be empty.
cli.validation.scheme.invalid_start = Scheme '{ $scheme }' must start with an ASCII letter.
cli.validation.scheme.invalid = Invalid scheme '{ $scheme }'.
cli.validation.locale.empty = Locale must not be empty.
cli.validation.locale.invalid = Invalid locale '{ $locale }'.
cli.validation.color.invalid = Invalid color policy '{ $value }'. Valid options: auto, always, never.
cli.validation.emoji.invalid = Invalid emoji policy '{ $value }'. Valid options: auto, always, never.
cli.validation.progress.invalid = Invalid progress policy '{ $value }'. Valid options: auto, always, never.
cli.validation.accessibility.invalid = Invalid accessibility policy '{ $value }'. Valid options: auto, on, off.
cli.validation.config.expected_object = Expected parsed CLI values to serialize to an object, got { $value }.
cli.file.non_utf8 = Manifest path '{ $path }' is not valid UTF-8.
cli.directory.non_utf8 = Working directory path '{ $path }' is not valid UTF-8.

# Clap error messages.
clap-error-missing-argument = Missing required argument: { $argument }
clap-error-missing-subcommand = Missing subcommand. Available options: { $valid_subcommands }
clap-error-unknown-argument = Unknown argument: { $argument }
clap-error-invalid-value = Invalid value for { $argument }: { $value }
clap-error-too-many-values = Unexpected value for { $argument }: { $value }
clap-error-invalid-subcommand = Unknown subcommand: { $subcommand }
# Note: value-validation uses distinct wording from invalid-value to differentiate
# custom validator failures (ErrorKind::ValueValidation) from type mismatches
# (ErrorKind::InvalidValue).
clap-error-value-validation = Validation failed for { $argument }: { $value }
# clap's InvalidUtf8 errors carry no context, so this message must
# stay placeholder-free; the localizer formats it without arguments.
clap-error-invalid-utf8 = Invalid UTF-8 was detected in one or more arguments

# Runner errors and contexts.
runner.manifest.not_found = Manifest '{ $manifest_name }' not found in { $directory }.
runner.manifest.not_found.help = Ensure the manifest exists or pass `--file` with the correct path.
runner.manifest.path_missing_name = Manifest path '{ $path }' has no file name.
runner.manifest.directory_label = directory `{ $directory }`
runner.manifest.current_directory_label = the current directory
runner.manifest.default_not_declared = manifest default '{ $default }' does not name a declared action or target.
runner.context.network_policy = Failed to build the network policy.
runner.context.load_manifest = Failed to load manifest at { $path }.
runner.context.build_graph = Failed to build graph from the manifest.
runner.context.generate_ninja = Failed to generate the Ninja manifest.
runner.context.render_graph = Failed to render the graph artefact.
runner.help.targets_edges_require_json = The --edges option requires root-level --json.
runner.ninja.spawn_failed = Could not start the Ninja program `{ $program }`.
runner.ninja.spawn_failed.help = Install Ninja and make sure `{ $program }` can be executed, or set NETSUKE_NINJA to the path of a Ninja executable.
runner.ninja.build_failed = Ninja reported a build failure { $status }.
runner.ninja.tool_failed = Ninja tool `{ $tool }` reported a failure { $status }.

runner.io.create_temp_file = Failed to create temporary Ninja file.
runner.io.write_temp_ninja = Failed to write temporary Ninja file.
runner.io.flush_temp_ninja = Failed to flush temporary Ninja file.
runner.io.sync_temp_ninja = Failed to sync temporary Ninja file.
runner.io.create_parent_dir = Failed to create parent directory { $path }.
runner.io.create_ninja_file = Failed to create Ninja file at { $path }.
runner.io.write_ninja_file = Failed to write Ninja file at { $path }.
runner.io.flush_ninja_file = Failed to flush Ninja file at { $path }.
runner.io.sync_ninja_file = Failed to sync Ninja file at { $path }.
runner.io.open_ambient_dir = Failed to open ambient directory.
runner.io.no_existing_ancestor = No existing ancestor directory for { $path }.
runner.io.derive_relative_path = Failed to derive relative Ninja path.
runner.io.non_utf8_path = Non-UTF-8 path is not supported (path: { $path }).
runner.io.write_stdout = Failed to write Ninja manifest to stdout.
runner.io.flush_stdout = Failed to flush stdout.
runner.io.dyndep.create_dir = Failed to create the dyndep directory { $path }.
runner.io.dyndep.read = Failed to read generated dyndep file at { $path }.
runner.io.dyndep.write = Failed to write generated dyndep file at { $path }.
runner.io.dyndep.rename = Failed to finalize generated dyndep file at { $path }.
runner.io.dyndep.corrupt = Generated dyndep file at { $path } does not match its expected content; remove that single file and retry.
runner.io.dyndep.temp_collisions = Failed to create a unique temporary dyndep file for { $path } after repeated name collisions.
runner.io.dyndep.too_large = Generated dyndep file at { $path } exceeds the { $limit }-byte verification limit.

# Manifest diagnostics.
manifest.budget.exceeded = Manifest resource budget exhausted during { $stage } after reaching { $limit }.
manifest.parse = Manifest parse failed.
manifest.schema_version.missing = [netsuke::manifest::schema_version] The manifest must declare 'netsuke_version'.
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' must be a semantic-version release in MAJOR.MINOR.0 form.
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } declares manifest schema { $declared }, but this Netsuke supports schema { $supported }.
manifest.schema_version.help = Declare the exact supported schema release in MAJOR.MINOR.0 form, without prerelease or build metadata.
manifest.structure_error = Manifest structure error in { $name }: { $details }
manifest.yaml.parse = YAML parse error at line { $line }, column { $column }: { $details }
manifest.yaml.label = invalid YAML
manifest.yaml.hint.tabs = YAML does not permit tabs; use spaces for indentation.
manifest.yaml.hint.list_item = YAML list items must start with a '-' and be properly indented.
manifest.yaml.hint.expected_colon = This looks like a mapping entry; missing a ':' after the key.
manifest.yaml.hint.mapping_values = YAML mappings require values after ':' (or a nested block).
manifest.yaml.hint.invalid_token = YAML token is invalid or unexpected.
manifest.yaml.hint.escape = Escape backslashes or remove invalid escape sequences.
manifest.env.missing = A required environment variable is not set.
manifest.env.invalid_utf8 = An environment variable contains invalid UTF-8.
manifest.env.blocked = Access to an environment variable is blocked.
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = env default must be a string, received { $kind }.
manifest.vars.not_object = Manifest `vars` must be a map/object.
manifest.vars.reserved_name = Manifest `vars` key '{ $name }' is reserved for a built-in template helper; rename the variable.
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] Template overlay '{ $name }' collides with the { $kind } namespace; rename the overlay.
manifest.read_failed = Failed to read manifest at { $path }.
manifest.resolve_workspace_root = Failed to resolve workspace root.
manifest.workspace_non_utf8 = Workspace root path '{ $path }' is not valid UTF-8.
manifest.path_non_utf8 = Manifest '{ $manifest }' path is not valid UTF-8: { $path }.
manifest.path_missing_name = Manifest path '{ $path }' has no file name.
manifest.open_workspace_failed = Failed to open workspace { $workspace } for manifest { $manifest }.
manifest.foreach.not_iterable = `foreach` expression is not iterable.
manifest.foreach.serialise_item = Failed to serialise foreach item.
manifest.when.empty = `when` expression must not be empty.
manifest.when.eval_error = Failed to evaluate `when` expression '{ $expr }'.
manifest.when.template_error = Failed to render `when` template '{ $expr }'.
manifest.target.vars_not_object = Target `vars` must be an object, got { $value }.
manifest.vars.entry_not_object = Manifest `vars` entry must be an object.
manifest.field_not_string = Field '{ $field }' must be a string.
manifest.expression.parse_error = Failed to parse { $name } expression.
manifest.expression.eval_error = Failed to evaluate { $name } expression.

# Manifest macro diagnostics.
manifest.macro.signature_missing_identifier = Macro signature is missing an identifier.
manifest.macro.signature_missing_params = Macro signature is missing parameters.
manifest.macro.compile_failed = Failed to compile macro { $name }.
manifest.macro.sequence_invalid = Macros must be defined as a mapping of names to templates.
manifest.macro.register_failed = Failed to register manifest macros.
manifest.macro.not_initialised = Macro environment is not initialised.
manifest.macro.caller_invalid = Macro caller must be a string.
manifest.macro.template_load_failed = Failed to load macro template.
manifest.macro.init_failed = Failed to initialize macro environment.
manifest.macro.missing = Macro { $name } is missing.
manifest.macro.call_block_order_hint = A call block reached the global macro fallback. Move a called macro that is defined later before the caller. Reordering cannot fix a call block reached from an expression-form `when`; avoid it on that path.

# Manifest glob errors.
manifest.glob.unmatched_brace = Invalid glob pattern '{ $pattern }': unmatched '{ $character }' at position { $position }.
manifest.glob.invalid_pattern = Invalid glob pattern '{ $pattern }': { $detail }.
manifest.glob.unknown_pattern_error = unknown pattern error.
manifest.glob.io_failed = Glob failed for '{ $pattern }': { $detail }.
manifest.glob.unknown_io_error = unknown IO error.
manifest.command_list_empty = The 'command' field must not be empty: provide a command string or a non-empty list.
manifest.command_isolation_recipe = The 'command_isolation' field requires a command-list recipe.
manifest.command_isolation_scalar = 'command_isolation: isolated' requires a command list.
manifest.console_dependency_only = Dependency-only entries cannot select the console pool.

# IR errors.
ir.rule_not_found = Rule '{ $rule }' referenced by target '{ $target }' was not found.
ir.multiple_rules = Target '{ $target }' must reference a single rule, got { $rules }.
ir.multiple_rules_truncated = Target '{ $target }' must reference a single rule, got { $rules } and { $omitted ->
    [one] { $omitted } more name.
   *[other] { $omitted } more names.
}
ir.empty_rule = Target '{ $target }' must reference a rule.
ir.duplicate_outputs = Duplicate outputs detected: { $outputs }.
ir.circular_dependency = Circular dependency detected: { $cycle }.
ir.action_serialisation = Failed to serialise action: { $details }.
ir.invalid_command = Invalid command interpolation: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = recipe marker inside a protected shell region
ir.invalid_command_reason.marker_in_here_string = recipe marker inside a PowerShell here-string
ir.invalid_command_reason.marker_in_raw_argument = recipe marker inside raw native command arguments
ir.invalid_command_reason.escape_before_marker = escape sequence before a recipe marker
ir.invalid_command_reason.unsupported_marker_position = recipe marker at an unsupported source position
ir.invalid_command_reason.unmatched_backtick = unmatched backtick
ir.invalid_command_reason.unparseable_command = unparseable shell syntax
ir.invalid_command_reason.ambiguous_ansi_c_quote = escape-bearing ANSI-C quote
ir.heredoc_delimiter_reason.missing_delimiter = unsupported heredoc delimiter syntax: missing delimiter
ir.heredoc_delimiter_reason.unclosed_quote = unsupported heredoc delimiter syntax: unclosed quote
ir.heredoc_delimiter_reason.trailing_backslash = unsupported heredoc delimiter syntax: trailing backslash
ir.heredoc_delimiter_reason.line_continuation = unsupported heredoc delimiter syntax: line continuation
ir.heredoc_delimiter_reason.unsupported_expansion = unsupported heredoc delimiter syntax: expansion
ir.heredoc_delimiter_reason.unsupported_command_substitution = unsupported heredoc delimiter syntax: command substitution
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = unsupported heredoc delimiter syntax: rendered delimiter
ir.heredoc_boundary_reason.foreign_frame = unsupported heredoc boundary: declaration and command line span regions
ir.heredoc_boundary_reason.backtick_newline = unsupported heredoc boundary: command substitution newline
ir.heredoc_boundary_reason.arithmetic_newline = unsupported heredoc boundary: arithmetic expansion newline
ir.heredoc_boundary_reason.parameter_expansion_newline = unsupported heredoc boundary: parameter expansion newline
ir.unplaced_case = Unsupported command substitution: 'case' outside a recognized command position (write it first in the substitution, after a separator, or at the start of a brace group).
ir.ambiguous_substitution_boundary = Ambiguous command substitution boundary at character { $position }; separate the substitution closer from a following '#'.
ir.unfinished_power_shell_region = PowerShell command-list entry { $entry } ends inside { $region }; close that region or merge the entry with the next one.
ir.recipe_expansion_budget_exceeded = Recipe expansion exceeded the manifest byte budget at limit { $limit }.

# Ninja generation errors.
ninja_gen.missing_action = Missing action '{ $id }' referenced by a build edge.
ninja_gen.invalid_action_id = Action identifier '{ $id }' is not a valid Ninja rule name; identifiers must be non-empty and use only ASCII letters and digits, '_', '.' and '-'.
ninja_gen.reserved_action_id = Action identifier '{ $id }' names Ninja's built-in rule; choose a different action key.
ninja_gen.console_dependency_only = Build edge '{ $output }' cannot select the console pool because its action is dependency-only.
ninja_gen.console_pool_conflict = Build edge '{ $output }' selects the console pool but its action requests custom pool '{ $pool }'.
ninja_gen.format = Failed to format the Ninja manifest output.
ninja_gen.dyndep_files_required = This build requires a generated Ninja bundle; use `netsuke build`, `netsuke clean`, or `netsuke generate` so the dyndep files are materialized.
ninja_gen.reserved_output_path = The path '{ $path }' is reserved for Netsuke's generated build state.
ninja_gen.unsupported_path_character = The path '{ $path }' contains the unsupported Ninja path character '{ $character }'.
ninja_gen.progress.inline = Building { $name }
ninja_gen.progress.command_list = { $count ->
    [one] Building { $name } ({ $count } command)
   *[other] Building { $name } ({ $count } commands)
}

# Host pattern validation.
host_pattern.empty = Host pattern must not be empty.
host_pattern.contains_scheme = Host pattern '{ $pattern }' must not include a URL scheme.
host_pattern.contains_slash = Host pattern '{ $pattern }' must not include '/'.
host_pattern.missing_suffix = Host pattern '{ $pattern }' must include a suffix after '*.'.
host_pattern.empty_label = Host pattern '{ $pattern }' contains an empty label.
host_pattern.invalid_chars = Host pattern '{ $pattern }' contains invalid characters.
host_pattern.invalid_label_edge = Host pattern '{ $pattern }' labels must not start or end with '-'.
host_pattern.label_too_long = Host pattern '{ $pattern }' contains a label longer than 63 characters.
host_pattern.too_long = Host pattern '{ $pattern }' exceeds the 255 character limit.

# Network policy.
network_policy.scheme.empty = Scheme must not be empty.
network_policy.scheme.invalid = Scheme '{ $scheme }' contains invalid characters.
network_policy.allowlist.empty = Host allowlist must not be empty.
network_policy.scheme.not_allowed = Scheme '{ $scheme }' is not allowed.
network_policy.missing_host = URL is missing a host.
network_policy.host.blocked = Host '{ $host }' is blocked by policy.
network_policy.host.not_allowlisted = Host '{ $host }' is not on the allowlist.

# Stdlib configuration.
stdlib.config.default_fetch_cache_invalid = Default fetch cache path must be relative.
stdlib.config.default_which_cache_invalid = Default which cache capacity must be positive.
stdlib.config.workspace_root_absolute = Workspace root path must be absolute.
stdlib.config.fetch_response_limit_positive = Fetch response limit must be positive.
stdlib.config.file_read_limit_positive = File read limit must be positive.
stdlib.config.command_output_limit_positive = Command output capture limit must be positive.
stdlib.config.command_stream_limit_positive = Command stream limit must be positive.
stdlib.config.which_cache_capacity_positive = Which cache capacity must be positive.
stdlib.config.skip_dir_empty = Skip directory entries must not be empty.
stdlib.config.skip_dir_navigation = Skip directory entries must not contain '..'.
stdlib.config.skip_dir_separator = Skip directory entries must not contain path separators.
stdlib.config.fetch_cache_empty = Fetch cache path must not be empty.
stdlib.config.fetch_cache_not_relative = Fetch cache path must be relative, got { $path }.
stdlib.config.fetch_cache_escapes = Fetch cache path must not escape the workspace: { $path }.
stdlib.config.open_workspace_root = Failed to open the current directory as the stdlib workspace root.
stdlib.config.resolve_cwd = Failed to resolve the current directory for the stdlib workspace root.
stdlib.config.cwd_non_utf8 = Current directory contains non-UTF-8 components: { $path }.

# Fetch helper diagnostics.
stdlib.fetch.url_invalid = Invalid URL '{ $url }': { $details }.
stdlib.fetch.disallowed = URL '{ $url }' is disallowed: { $details }.
stdlib.fetch.failed = Failed to fetch '{ $url }': { $details }.
stdlib.fetch.redirect_loop = Redirect loop detected at '{ $url }'.
stdlib.fetch.redirect_limit_exceeded = Redirect limit of { $limit } exceeded while fetching '{ $url }'.
stdlib.fetch.redirect_location_invalid = Invalid redirect location '{ $location }' from '{ $url }': { $details }.
stdlib.fetch.redirect_disallowed = Redirect URL '{ $url }' is disallowed: { $details }.
stdlib.fetch.redirect_location_missing = Redirect response from '{ $url }' did not include a Location header.
stdlib.fetch.cache_read_failed = Failed to read fetch cache entry '{ $name }': { $details }.
stdlib.fetch.cache_open_failed = Failed to open fetch cache entry '{ $name }': { $details }.
stdlib.fetch.response_read_failed = Failed to read response from '{ $url }': { $details }.
stdlib.fetch.response_buffer_overflow = Response buffer overflow while reading '{ $url }'.
stdlib.fetch.cache_write_failed = Failed to write cache for '{ $url }': { $details }.
stdlib.fetch.response_limit_exceeded = Response from '{ $url }' exceeded limit { $limit } bytes.
stdlib.fetch.cache_limit_exceeded = Cached response '{ $name }' exceeded limit { $limit } bytes.
stdlib.fetch.io_failed = { $action } failed for { $path }: { $details }.
stdlib.fetch.action.sync_cache = sync fetch cache
stdlib.fetch.action.create_cache_dir = create fetch cache directory
stdlib.fetch.action.open_cache_dir = open fetch cache directory
stdlib.fetch.action.stat_cache = stat fetch cache entry
stdlib.fetch.action.open_cache_entry = open fetch cache entry

# Command helper diagnostics.
stdlib.command.location = command '{ $command }' in template '{ $template }'
stdlib.command.spawn_failed = Failed to spawn { $location }: { $details }.
stdlib.command.io_failed = { $location } failed: { $details }.
stdlib.command.closed_input_early = Input closed early while writing to the command.
stdlib.command.broken_pipe = Broken pipe while running { $location }: { $details }.
stdlib.command.terminated_by_signal = { $location } terminated by signal.
stdlib.command.exited_with_status = { $location } exited with status { $status }.
stdlib.command.output_limit_exceeded = { $location } exceeded { $mode } { $stream } limit of { $limit } bytes.
stdlib.command.timeout = { $location } timed out after { $seconds } seconds.
stdlib.command.exit_status_suffix = (exit status { $status })
stdlib.command.signal_suffix = (terminated by signal)
stdlib.command.shell.empty = Shell command must not be empty.
stdlib.command.grep.empty_pattern = Grep pattern must not be empty.
stdlib.command.grep.flags_not_string = Grep flags must be strings.
stdlib.command.quote.invalid = Failed to quote { $arg }: { $details }.
stdlib.command.quote.line_break = Arguments containing carriage returns or line feeds cannot be safely quoted.
stdlib.command.input_undefined = Input value is undefined.
stdlib.command.tempfile.root_required = Workspace root is required to create command temp files.
stdlib.command.tempfile.create_failed = Failed to create command tempfile: { $details }.
stdlib.command.options.invalid_utf8 = Command option key must be valid UTF-8.
stdlib.command.option.mode_not_string = Output mode must be a string.
stdlib.command.options.invalid_type = Command options must be an object.
stdlib.command.output.mode_unsupported = Unsupported output mode '{ $mode }'.
stdlib.command.output.mode.capture = capture
stdlib.command.output.mode.streaming = streaming
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } is unavailable under `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote expects a string, received { $kind }.
stdlib.shell.quote.control_character = A value containing a null byte, carriage return, or line feed cannot be quoted.
stdlib.shell.dialect_invalid = Unknown shell dialect { $dialect }; expected one of { $accepted }.
stdlib.shell.dialect_not_string = The shell dialect option must be a string, received { $kind }.
stdlib.shell.join.not_sequence = shell_join expects a sequence, received { $kind }.
stdlib.shell.join.item_not_string = shell_join item { $index } is { $kind }, not a string.
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join would exceed its { $limit }-byte encoded-output ceiling at item { $index }. Shorten the joined sequence.
stdlib.shell.positional_option = { $filter } takes its options by keyword; write { $example }.

# Path helper diagnostics.
stdlib.path.io.failed = { $action } failed for { $path } ({ $label }).
stdlib.path.io.failed_with_detail = { $action } failed for { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = { $action } failed for { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = not found
stdlib.path.io.permission_denied = permission denied
stdlib.path.io.already_exists = already exists
stdlib.path.io.invalid_input = invalid input
stdlib.path.io.invalid_data = invalid data
stdlib.path.io.timed_out = timed out
stdlib.path.io.interrupted = interrupted
stdlib.path.io.would_block = would block
stdlib.path.io.write_zero = write zero
stdlib.path.io.unexpected_eof = unexpected end of file
stdlib.path.io.broken_pipe = broken pipe
stdlib.path.io.connection_refused = connection refused
stdlib.path.io.connection_reset = connection reset
stdlib.path.io.connection_aborted = connection aborted
stdlib.path.io.not_connected = not connected
stdlib.path.io.addr_in_use = address in use
stdlib.path.io.addr_not_available = address not available
stdlib.path.io.out_of_memory = out of memory
stdlib.path.io.unsupported = unsupported
stdlib.path.io.file_too_large = file too large
stdlib.path.io.resource_busy = resource busy
stdlib.path.io.executable_busy = executable busy
stdlib.path.io.deadlock = deadlock
stdlib.path.io.crosses_devices = crosses devices
stdlib.path.io.too_many_links = too many links
stdlib.path.io.invalid_filename = invalid filename
stdlib.path.io.arg_list_too_long = argument list too long
stdlib.path.io.stale_handle = stale network file handle
stdlib.path.io.storage_full = storage full
stdlib.path.io.not_seekable = not seekable
stdlib.path.io.network_down = network down
stdlib.path.io.network_unreachable = network unreachable
stdlib.path.io.host_unreachable = host unreachable
stdlib.path.io.other = io error
stdlib.path.action.canonicalize = canonicalize
stdlib.path.action.open_directory = open directory
stdlib.path.action.stat = stat
stdlib.path.action.read = read
stdlib.path.action.open_file = open file
stdlib.path.with_suffix.empty_separator = with_suffix requires a non-empty separator.
stdlib.path.relative_to.mismatch = { $path } is not relative to { $root }.
stdlib.path.expanduser.unsupported = User-specific ~ expansion is unsupported.
stdlib.path.expanduser.no_home = Cannot expand ~: no home directory environment variables are set.
stdlib.path.contents.unsupported_encoding = Unsupported encoding '{ $encoding }'.
stdlib.path.contents.utf8_decoder_stalled = Could not decode '{ $path }' as UTF-8: the decoder stalled.
stdlib.path.contents.file_too_large = File '{ $path }' exceeded the read limit of { $limit } bytes.
stdlib.path.contents.not_regular_file = File '{ $path }' is not a regular file.
stdlib.path.contents.outside_workspace = File '{ $path }' is outside the workspace; file-reading filters read only within the configured workspace root.
stdlib.path.hash.unsupported_algorithm = Unsupported hash algorithm '{ $algorithm }'.
stdlib.path.hash.unsupported_algorithm_legacy = Unsupported hash algorithm '{ $algorithm }' (enable feature '{ $feature }').

# Collection helper diagnostics.
stdlib.collections.flatten.expected_sequence = Flatten expected sequence items but found { $kind }.
stdlib.collections.flatten.depth_limit = Flatten exceeded the nesting depth limit of { $limit }.
stdlib.collections.flatten.item_limit = Flatten exceeded the retained item limit of { $limit } leaves.
stdlib.collections.flatten.visit_limit = Flatten exceeded the traversal visit limit of { $limit } items.
stdlib.collections.compact.not_sequence = compact expects a sequence, received { $kind }.
stdlib.collections.group_by.empty_attribute = group_by requires a non-empty attribute.
stdlib.collections.group_by.unresolved = group_by could not resolve '{ $attr }' on item of kind { $kind }.
stdlib.collections.key.invalid_value = { $filter } refused a value the engine marked invalid.
stdlib.collections.key.occurrence_limit = { $filter } refused a key because the structural hashing allowance of { $limit } value occurrences was exhausted.
stdlib.collections.key.depth_limit = { $filter } refused a key nested deeper than { $limit } levels.
stdlib.collections.key.byte_limit = { $filter } refused a key because the structural hashing allowance of { $limit } bytes was exhausted.

# Time helper diagnostics.
stdlib.time.offset.invalid = now offset '{ $offset }' is invalid: expected '+HH:MM[:SS]' or 'Z'.
stdlib.time.timedelta.overflow = timedelta overflow when adding { $component }.
stdlib.time.label.weeks = weeks
stdlib.time.label.days = days
stdlib.time.label.hours = hours
stdlib.time.label.minutes = minutes
stdlib.time.label.seconds = seconds
stdlib.time.label.milliseconds = milliseconds
stdlib.time.label.microseconds = microseconds
stdlib.time.label.nanoseconds = nanoseconds

# Which helper diagnostics.
stdlib.which.not_found = [netsuke::jinja::which::not_found] command '{ $command }' not found after checking { $count } PATH entries. Preview: { $preview }
stdlib.which.not_found.hint.cwd_auto = Automatic mode searches only directories explicitly named by PATH.
stdlib.which.not_found.hint.cwd_always = Always mode searches only the current directory before directories named by PATH.
stdlib.which.not_found.hint.workspace = To recursively search the workspace tree, use cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] command '{ $command }' at '{ $path }' is missing or not executable.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <empty>
stdlib.which.path_entry.non_utf8 = PATH entry #{ $index } contains non-UTF-8 characters; Netsuke requires UTF-8 paths.
stdlib.which.command.empty = which requires a non-empty string.
stdlib.which.cwd_mode.invalid = cwd_mode must be 'auto', 'always', 'never', or 'workspace-recursive', got '{ $mode }'.
stdlib.which.cwd.resolve_failed = Failed to resolve current directory: { $details }.
stdlib.which.cwd.non_utf8 = Current directory contains non-UTF-8 components.
stdlib.which.canonicalize_failed = Failed to canonicalize '{ $path }': { $details }.
stdlib.which.is_executable = Failed to inspect whether '{ $path }' is executable: { $details }.
stdlib.which.canonicalize_non_utf8 = Canonical path contains non-UTF-8 components.
stdlib.which.workspace_non_utf8 = Workspace path contains non-UTF-8 components while resolving command '{ $command }': { $path }.
stdlib.which.walkdir_error = Workspace traversal error while resolving command: { $details }.

# Stdlib registration.
stdlib.register.open_dir = Failed to open current directory for stdlib registration.
stdlib.register.resolve_dir = Failed to resolve current directory for stdlib registration.
stdlib.register.dir_non_utf8 = Current directory contains non-UTF-8 components: { $path }.

# Status reporting for accessible output mode.
status.state.pending = pending
status.state.running = in progress
status.state.done = done
status.state.failed = failed
status.stage.label = Stage { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = Task { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = Reading manifest file
status.stage.initial_yaml_parsing = Parsing YAML document
status.stage.template_expansion = Expanding template directives
status.stage.final_rendering = Deserializing and rendering manifest values
status.stage.ir_generation_validation = Building and validating dependency graph
status.stage.ninja_synthesis = Synthesizing Ninja build plan
status.stage.ninja_synthesis_execute = Synthesizing Ninja plan and executing { $tool }
status.stage.graph_rendering = Rendering graph artefact
status.stage.graph_rendering_with_tool = Rendering { $tool }
status.complete = { $tool } complete.
status.timing.summary_header = Stage timing summary:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = Total pipeline time: { $duration }
status.tool.build = Build
status.tool.clean = Clean
status.tool.graph = Graph
status.tool.graph_html = Graph (HTML)
status.tool.generate = Generate
status.tool.help_targets = Target help

# Graph HTML renderer strings.
graph.html.title = Netsuke build graph
graph.html.heading = Netsuke build graph
graph.html.description = Build graph rendered by Netsuke
graph.html.outline.summary = Targets and dependencies (text outline)
graph.html.outline.no_inputs = No inputs
graph.html.noscript.notice = JavaScript is disabled. The text outline above is the full graph; the DOT source follows.
graph.projection.edge_budget_exceeded = Graph projection needs { $required } dependency-to-output edges but the limit is { $limit }.
graph.projection.byte_budget_exceeded = Graph projection needs about { $required } bytes but the limit is { $limit }.
graph.projection.reference_budget_exceeded = Graph projection needs { $required } node or default-target references but the limit is { $limit }.
graph.render.budget_exceeded = The rendered graph artefact needs at least { $required } bytes but the limit is { $limit }.

# Accessibility preferences.

# Semantic prefixes for accessible output.
semantic.prefix.error = Error:
semantic.prefix.warning = Warning:
semantic.prefix.success = Success:
semantic.prefix.info = Info:
semantic.prefix.timing = Timing:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# Plural form examples for translators.
# These messages demonstrate Fluent's select expression syntax using CLDR
# plural categories. Note: These require numeric FluentValue arguments to
# properly select variants. Code passes a count with
# `LocalizedMessage::with_count`; an argument attached with `with_arg` is a
# string, so selection falls back to the default variant.
example.files_processed = { $count ->
    [one] Processed { $count } file.
   *[other] Processed { $count } files.
}

example.errors_found = { $count ->
    [0] No errors found.
    [one] { $count } error found.
   *[other] { $count } errors found.
}

cli.flag.env_allow_var.help = Environment variable permitted for the manifest env() helper.
cli.flag.env_block_var.help = Environment variable blocked for the manifest env() helper.
# Manifest linting (`netsuke check`).
cli.subcommand.check.about = Lint the manifest without generating or running a build.
cli.subcommand.check.long_about = Analyse the selected manifest for constructs that parse but are likely erroneous, unsafe, non-portable, or hostile to caching.
cli.subcommand.check.flag.rule.help = Set a rule's or category's severity, written as NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = Severity at which findings fail the command.
cli.subcommand.check.flag.limit.help = Maximum findings to report; 0 reports all of them.
cli.subcommand.check.flag.explain.help = Print the rule reference instead of analysing a manifest.
check.threshold_exceeded = Lint findings reached the { $severity } threshold: { $failing } of { $reported } reported.
check.threshold_exceeded.help = Fix the reported findings, adjust --rule, or relax --fail-on.
check.summary.counts = Lint results — errors: { $errors }, warnings: { $warnings }, advice: { $advice }, suppressed: { $suppressed }.
check.summary.clean = No lint findings.
check.summary.truncated = { $shown ->
    [one] Showing { $shown } finding; --limit omitted { $omitted } more.
   *[other] Showing { $shown } findings; --limit omitted { $omitted } more.
}
check.rule.malformed = Lint selector { $selector } is not written as NAME=SEVERITY.
check.rule.unknown = Lint selector names { $name }, which is neither a rule nor a category.
check.rule.severity = Lint selector { $name } names severity { $severity }; expected one of { $values }.
check.fail_on.invalid = Unknown failure threshold { $value }; expected one of { $values }.
check.source_index = Could not index { $path } for lint diagnostics at line { $line }: { $reason }.
status.tool.check = Check

# Automatic configuration discovery messages.
config.discovery.dangling_link = the symbolic link target is missing.
config.discovery.present_without_layer = the entry exists but supplied no configuration layer.
config.discovery.inspection_failed = the entry could not be inspected.

# Trusted shell resolution. The selector tokens are lowercase diagnostic
# identifiers; the prose around them is translated, and the placeables carry
# program-rendered fragments whose internal words stay as identifiers.
shell_selection.unknown = The shell "{ $name }" is neither a built-in shell nor a shell declared by the operator.
shell_selection.unsupported = The built-in shell "{ $name }" is not supported on this host.
shell_selection.unavailable = { $cause ->
    [search_path_unset] The trusted PATH is not set, so the shell "{ $name }" cannot be resolved.
    [no_admissible] No PATH entry is an admissible absolute directory, so the shell "{ $name }" cannot be resolved. Skipped PATH entries: { $skipped }.
    [not_on_search_path] The executable "{ $executable }" for the shell "{ $name }" is not in any admissible PATH directory. Skipped PATH entries: { $skipped }. First unusable entry: { $first_unusable }.
    [system_location_directory] The trusted Windows PowerShell location for the shell "{ $name }" is unavailable on this host.
    [system_location_missing] The trusted Windows PowerShell executable for the shell "{ $name }" is missing at { $expected }.
    [system_location_not_regular] The trusted Windows PowerShell path for the shell "{ $name }" is not a regular file: { $expected }.
    [system_location_inspection] The trusted Windows PowerShell path for the shell "{ $name }" could not be inspected.
    [missing] The executable "{ $executable }" for the shell "{ $name }" does not exist.
    [unusable] The executable "{ $executable }" for the shell "{ $name }" cannot be executed: { $reason }.
    [unsafe_name] The executable "{ $executable }" for the shell "{ $name }" is not a safe Windows file name. Skipped PATH entries: { $skipped }.
   *[inspection] Inspecting a candidate for the shell "{ $name }" failed. Skipped PATH entries: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] The shell definition at { $key } names "{ $name }", which is a built-in shell.
    [duplicate] The shell definition at { $key } names "{ $name }", which an earlier definition already declares.
   *[spelling] The shell definition at { $key } names "{ $name }", but its executable is not a valid spelling on this host.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] The value of { $variable } is not valid Unicode.
    [nul] The value of { $variable } contains a NUL character.
   *[empty] The value of { $variable } is empty.
}
shell_selection.environment.entry = { $fault ->
    [blank] Entry { $index } of { $variable } is empty after trimming spaces and tabs.
   *[malformed] Entry { $index } of { $variable } is not a valid extension.
}
shell_selection.help.registry = Select a built-in shell supported on this host ({ $builtins }), or declare one with the [[shells]] configuration key.
shell_selection.help.install = Install the program the shell names, or point the definition at an absolute executable with the [[shells]] configuration key.
shell_selection.help.environment = List the { $variable } entries, numbered from zero, with: { $command }
