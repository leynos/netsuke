# Recursos de localización para la CLI de Netsuke.

runner.io.dyndep.retention = No se pudo aplicar la retención del dyndep generado bajo { $path }.
runner.io.dyndep.alias = La ruta dyndep generada { $path } es un enlace simbólico, una unión o no es un directorio; sustitúyala por un directorio real.
runner.io.dyndep.open = No se pudo abrir el directorio dyndep generado { $path }.
runner.io.phony.inspect = No se pudo inspeccionar el estado phony reservado en { $path }.
runner.io.phony.reset = No se pudo limpiar el estado phony reservado en { $path }.
cli.about = Netsuke compila manifiestos YAML + Jinja en planes de compilación Ninja.
cli.long_about = Netsuke transforma manifiestos YAML + Jinja en grafos Ninja reproducibles y ejecuta Ninja con valores seguros.
cli.usage = { $usage }

# Texto de ayuda para opciones globales.
cli.flag.file.help = Ruta al archivo de manifiesto Netsuke.
cli.flag.directory.help = Ejecutar como si se iniciara en este directorio.
cli.flag.config.help = Ruta a un archivo de configuración, omitiendo la detección automática.
cli.flag.jobs.help = Número de trabajos de compilación en paralelo.
cli.flag.verbose.help = Habilitar registro de diagnóstico detallado y resúmenes de tiempo al completar.
cli.flag.locale.help = Etiqueta de idioma para la CLI (por ejemplo: en-US, es-ES).
cli.flag.fetch_allow_scheme.help = Esquemas de URL adicionales permitidos para el ayudante fetch.
cli.flag.fetch_allow_host.help = Nombres de host permitidos cuando la denegación predeterminada está habilitada.
cli.flag.fetch_block_host.help = Nombres de host siempre bloqueados, incluso cuando están permitidos.
cli.flag.fetch_default_deny.help = Denegar todos los hosts por defecto; solo permitir la lista de permitidos.
cli.flag.trust_project_fetch_policy.help = Permitir que la configuración del proyecto amplíe los permisos de la política de fetch.

cli.flag.manifest_evaluation_fuel.help = Limitar las instrucciones de MiniJinja para cada evaluación del manifiesto.
cli.flag.manifest_fuel.help = Limitar las instrucciones de MiniJinja en un manifiesto.
cli.flag.manifest_rendered_value_bytes.help = Limitar los bytes escritos en un valor del manifiesto.
cli.flag.manifest_rendered_manifest_bytes.help = Limitar el total de bytes escritos en un manifiesto.
cli.flag.manifest_source_bytes.help = Limitar los bytes de origen de plantillas y macros consumidos por manifiesto.
cli.flag.manifest_foreach_cardinality.help = Limitar los valores procesados por una expansión foreach.
cli.flag.manifest_expanded_entries.help = Limitar los objetivos y las acciones expandidos desde un manifiesto.
cli.flag.manifest_expanded_bytes.help = Limitar los bytes retenidos por las entradas foreach expandidas.
cli.flag.json.help = Emitir salida JSON legible por máquinas.
cli.flag.no_input.help = No leer nunca entrada interactiva.
cli.flag.color.help = Política de color de salida (auto, always, never).
cli.flag.emoji.help = Política de emoji (auto, always, never).
cli.flag.progress.help = Política de progreso (auto, always, never).
cli.flag.accessibility.help = Política de accesibilidad (auto, on, off).
cli.flag.default_targets.help = Objetivos de compilación predeterminados cuando no se especifica ninguno.

# Descripciones de subcomandos.
cli.subcommand.build.about = Compila objetivos definidos en el manifiesto (predeterminado).
cli.subcommand.build.long_about = Compila los objetivos solicitados; si no se indican, usa los predeterminados del manifiesto.
cli.subcommand.clean.about = Elimina artefactos de compilación mediante Ninja.
cli.subcommand.clean.long_about = Genera un archivo Ninja temporal y ejecuta `ninja -t clean`.
cli.subcommand.graph.about = Emite el grafo de dependencias de compilación. El formato predeterminado es DOT.
cli.subcommand.graph.long_about = Proyecta el manifiesto Netsuke en un grafo canónico y lo escribe en formato Graphviz DOT, o como página HTML autocontenida con `--html`. Use `--output <ARCHIVO>` para escribir a un archivo; `-` escribe en stdout.
cli.subcommand.generate.about = Genera el manifiesto Ninja sin ejecutar Ninja.
cli.subcommand.generate.long_about = Escribe el manifiesto Ninja generado en stdout o en el archivo seleccionado con `--output`.
cli.subcommand.help.about = Imprima la ayuda de nivel superior o la ayuda de un tema determinado.
cli.subcommand.help.long_about = Sin tema, esto coincide con `--help`. Use `help targets` para imprimir el catálogo de objetivos y acciones del archivo seleccionado.

# Help catalogue headings and markers.
cli.help.actions_heading = Acciones:
cli.help.targets_heading = Objetivos:
cli.help.targets.about = Enumerar objetivos y acciones en el manifiesto seleccionado.
cli.help.targets.flag.edges.help = Incluir aristas de dependencias y recetas sin procesar en la salida JSON.
cli.help.default_marker = predeterminado
cli.help.conditional_marker = condicional

# Texto de ayuda para opciones del subcomando build.
cli.subcommand.build.flag.targets.help = Objetivos a compilar (usa los predeterminados del manifiesto si se omite).

# Texto de ayuda para opciones del subcomando graph.
cli.subcommand.graph.flag.html.help = Renderizar el grafo como una página HTML autocontenida en lugar de DOT.
cli.subcommand.graph.flag.output.help = Escribir el artefacto del grafo en ARCHIVO; use `-` para stdout.

# Texto de ayuda para opciones del subcomando generate.
cli.subcommand.generate.flag.output.help = Escribir el manifiesto Ninja generado en ARCHIVO en lugar de stdout.

# Errores de validación de la CLI.
cli.validation.jobs.invalid_number = { $value } no es un número válido.
cli.validation.jobs.out_of_range = El número de trabajos debe estar entre { $min } y { $max }.
cli.validation.scheme.empty = El esquema no debe estar vacío.
cli.validation.scheme.invalid_start = El esquema '{ $scheme }' debe comenzar con una letra ASCII.
cli.validation.scheme.invalid = Esquema no válido '{ $scheme }'.
cli.validation.locale.empty = La configuración regional no debe estar vacía.
cli.validation.locale.invalid = Configuración regional no válida '{ $locale }'.
cli.validation.color.invalid = Política de color no válida '{ $value }'. Opciones válidas: auto, always, never.
cli.validation.emoji.invalid = Política de emoji no válida '{ $value }'. Opciones válidas: auto, always, never.
cli.validation.progress.invalid = Política de progreso no válida '{ $value }'. Opciones válidas: auto, always, never.
cli.validation.accessibility.invalid = Política de accesibilidad no válida '{ $value }'. Opciones válidas: auto, on, off.
cli.validation.config.expected_object = Se esperaba que los valores de la CLI se serializaran como un objeto, se obtuvo { $value }.

# Mensajes de error de Clap.
clap-error-missing-argument = Falta el argumento requerido: { $argument }
clap-error-missing-subcommand = Falta el subcomando. Opciones disponibles: { $valid_subcommands }
clap-error-unknown-argument = Argumento desconocido: { $argument }
clap-error-invalid-value = Valor no válido para { $argument }: { $value }
clap-error-too-many-values = Valor inesperado para { $argument }: { $value }
clap-error-invalid-subcommand = Subcomando desconocido: { $subcommand }
# Nota: value-validation usa una redacción distinta de invalid-value para
# diferenciar errores de validadores personalizados (ErrorKind::ValueValidation)
# de errores de tipo (ErrorKind::InvalidValue).
clap-error-value-validation = Validación fallida para { $argument }: { $value }
clap-error-invalid-utf8 = Se detectó UTF-8 no válido en uno o más argumentos.

# Errores y contextos del runner.
runner.manifest.not_found = No se encontró el manifiesto '{ $manifest_name }' en { $directory }.
runner.manifest.not_found.help = Asegúrese de que el manifiesto exista o use `--file` con la ruta correcta.
runner.manifest.path_missing_name = La ruta del manifiesto '{ $path }' no tiene nombre de archivo.
cli.file.non_utf8 = La ruta del manifiesto '{ $path }' no es UTF-8 válida.
runner.manifest.directory_label = directorio `{ $directory }`
runner.manifest.current_directory_label = el directorio actual
runner.manifest.default_not_declared = El valor predeterminado del manifiesto '{ $default }' no nombra una acción ni un objetivo declarado.
runner.context.network_policy = No se pudo construir la política de red.
runner.context.load_manifest = No se pudo cargar el manifiesto en { $path }.
runner.context.build_graph = No se pudo construir el grafo desde el manifiesto.
runner.context.generate_ninja = No se pudo generar el manifiesto Ninja.
runner.context.render_graph = No se pudo renderizar el artefacto de grafo.
runner.help.targets_edges_require_json = La opción --edges requiere --json en el nivel raíz.
runner.ninja.spawn_failed = No se pudo iniciar el programa Ninja `{ $program }`.
runner.ninja.spawn_failed.help = Instale Ninja y asegúrese de que `{ $program }` sea ejecutable, o establezca NETSUKE_NINJA en la ruta de un ejecutable de Ninja.
runner.ninja.build_failed = Ninja informó de un fallo de compilación { $status }.
runner.ninja.tool_failed = La herramienta Ninja `{ $tool }` informó de un fallo { $status }.

runner.io.create_temp_file = No se pudo crear el archivo Ninja temporal.
runner.io.write_temp_ninja = No se pudo escribir el archivo Ninja temporal.
runner.io.flush_temp_ninja = No se pudo vaciar el archivo Ninja temporal.
runner.io.sync_temp_ninja = No se pudo sincronizar el archivo Ninja temporal.
runner.io.create_parent_dir = No se pudo crear el directorio padre { $path }.
runner.io.create_ninja_file = No se pudo crear el archivo Ninja en { $path }.
runner.io.write_ninja_file = No se pudo escribir el archivo Ninja en { $path }.
runner.io.flush_ninja_file = No se pudo vaciar el archivo Ninja en { $path }.
runner.io.sync_ninja_file = No se pudo sincronizar el archivo Ninja en { $path }.
runner.io.open_ambient_dir = No se pudo abrir el directorio ambiental.
cli.directory.non_utf8 = La ruta del directorio de trabajo no es un UTF-8 válido. ({ $path })
runner.io.no_existing_ancestor = No hay un directorio antecesor existente para { $path }.
runner.io.derive_relative_path = No se pudo derivar la ruta relativa de Ninja.
runner.io.non_utf8_path = No se admiten rutas no UTF-8 (ruta: { $path }).
runner.io.write_stdout = No se pudo escribir el manifiesto Ninja en stdout.
runner.io.flush_stdout = No se pudo vaciar stdout.
runner.io.dyndep.create_dir = No se pudo crear el directorio dyndep { $path }.
runner.io.dyndep.read = No se pudo leer el archivo dyndep generado en { $path }.
runner.io.dyndep.write = No se pudo escribir el archivo dyndep generado en { $path }.
runner.io.dyndep.rename = No se pudo finalizar el archivo dyndep generado en { $path }.
runner.io.dyndep.corrupt = El archivo dyndep generado en { $path } no coincide con el contenido esperado; elimine solo ese archivo y vuelva a intentarlo.
runner.io.dyndep.temp_collisions = No se pudo crear un archivo dyndep temporal único para { $path } tras repetidas colisiones de nombres.
runner.io.dyndep.too_large = El archivo dyndep generado en { $path } supera el límite de verificación de { $limit } bytes.

# Diagnósticos del manifiesto.
manifest.parse = Falló el análisis del manifiesto.
manifest.schema_version.missing = [netsuke::manifest::schema_version] El manifiesto debe declarar 'netsuke_version'.
manifest.schema_version.invalid = [netsuke::manifest::schema_version] 'netsuke_version' debe ser una versión de lanzamiento semántica con el formato MAJOR.MINOR.0.
manifest.schema_version.unsupported = [netsuke::manifest::schema_version] { $name } declara el esquema del manifiesto { $declared }, pero Netsuke admite el esquema { $supported }.
manifest.schema_version.help = Declara la versión exacta del esquema admitida con el formato MAJOR.MINOR.0, sin metadatos de prelanzamiento ni de compilación.
manifest.structure_error = Error de estructura del manifiesto en { $name }: { $details }
manifest.yaml.parse = Error de YAML en la línea { $line }, columna { $column }: { $details }
manifest.yaml.label = YAML inválido
manifest.yaml.hint.tabs = YAML no permite tabulaciones; use espacios para la sangría.
manifest.yaml.hint.list_item = Los elementos de lista YAML deben comenzar con '-' y estar bien indentados.
manifest.yaml.hint.expected_colon = Falta un ':' después de la clave en el mapeo.
manifest.yaml.hint.mapping_values = Los mapeos YAML requieren valores después de ':'.
manifest.yaml.hint.invalid_token = Token YAML inválido o inesperado.
manifest.yaml.hint.escape = Escapa las barras inversas o elimina secuencias inválidas.
manifest.env.missing = Una variable de entorno requerida no está establecida.
manifest.env.invalid_utf8 = Una variable de entorno contiene UTF-8 inválido.
manifest.env.blocked = El acceso a una variable de entorno está bloqueado.
manifest.env.args_error = [netsuke::jinja::env::args] { $details }
manifest.env.default_not_string = El default de env debe ser una cadena, se recibió { $kind }.
manifest.vars.not_object = `vars` del manifiesto debe ser un mapa/objeto.
manifest.vars.reserved_name = La clave `vars` '{ $name }' del manifiesto está reservada para una función auxiliar de plantillas integrada; renombre la variable.
manifest.overlay.name_collision = [netsuke::manifest::overlay::collision] La superposición de plantilla '{ $name }' entra en conflicto con el espacio de nombres { $kind }; renombre la superposición.
manifest.read_failed = No se pudo leer el manifiesto en { $path }.
manifest.resolve_workspace_root = No se pudo resolver la raíz del workspace.
manifest.workspace_non_utf8 = La ruta de la raíz del workspace '{ $path }' no es UTF-8 válida.
manifest.path_non_utf8 = La ruta del manifiesto '{ $manifest }' no es UTF-8 válida: { $path }.
manifest.path_missing_name = La ruta del manifiesto '{ $path }' no tiene nombre de archivo.
manifest.open_workspace_failed = No se pudo abrir el workspace { $workspace } para el manifiesto { $manifest }.
manifest.foreach.not_iterable = La expresión `foreach` no es iterable.
manifest.foreach.serialise_item = No se pudo serializar el elemento de foreach.
manifest.when.empty = La expresión `when` no debe estar vacía.
manifest.when.eval_error = No se pudo evaluar la expresión `when` '{ $expr }'.
manifest.when.template_error = No se pudo renderizar la plantilla `when` '{ $expr }'.
manifest.target.vars_not_object = `vars` del objetivo debe ser un objeto, se obtuvo { $value }.
manifest.vars.entry_not_object = La entrada `vars` del manifiesto debe ser un objeto.
manifest.field_not_string = El campo '{ $field }' debe ser una cadena.
manifest.expression.parse_error = No se pudo analizar la expresión { $name }.
manifest.expression.eval_error = No se pudo evaluar la expresión { $name }.

# Diagnósticos de macros del manifiesto.
manifest.macro.signature_missing_identifier = La firma de la macro no tiene identificador.
manifest.macro.signature_missing_params = La firma de la macro no tiene parámetros.
manifest.macro.compile_failed = No se pudo compilar la macro { $name }.
manifest.macro.sequence_invalid = Las macros deben definirse como un mapa de nombres a plantillas.
manifest.macro.register_failed = No se pudieron registrar las macros del manifiesto.
manifest.macro.not_initialised = El entorno de macros no está inicializado.
manifest.macro.caller_invalid = El llamador de la macro debe ser una cadena.
manifest.macro.template_load_failed = No se pudo cargar la plantilla de macro.
manifest.macro.init_failed = No se pudo inicializar el entorno de macros.
manifest.macro.missing = Falta la macro { $name }.
manifest.macro.call_block_order_hint = Un bloque de llamada llegó al respaldo global de macros. Mueva una macro llamada que se define más adelante antes de la macro que la llama. Reordenar no corrige un bloque de llamada alcanzado desde una expresión `when`; evítelo en esa ruta.

# Errores de glob del manifiesto.
manifest.glob.unmatched_brace = Patrón glob inválido '{ $pattern }': llave '{ $character }' sin pareja en la posición { $position }.
manifest.glob.invalid_pattern = Patrón glob inválido '{ $pattern }': { $detail }.
manifest.glob.unknown_pattern_error = error de patrón desconocido.
manifest.glob.io_failed = Falló el glob para '{ $pattern }': { $detail }.
manifest.glob.unknown_io_error = error de E/S desconocido.
manifest.command_list_empty = El campo 'command' no debe estar vacío: proporcione una cadena de comando o una lista no vacía.
manifest.command_isolation_recipe = El campo 'command_isolation' requiere una receta con una lista de comandos.
manifest.command_isolation_scalar = 'command_isolation: isolated' requiere una lista de comandos.
manifest.console_dependency_only = Las entradas que solo declaran dependencias no pueden seleccionar el grupo de consola.

# Errores de IR.
ir.rule_not_found = No se encontró la regla '{ $rule }' referenciada por el objetivo '{ $target }'.
ir.multiple_rules = El objetivo '{ $target }' debe referenciar una sola regla, se obtuvo { $rules }.
ir.multiple_rules_truncated = El objetivo '{ $target }' debe referenciar una sola regla, se obtuvo { $rules } y { $omitted ->
    [one] { $omitted } nombre más.
   *[other] { $omitted } nombres más.
}
ir.empty_rule = El objetivo '{ $target }' debe referenciar una regla.
ir.duplicate_outputs = Salidas duplicadas detectadas: { $outputs }.
ir.circular_dependency = Dependencia circular detectada: { $cycle }.
ir.action_serialisation = No se pudo serializar la acción: { $details }.
ir.invalid_command = Interpolación de comando inválida: { $reason }.
ir.invalid_command_reason.marker_in_protected_region = marcador de receta dentro de una región protegida del intérprete de órdenes
ir.invalid_command_reason.marker_in_here_string = marcador de receta dentro de una cadena here-string de PowerShell
ir.invalid_command_reason.marker_in_raw_argument = marcador de receta dentro de argumentos sin procesar de un comando nativo
ir.invalid_command_reason.escape_before_marker = secuencia de escape antes de un marcador de receta
ir.invalid_command_reason.unsupported_marker_position = marcador de receta en una posición no admitida del código fuente
ir.invalid_command_reason.unmatched_backtick = acento grave sin pareja
ir.invalid_command_reason.unparseable_command = sintaxis del intérprete de órdenes que no se puede analizar
ir.invalid_command_reason.ambiguous_ansi_c_quote = cadena entre comillas ANSI-C con escape
ir.heredoc_delimiter_reason.missing_delimiter = sintaxis de delimitador heredoc no admitida: falta el delimitador
ir.heredoc_delimiter_reason.unclosed_quote = sintaxis de delimitador heredoc no admitida: comilla sin cerrar
ir.heredoc_delimiter_reason.trailing_backslash = sintaxis de delimitador heredoc no admitida: barra inversa final
ir.heredoc_delimiter_reason.line_continuation = sintaxis de delimitador heredoc no admitida: continuación de línea
ir.heredoc_delimiter_reason.unsupported_expansion = sintaxis de delimitador heredoc no admitida: expansión
ir.heredoc_delimiter_reason.unsupported_command_substitution = sintaxis de delimitador heredoc no admitida: sustitución de comandos
ir.heredoc_delimiter_reason.rendered_delimiter_invalid = sintaxis de delimitador heredoc no admitida: delimitador renderizado
ir.heredoc_boundary_reason.foreign_frame = límite de heredoc no admitido: la declaración y la línea de comandos abarcan regiones distintas
ir.heredoc_boundary_reason.backtick_newline = límite de heredoc no admitido: salto de línea en una sustitución de comandos
ir.heredoc_boundary_reason.arithmetic_newline = límite de heredoc no admitido: salto de línea en una expansión aritmética
ir.heredoc_boundary_reason.parameter_expansion_newline = límite de heredoc no admitido: salto de línea en una expansión de parámetros
ir.unplaced_case = Sustitución de comando no admitida: 'case' fuera de una posición de comando reconocida (escríbalo primero en la sustitución, después de un separador o al principio de un grupo de llaves).
ir.ambiguous_substitution_boundary = Límite ambiguo de sustitución de comando en el carácter { $position }; separe el paréntesis de cierre de la sustitución del '#' siguiente.
ir.unfinished_power_shell_region = La entrada { $entry } de la lista de comandos de PowerShell termina dentro de { $region }; cierre la región o combine la entrada con la siguiente.
ir.recipe_expansion_budget_exceeded = La expansión de la receta superó el presupuesto de bytes del manifiesto en el límite { $limit }.

# Errores de generación de Ninja.
ninja_gen.missing_action = Falta la acción '{ $id }' referenciada por una arista de compilación.
ninja_gen.invalid_action_id = El identificador de acción '{ $id }' no es un nombre de regla Ninja válido; los identificadores deben ser no vacíos y usar solo letras ASCII, dígitos y '_', '.' y '-'.
ninja_gen.reserved_action_id = El identificador de acción '{ $id }' nombra la regla incorporada de Ninja; es necesario elegir otra clave de acción.
ninja_gen.console_dependency_only = La arista de compilación «{ $output }» no puede seleccionar el grupo de consola porque su acción solo declara dependencias.
ninja_gen.console_pool_conflict = La arista de compilación «{ $output }» selecciona el grupo de consola, pero su acción solicita el grupo personalizado «{ $pool }».
ninja_gen.format = No se pudo formatear la salida del manifiesto Ninja.
ninja_gen.dyndep_files_required = Esta compilación requiere un paquete Ninja generado; use `netsuke build`, `netsuke clean` o `netsuke generate` para materializar los archivos dyndep.
ninja_gen.reserved_output_path = La ruta '{ $path }' está reservada para el estado de compilación generado de Netsuke.
ninja_gen.unsupported_path_character = La ruta '{ $path }' contiene el carácter de ruta de Ninja no admitido '{ $character }'.
ninja_gen.progress.inline = Construyendo { $name }
ninja_gen.progress.command_list = { $count ->
    [one] Construyendo { $name } ({ $count } comando)
   *[other] Construyendo { $name } ({ $count } comandos)
}

# Validación de patrones de host.
host_pattern.empty = El patrón de host no debe estar vacío.
host_pattern.contains_scheme = El patrón de host '{ $pattern }' no debe incluir un esquema URL.
host_pattern.contains_slash = El patrón de host '{ $pattern }' no debe incluir '/'.
host_pattern.missing_suffix = El patrón de host '{ $pattern }' debe incluir un sufijo después de '*.'.
host_pattern.empty_label = El patrón de host '{ $pattern }' contiene una etiqueta vacía.
host_pattern.invalid_chars = El patrón de host '{ $pattern }' contiene caracteres inválidos.
host_pattern.invalid_label_edge = Las etiquetas del patrón de host '{ $pattern }' no deben comenzar ni terminar con '-'.
host_pattern.label_too_long = El patrón de host '{ $pattern }' contiene una etiqueta de más de 63 caracteres.
host_pattern.too_long = El patrón de host '{ $pattern }' supera el límite de 255 caracteres.

# Política de red.
network_policy.scheme.empty = El esquema no debe estar vacío.
network_policy.scheme.invalid = El esquema '{ $scheme }' contiene caracteres inválidos.
network_policy.allowlist.empty = La lista de permitidos no debe estar vacía.
network_policy.scheme.not_allowed = El esquema '{ $scheme }' no está permitido.
network_policy.missing_host = La URL no contiene host.
network_policy.host.blocked = El host '{ $host }' está bloqueado por la política.
network_policy.host.not_allowlisted = El host '{ $host }' no está en la lista de permitidos.

# Configuración de la stdlib.
stdlib.config.default_fetch_cache_invalid = La ruta de caché de fetch por defecto debe ser relativa.
stdlib.config.default_which_cache_invalid = La capacidad de caché de which por defecto debe ser positiva.
stdlib.config.workspace_root_absolute = La ruta raíz del workspace debe ser absoluta.
stdlib.config.file_read_limit_positive = El límite de lectura de archivos debe ser positivo.
stdlib.config.fetch_response_limit_positive = El límite de respuesta de fetch debe ser positivo.
stdlib.config.command_output_limit_positive = El límite de captura de salida del comando debe ser positivo.
stdlib.config.command_stream_limit_positive = El límite de transmisión del comando debe ser positivo.
stdlib.config.which_cache_capacity_positive = La capacidad de caché de which debe ser positiva.
stdlib.config.skip_dir_empty = Las entradas de directorio a omitir no deben estar vacías.
stdlib.config.skip_dir_navigation = Las entradas de directorio a omitir no deben contener '..'.
stdlib.config.skip_dir_separator = Las entradas de directorio a omitir no deben contener separadores de ruta.
stdlib.config.fetch_cache_empty = La ruta de caché de fetch no debe estar vacía.
stdlib.config.fetch_cache_not_relative = La ruta de caché de fetch debe ser relativa, se obtuvo { $path }.
stdlib.config.fetch_cache_escapes = La ruta de caché de fetch no debe salir del workspace: { $path }.
stdlib.config.open_workspace_root = No se pudo abrir el directorio actual como raíz del workspace de la stdlib.
stdlib.config.resolve_cwd = No se pudo resolver el directorio actual para la raíz del workspace de la stdlib.
stdlib.config.cwd_non_utf8 = El directorio actual contiene componentes no UTF-8: { $path }.

# Diagnósticos de fetch.
stdlib.fetch.url_invalid = URL inválida '{ $url }': { $details }.
stdlib.fetch.disallowed = URL '{ $url }' no permitida: { $details }.
stdlib.fetch.failed = No se pudo obtener '{ $url }': { $details }.
stdlib.fetch.redirect_loop = Bucle de redirección detectado en '{ $url }'.
stdlib.fetch.redirect_limit_exceeded = Se superó el límite de { $limit } redirecciones al obtener '{ $url }'.
stdlib.fetch.redirect_location_invalid = Ubicación de redirección no válida '{ $location }' desde '{ $url }': { $details }.
stdlib.fetch.redirect_disallowed = URL de redirección '{ $url }' no permitida: { $details }.
stdlib.fetch.redirect_location_missing = La respuesta de redirección de '{ $url }' no incluyó un encabezado Location.
stdlib.fetch.cache_read_failed = No se pudo leer la entrada de caché '{ $name }': { $details }.
stdlib.fetch.cache_open_failed = No se pudo abrir la entrada de caché '{ $name }': { $details }.
stdlib.fetch.response_read_failed = No se pudo leer la respuesta de '{ $url }': { $details }.
stdlib.fetch.response_buffer_overflow = Desbordamiento del búfer al leer '{ $url }'.
stdlib.fetch.cache_write_failed = No se pudo escribir la caché para '{ $url }': { $details }.
stdlib.fetch.response_limit_exceeded = La respuesta de '{ $url }' superó el límite de { $limit } bytes.
stdlib.fetch.cache_limit_exceeded = La respuesta en caché '{ $name }' superó el límite de { $limit } bytes.
stdlib.fetch.io_failed = { $action } falló para { $path }: { $details }.
stdlib.fetch.action.sync_cache = sincronizar caché de fetch
stdlib.fetch.action.create_cache_dir = crear directorio de caché de fetch
stdlib.fetch.action.open_cache_dir = abrir directorio de caché de fetch
stdlib.fetch.action.stat_cache = consultar caché de fetch
stdlib.fetch.action.open_cache_entry = abrir entrada de caché de fetch

# Diagnósticos de comandos.
stdlib.command.location = comando '{ $command }' en la plantilla '{ $template }'
stdlib.command.spawn_failed = No se pudo iniciar { $location }: { $details }.
stdlib.command.io_failed = { $location } falló: { $details }.
stdlib.command.closed_input_early = La entrada se cerró antes de terminar de escribir al comando.
stdlib.command.broken_pipe = Tubería rota al ejecutar { $location }: { $details }.
stdlib.command.terminated_by_signal = { $location } terminó por señal.
stdlib.command.exited_with_status = { $location } salió con estado { $status }.
stdlib.command.output_limit_exceeded = { $location } superó el límite { $mode } de { $stream } de { $limit } bytes.
stdlib.command.timeout = { $location } excedió el tiempo de espera de { $seconds } segundos.
stdlib.command.exit_status_suffix = (estado de salida { $status })
stdlib.command.signal_suffix = (terminado por señal)
stdlib.command.shell.empty = El comando de shell no debe estar vacío.
stdlib.command.grep.empty_pattern = El patrón de grep no debe estar vacío.
stdlib.command.grep.flags_not_string = Las banderas de grep deben ser cadenas.
stdlib.command.quote.invalid = No se pudo entrecomillar { $arg }: { $details }.
stdlib.command.quote.line_break = Los argumentos con retornos de carro o saltos de línea no se pueden entrecomillar de forma segura.
stdlib.command.input_undefined = El valor de entrada está indefinido.
stdlib.command.tempfile.root_required = Se requiere la raíz del workspace para crear archivos temporales de comandos.
stdlib.command.tempfile.create_failed = No se pudo crear el archivo temporal de comando: { $details }.
stdlib.command.options.invalid_utf8 = La clave de opción del comando debe ser UTF-8 válida.
stdlib.command.option.mode_not_string = El modo de salida debe ser una cadena.
stdlib.command.options.invalid_type = Las opciones del comando deben ser un objeto.
stdlib.command.output.mode_unsupported = Modo de salida no compatible '{ $mode }'.
stdlib.command.output.mode.capture = captura
stdlib.command.output.mode.streaming = streaming
stdlib.command.output.stream.stdout = stdout
stdlib.command.output.stream.stderr = stderr

# Test-mode helper refusals.
stdlib.test_mode.helper_unavailable = [netsuke::jinja::test_mode::unavailable] { $operation } no está disponible en `netsuke test`.


# Recipe-text shell quoting diagnostics.
stdlib.shell.args_error = [netsuke::jinja::shell::args] { $details }
stdlib.shell.unquotable = [netsuke::jinja::shell::unquotable] { $details }
stdlib.shell.quote.not_string = shell_quote esperaba una cadena pero recibió { $kind }.
stdlib.shell.quote.control_character = Un valor que contenga un byte nulo, un retorno de carro o un salto de línea no se puede entrecomillar.
stdlib.shell.dialect_invalid = Dialecto de shell desconocido { $dialect }; se esperaba uno de { $accepted }.
stdlib.shell.dialect_not_string = La opción dialect de shell debe ser una cadena, se recibió { $kind }.
stdlib.shell.join.not_sequence = shell_join esperaba una secuencia pero recibió { $kind }.
stdlib.shell.join.item_not_string = El elemento { $index } de shell_join es { $kind }, no una cadena.
stdlib.shell.join.limit = [netsuke::jinja::shell::join_limit] shell_join superaría su límite de { $limit } bytes de salida codificada en el elemento { $index }. Acorte la secuencia unida.
stdlib.shell.positional_option = { $filter } toma sus opciones por palabra clave; escriba { $example }.

# Diagnósticos de rutas.
stdlib.path.io.failed = { $action } falló para { $path } ({ $label }).
stdlib.path.io.failed_with_detail = { $action } falló para { $path }: { $detail }.
stdlib.path.io.failed_with_label_and_detail = { $action } falló para { $path } ({ $label }): { $detail }.
stdlib.path.io.not_found = no encontrado
stdlib.path.io.permission_denied = permiso denegado
stdlib.path.io.already_exists = ya existe
stdlib.path.io.invalid_input = entrada inválida
stdlib.path.io.invalid_data = datos inválidos
stdlib.path.io.timed_out = tiempo de espera agotado
stdlib.path.io.interrupted = interrumpido
stdlib.path.io.would_block = se bloquearía
stdlib.path.io.write_zero = escritura cero
stdlib.path.io.unexpected_eof = fin de archivo inesperado
stdlib.path.io.broken_pipe = tubería rota
stdlib.path.io.connection_refused = conexión rechazada
stdlib.path.io.connection_reset = conexión reiniciada
stdlib.path.io.connection_aborted = conexión abortada
stdlib.path.io.not_connected = no conectado
stdlib.path.io.addr_in_use = dirección en uso
stdlib.path.io.addr_not_available = dirección no disponible
stdlib.path.io.out_of_memory = sin memoria
stdlib.path.io.unsupported = no compatible
stdlib.path.io.file_too_large = archivo demasiado grande
stdlib.path.io.resource_busy = recurso ocupado
stdlib.path.io.executable_busy = ejecutable ocupado
stdlib.path.io.deadlock = interbloqueo
stdlib.path.io.crosses_devices = cruza dispositivos
stdlib.path.io.too_many_links = demasiados enlaces
stdlib.path.io.invalid_filename = nombre de archivo inválido
stdlib.path.io.arg_list_too_long = lista de argumentos demasiado larga
stdlib.path.io.stale_handle = identificador de red obsoleto
stdlib.path.io.storage_full = almacenamiento lleno
stdlib.path.io.not_seekable = no se puede posicionar
stdlib.path.io.network_down = red caída
stdlib.path.io.network_unreachable = red inalcanzable
stdlib.path.io.host_unreachable = host inalcanzable
stdlib.path.io.other = error de E/S
stdlib.path.action.canonicalize = canonicalizar
stdlib.path.action.open_directory = abrir directorio
stdlib.path.action.stat = consultar
stdlib.path.action.read = leer
stdlib.path.action.open_file = abrir archivo
stdlib.path.with_suffix.empty_separator = with_suffix requiere un separador no vacío.
stdlib.path.relative_to.mismatch = { $path } no es relativo a { $root }.
stdlib.path.expanduser.unsupported = La expansión ~ específica de usuario no es compatible.
stdlib.path.expanduser.no_home = No se puede expandir ~: no hay variables de entorno de hogar.
stdlib.path.contents.file_too_large = El archivo '{ $path }' superó el límite de lectura de { $limit } bytes.
stdlib.path.contents.not_regular_file = El archivo '{ $path }' no es un archivo regular.
stdlib.path.contents.outside_workspace = El archivo '{ $path }' está fuera del espacio de trabajo; los filtros de lectura de archivos solo leen dentro de la raíz configurada del espacio de trabajo.
stdlib.path.contents.unsupported_encoding = Codificación no compatible '{ $encoding }'.
stdlib.path.contents.utf8_decoder_stalled = No se pudo decodificar '{ $path }' como UTF-8: el decodificador se detuvo.
stdlib.path.hash.unsupported_algorithm = Algoritmo hash no compatible '{ $algorithm }'.
stdlib.path.hash.unsupported_algorithm_legacy = Algoritmo hash no compatible '{ $algorithm }' (habilite la función '{ $feature }').

# Diagnósticos de colecciones.
stdlib.collections.flatten.expected_sequence = Flatten esperaba elementos de secuencia pero encontró { $kind }.
stdlib.collections.flatten.depth_limit = flatten superó el límite de profundidad de anidamiento de { $limit }.
stdlib.collections.flatten.item_limit = flatten superó el límite de { $limit } elementos retenidos.
stdlib.collections.flatten.visit_limit = flatten superó el límite de recorrido de { $limit } elementos.
stdlib.collections.compact.not_sequence = compact esperaba una secuencia pero encontró { $kind }.
stdlib.collections.group_by.empty_attribute = group_by requiere un atributo no vacío.
stdlib.collections.group_by.unresolved = group_by no pudo resolver '{ $attr }' en un elemento de tipo { $kind }.
stdlib.collections.key.invalid_value = { $filter } rechazó un valor que el motor marcó como no válido.
stdlib.collections.key.occurrence_limit = { $filter } rechazó una clave porque se agotó el límite de { $limit } apariciones de valores del hash estructural.
stdlib.collections.key.depth_limit = { $filter } rechazó una clave anidada más de { $limit } niveles.
stdlib.collections.key.byte_limit = { $filter } rechazó una clave porque se agotó el límite de { $limit } bytes del hash estructural.

# Diagnósticos de tiempo.
stdlib.time.offset.invalid = El offset de now '{ $offset }' es inválido: se esperaba '+HH:MM[:SS]' o 'Z'.
stdlib.time.timedelta.overflow = Desbordamiento de timedelta al añadir { $component }.
stdlib.time.label.weeks = semanas
stdlib.time.label.days = días
stdlib.time.label.hours = horas
stdlib.time.label.minutes = minutos
stdlib.time.label.seconds = segundos
stdlib.time.label.milliseconds = milisegundos
stdlib.time.label.microseconds = microsegundos
stdlib.time.label.nanoseconds = nanosegundos

# Diagnósticos de which.
stdlib.which.not_found = [netsuke::jinja::which::not_found] comando '{ $command }' no encontrado tras revisar { $count } entradas PATH. Vista previa: { $preview }
stdlib.which.not_found.hint.cwd_auto = El modo auto busca solo en los directorios indicados explícitamente en PATH.
stdlib.which.not_found.hint.cwd_always = El modo always busca primero en el directorio actual y después en los directorios explícitamente indicados en PATH.
stdlib.which.not_found.hint.workspace = Para buscar recursivamente en el árbol del espacio de trabajo, utilice cwd_mode="workspace-recursive".
stdlib.which.direct_not_found = [netsuke::jinja::which::not_found] el comando '{ $command }' en '{ $path }' no existe o no es ejecutable.
stdlib.which.args_error = [netsuke::jinja::which::args] { $details }
stdlib.which.path_preview.empty = <vacío>
stdlib.which.path_entry.non_utf8 = La entrada PATH #{ $index } contiene caracteres no UTF-8; Netsuke requiere rutas UTF-8.
stdlib.which.command.empty = which requiere una cadena no vacía.
stdlib.which.cwd_mode.invalid = cwd_mode debe ser 'auto', 'always', 'never' o 'workspace-recursive'; se recibió '{ $mode }'.
stdlib.which.cwd.resolve_failed = No se pudo resolver el directorio actual: { $details }.
stdlib.which.cwd.non_utf8 = El directorio actual contiene componentes no UTF-8.
stdlib.which.canonicalize_failed = No se pudo canonicalizar '{ $path }': { $details }.
stdlib.which.is_executable = No se pudo comprobar si '{ $path }' es ejecutable: { $details }.
stdlib.which.canonicalize_non_utf8 = La ruta canónica contiene componentes no UTF-8.
stdlib.which.workspace_non_utf8 = La ruta del workspace contiene componentes no UTF-8 al resolver el comando '{ $command }': { $path }.
stdlib.which.walkdir_error = Error al recorrer el workspace mientras se resuelve el comando: { $details }.

# Registro de la stdlib.
stdlib.register.open_dir = No se pudo abrir el directorio actual para registrar la stdlib.
stdlib.register.resolve_dir = No se pudo resolver el directorio actual para registrar la stdlib.
stdlib.register.dir_non_utf8 = El directorio actual contiene componentes no UTF-8: { $path }.

# Informes de estado para el modo de salida accesible.
status.state.pending = pendiente
status.state.running = en progreso
status.state.done = completada
status.state.failed = fallida
status.stage.label = Etapa { $current }/{ $total }: { $description }
status.stage.summary = [{ $state }] { $label }
status.stage.summary_with_task = [{ $state }] { $label } ({ $task_progress })
status.task.progress_label = Tarea { $current }/{ $total }
status.task.progress_update = { $task }: { $description }
status.stage.manifest_ingestion = Leyendo el archivo del manifiesto
status.stage.initial_yaml_parsing = Analizando el documento YAML
status.stage.template_expansion = Expandiendo directivas de plantilla
status.stage.final_rendering = Deserializando y renderizando valores del manifiesto
status.stage.ir_generation_validation = Construyendo y validando el grafo de dependencias
status.stage.ninja_synthesis = Sintetizando el plan de compilación Ninja
status.stage.ninja_synthesis_execute = Sintetizando el plan Ninja y ejecutando { $tool }
status.stage.graph_rendering = Renderizando el artefacto de grafo
status.stage.graph_rendering_with_tool = Renderizando { $tool }
status.complete = { $tool }: operación finalizada.
status.timing.summary_header = Resumen de tiempos por etapa:
status.timing.stage_line = - { $label }: { $duration }
status.timing.total_line = Tiempo total de la canalización: { $duration }
status.tool.build = Compilación
status.tool.clean = Limpieza
status.tool.graph = Grafo
status.tool.graph_html = Grafo (HTML)
status.tool.generate = Generar
status.tool.help_targets = Ayuda de objetivos

# Cadenas del renderizador HTML del grafo.
graph.html.title = Grafo de compilación de Netsuke
graph.html.heading = Grafo de compilación de Netsuke
graph.html.description = Grafo de compilación renderizado por Netsuke
graph.html.outline.summary = Objetivos y dependencias (esquema textual)
graph.html.outline.no_inputs = Sin entradas
graph.html.noscript.notice = JavaScript está desactivado. El esquema textual anterior contiene el grafo completo; el código DOT figura a continuación.
graph.projection.edge_budget_exceeded = La proyección del grafo necesita { $required } aristas de dependencia a salida, pero el límite es { $limit }.
graph.projection.byte_budget_exceeded = La proyección del grafo necesita unos { $required } bytes, pero el límite es { $limit }.
graph.projection.reference_budget_exceeded = La proyección del grafo necesita { $required } referencias de nodo o de destino predeterminado, pero el límite es { $limit }.
graph.render.budget_exceeded = El artefacto de grafo renderizado necesita al menos { $required } bytes, pero el límite es { $limit }.

# Prefijos semánticos para salida accesible.
semantic.prefix.error = Error:
semantic.prefix.warning = Advertencia:
semantic.prefix.success = Éxito:
semantic.prefix.info = Info:
semantic.prefix.timing = Tiempos:
semantic.prefix.rendered = {"{"}symbol{"}"} {"{"}label{"}"}

# Ejemplos de formas plurales para traductores.
# Estos mensajes demuestran la sintaxis de expresiones select de Fluent
# usando categorías plurales CLDR. Nota: Estas requieren argumentos
# FluentValue numéricos para seleccionar correctamente las variantes;
# la API de localización de netsuke actualmente pasa todos los argumentos
# como cadenas, por lo que la selección usa la variante predeterminada.
example.files_processed = { $count ->
    [one] Se procesó { $count } archivo.
   *[other] Se procesaron { $count } archivos.
}

example.errors_found = { $count ->
    [0] No se encontraron errores.
    [one] Se encontró { $count } error.
   *[other] Se encontraron { $count } errores.
}
manifest.budget.exceeded = Se ha agotado el presupuesto de recursos del manifiesto durante { $stage } al alcanzar { $limit }.

cli.flag.env_allow_var.help = Variable de entorno permitida para el asistente env() del manifiesto.
cli.flag.env_block_var.help = Variable de entorno bloqueada para el asistente env() del manifiesto.

# Análisis del manifiesto (`netsuke check`).
cli.subcommand.check.about = Analiza el manifiesto sin generar ni ejecutar una compilación.
cli.subcommand.check.long_about = Analiza el manifiesto seleccionado en busca de construcciones que se analizan correctamente pero probablemente sean erróneas, inseguras, no portables u hostiles a la caché.
cli.subcommand.check.flag.rule.help = Establecer la severidad de una regla o categoría, escrita como NAME=SEVERITY.
cli.subcommand.check.flag.fail_on.help = Severidad a partir de la cual los hallazgos hacen fallar el comando.
cli.subcommand.check.flag.limit.help = Número máximo de hallazgos informados; 0 los informa todos.
cli.subcommand.check.flag.explain.help = Mostrar la referencia de reglas en lugar de analizar un manifiesto.
check.threshold_exceeded = Los hallazgos alcanzaron el umbral { $severity }: { $failing } de { $reported } informados.
check.threshold_exceeded.help = Corrija los hallazgos informados, ajuste --rule o relaje --fail-on.
check.summary.counts = Resultados del análisis — errores: { $errors }, advertencias: { $warnings }, consejos: { $advice }, suprimidos: { $suppressed }.
check.summary.clean = Sin hallazgos.
check.summary.truncated = { $shown ->
    [one] Se muestra { $shown } hallazgo; --limit omitió { $omitted } más.
   *[other] Se muestran { $shown } hallazgos; --limit omitió { $omitted } más.
}
check.rule.malformed = El selector { $selector } no está escrito como NAME=SEVERITY.
check.rule.unknown = El selector nombra { $name }, que no es ni una regla ni una categoría.
check.rule.severity = El selector { $name } nombra la severidad { $severity }; se esperaba una de { $values }.
check.fail_on.invalid = Umbral de fallo desconocido { $value }; se esperaba uno de { $values }.
check.source_index = No se pudo indexar { $path } para los diagnósticos en la línea { $line }: { $reason }.
status.tool.check = Comprobación

# Mensajes del descubrimiento automático de configuración.
config.discovery.dangling_link = falta el destino del enlace simbólico.
config.discovery.present_without_layer = la entrada existe pero no aportó ninguna capa de configuración.
config.discovery.inspection_failed = no se pudo inspeccionar la entrada.

# Resolución de shell de confianza. Los tokens de selector son identificadores de diagnóstico en minúsculas; la prosa que los rodea se traduce y los marcadores de posición contienen fragmentos generados por el programa cuyas palabras internas siguen siendo identificadores.
shell_selection.unknown = El shell '{ $name }' no es ni un shell integrado ni un shell declarado por el operador.
shell_selection.unsupported = El shell integrado '{ $name }' no es compatible con este host.
shell_selection.unavailable = { $cause ->
    [search_path_unset] El PATH de confianza no está definido, por lo que el shell '{ $name }' no se puede resolver.
    [no_admissible] Ninguna entrada de PATH es un directorio absoluto admisible, por lo que el shell '{ $name }' no se puede resolver. Entradas de PATH omitidas: { $skipped }.
    [not_on_search_path] El ejecutable '{ $executable }' del shell '{ $name }' no está en ningún directorio PATH admisible. Entradas de PATH omitidas: { $skipped }. Primera entrada no utilizable: { $first_unusable }.
    [system_location_directory] La ubicación de confianza de Windows PowerShell del shell '{ $name }' no está disponible en este host.
    [system_location_missing] El ejecutable de confianza de Windows PowerShell del shell '{ $name }' falta en { $expected }.
    [system_location_not_regular] La ruta de confianza de Windows PowerShell del shell '{ $name }' no es un archivo regular: { $expected }.
    [system_location_inspection] No se pudo inspeccionar la ruta de confianza de Windows PowerShell del shell '{ $name }'.
    [missing] El ejecutable '{ $executable }' del shell '{ $name }' no existe.
    [unusable] El ejecutable '{ $executable }' del shell '{ $name }' no se puede ejecutar: { $reason }.
    [unsafe_name] El ejecutable '{ $executable }' del shell '{ $name }' no es un nombre de archivo de Windows seguro. Entradas de PATH omitidas: { $skipped }.
   *[inspection] No se pudo inspeccionar el ejecutable del shell '{ $name }'. Entradas de PATH omitidas: { $skipped }.
}
shell_selection.misconfigured = { $fault ->
    [reserved] La definición de shell en { $key } nombra '{ $name }', que es un shell integrado.
    [duplicate] La definición de shell en { $key } nombra '{ $name }', que ya declara una definición anterior.
   *[spelling] La definición de shell en { $key } nombra '{ $name }', pero su ejecutable no es una grafía válida en este host.
}
shell_selection.environment.value = { $fault ->
    [not_unicode] El valor de { $variable } no es Unicode válido.
    [nul] El valor de { $variable } contiene un carácter NUL.
   *[empty] El valor de { $variable } está vacío.
}
shell_selection.environment.entry = { $fault ->
    [blank] La entrada { $index } de { $variable } está vacía tras eliminar espacios y tabulaciones.
   *[malformed] La entrada { $index } de { $variable } no es una extensión válida.
}
shell_selection.help.registry = Seleccione un shell integrado compatible con este host ({ $builtins }) o declare uno con la clave de configuración [[shells]].
shell_selection.help.install = Instale el programa que nombra el shell o apunte la definición a un ejecutable absoluto con la clave de configuración [[shells]].
shell_selection.help.environment = Enumere las entradas de { $variable }, numeradas desde cero, con: { $command }
