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

*Un compilador de sistemas de construcción amigable: YAML y Jinja como entrada,
Ninja como salida.*

Netsuke convierte un `Netsukefile` legible en un grafo de compilación Ninja
validado y estático. Mantiene el trabajo dinámico en un manifiesto de nivel
superior y deja la ejecución rápida e incremental a
[Ninja](https://ninja-build.org/).

Sitio web: <https://df12.studio/netsuke>

______________________________________________________________________

## ¿Por qué Netsuke?

- **Manifiestos legibles**: describa reglas, objetivos, dependencias y
  valores predeterminados en YAML en lugar de un lenguaje sensible a las
  tabulaciones.
- **Planificación dinámica**: use variables, macros, `foreach`, `when` y
  patrones glob de Jinja antes de que Netsuke cree el grafo de compilación.
- **Ejecución estática**: inspeccione el archivo Ninja generado o represente
  el grafo antes de ejecutar cualquier comando de compilación.
- **Diagnósticos útiles**: obtenga errores con reconocimiento del origen,
  salida localizada, informes de progreso y una salida canónica `--json` de
  comandos legible por máquina.
- **Sin una cadena de herramientas privilegiada**: use el mismo modelo de
  manifiesto para Rust, C, Python, proyectos web o cualquier otra cosa que un
  comando pueda generar.

______________________________________________________________________

## Primeros pasos

### Requisitos previos

Netsuke actualmente requiere lo siguiente:

- [Ninja](https://ninja-build.org/) en `PATH`;
- al instalar desde el código fuente, la cadena de herramientas nightly de
  Rust con fecha fija en [`rust-toolchain.toml`](rust-toolchain.toml) (`rustup`
  la instala automáticamente en un checkout). Netsuke se compila con el
  verificador de préstamos Polonius, que nightly habilita de forma
  predeterminada y que permanece exclusivo de nightly hasta que se estabilice;
  véase
  [ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md).

### Instalación

Netsuke se publica en crates.io como `netsuke-build`; el programa instalado se
llama `netsuke`. Cuando
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) esté
disponible, prefiéralo: obtiene un binario ya compilado del lanzamiento y evita
el requisito de cadena de herramientas indicado a continuación.

```sh
cargo binstall netsuke-build
```

En cambio, instalar desde el registro se ejecuta fuera de un checkout del
repositorio, por lo que la cadena de herramientas fijada no se detecta
automáticamente; selecciónela explícitamente:

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Los instaladores prediseñados se adjuntan al
[lanzamiento de GitHub](https://github.com/leynos/netsuke/releases/tag/v0.1.0-beta4):

| Plataforma | Arquitecturas                      | Paquetes                       |
| ---------- | ---------------------------------- | ------------------------------ |
| Linux      | x86-64 (`amd64`) y Arm64 (`arm64`) | Debian (`.deb`) y RPM (`.rpm`) |
| macOS      | Intel x86-64 y Apple silicon Arm64 | Paquete instalador (`.pkg`)    |
| Windows    | x64 y Arm64                        | Instalador de Windows (`.msi`) |

Los paquetes de Linux instalan la página de manual de `netsuke` y declaran
`ninja-build` como dependencia. Ninja debe instalarse por separado al usar el
instalador de macOS o de Windows. El instalador MSI de Windows no actualiza
`PATH`. El paquete v0.1.0-beta4 enlazado arriba se instala en
`C:\Program Files (x86)\netsuke`, porque esa versión colocaba un ejecutable de
64 bits en el directorio de programas de 32 bits; un MSI posterior se instala en
`C:\Program Files\netsuke` y actualiza una instalación beta4 en el mismo
lugar. Cada lanzamiento incluye además, para cada plataforma, un archivo
`.tar.gz` independiente con el binario, acompañado de un archivo de suma de
comprobación SHA-256. Los paquetes instaladores no tienen archivos de suma de
comprobación adjuntos. Consulte la
[guía del usuario](docs/users-guide.md#install-netsuke) para conocer los
comandos específicos de cada plataforma y la configuración en Windows.

Para instalar el checkout de código fuente actual con Cargo:

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

### Su primera compilación

Cree un nuevo directorio y agregue un archivo llamado `Netsukefile`:

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Ejecute Netsuke y luego inspeccione el resultado:

```sh
netsuke
cat hello.txt
```

El segundo comando imprime `Hello from Netsuke!`. A partir de aquí:

1. Siga la [guía de inicio rápido](docs/quickstart.md) para agregar variables,
   plantillas y `foreach`.
2. Lea la [guía del usuario](docs/users-guide.md) para conocer el formato del
   manifiesto, la línea de comandos y la configuración.
3. Use la
   [guía de la biblioteca estándar de plantillas](docs/stdlib-yaml-and-jinja-guide.md)
   para todos los ayudantes de rutas, colecciones, sistema de archivos,
   tiempo, comandos, entorno, glob y red.

¿Actualiza desde una beta de v0.1.0? Siga la
[guía de migración](docs/v0-1-0-migration-guide.md).

______________________________________________________________________

## Qué funciona hoy

Netsuke v0.1.0 ofrece lo siguiente:

- análisis de manifiestos YAML 1.2 con validación de claves duplicadas y de
  esquema;
- variables, macros, `foreach`, `when`, patrones glob, ayudantes de entorno,
  detección de ejecutables y ayudantes de red opcionales de Jinja;
- reglas, objetivos, acciones y valores predeterminados reutilizables,
  además de dependencias explícitas, implícitas y de solo orden, incluidos los
  agregados basados únicamente en dependencias, que no necesitan receta;
- detección de objetivos y acciones mediante `netsuke help targets`,
  incluidas las entradas condicionales sin generación de la receta;
- un grafo de compilación intermedio determinista con comprobaciones de
  salidas duplicadas, reglas faltantes y ciclos;
- ejecución de recetas heredadas de Windows mediante Windows PowerShell de
  forma predeterminada, con una ruta de compatibilidad explícita con Git Bash o
  MSYS2;
- generación y ejecución de Ninja, además de `clean` y generación
  independiente del archivo Ninja con `netsuke generate`;
- grafos de dependencias reproducibles como DOT de Graphviz o HTML
  accesible y autónomo;
- configuración por capas, salida localizada, preferencias de
  accesibilidad, informes de progreso, tiempos de las etapas, y resultados o
  diagnósticos JSON versionados;
- evaluación acotada de manifiestos, políticas de acceso a la red y a `env()`
  controladas por el operador, y filtros de lectura de archivos acotados;
- cobertura de pruebas unitarias, de comportamiento, de integración, de
  propiedades, de instantáneas y de verificación inicial con Kani.

La emisión determinista es una garantía publicada: para un grafo renderizado,
un entorno (incluida la configuración regional), una plataforma, una selección
de shell de receta y una versión de Netsuke fijos, `netsuke generate` produce
una salida idéntica byte a byte, incluidas todas las copias auxiliares de
dyndep. La estabilidad de bytes entre versiones de Netsuke, entre plataformas o
entre selecciones de shell **no** está garantizada. El
[contrato de determinismo](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)
enuncia la garantía, sus precondiciones y sus exclusiones.

______________________________________________________________________

## Seguridad e interpolación de comandos

Un `Netsukefile` ejecuta comandos y puede usar auxiliares de plantillas
impuros. Trátelo con el mismo cuidado que un `Makefile`: revise los manifiestos
que no sean de confianza antes de ejecutarlos. Netsuke reduce algunos errores
de entrecomillado, pero no es un entorno aislado. En las rutas POSIX, el shell
ejecuta los pares de acentos graves escritos por el autor cuando se usan como
sustitución de comandos.

**De qué no protege Netsuke.** Los acentos graves escritos a mano y `$( … )`
pueden ejecutar comandos. En Unix, Ninja pasa el texto del comando a `sh -c`;
Netsuke no sanea ese texto.

**Los valores interpolados no se entrecomillan.** Los valores arbitrarios de
Jinja, los bloques `raw` y los fragmentos de shell escritos a mano se
convierten en texto normal de receta. No interpole valores que no sean de
confianza en comandos de shell: entrecomillar los marcadores de ruta no protege
esos valores.

**Qué reescribe Netsuke.** Solo `{{ ins }}` y `{{ outs }}` son marcadores de
Netsuke. El conjunto es idéntico en las recetas `command:` y `script:`. Todas
las formas con dólar que aparecen abajo, así como `$PATH`, siguen siendo
variables de shell en ambos tipos de receta. Netsuke duplica sus signos de
dólar para Ninja, de modo que el shell elegido los reciba sin cambios; no
expone las variables de regla propias de Ninja `$in` y `$out`.

Tabla 1: formas reescritas como rutas de entrada o salida (`yes` significa que
se reescribe en el texto activo de la receta; consulta la nota siguiente).

| Forma                                               | `command:`  | `script:`   |
| --------------------------------------------------- | ----------- | ----------- |
| `{{ ins }}`                                         | yes[^inert] | yes[^inert] |
| `{{ outs }}`                                        | yes[^inert] | yes[^inert] |
| `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` | no          | no          |

[^inert]: En las rutas POSIX y Bash, Netsuke copia los marcadores de los
    comentarios y del cuerpo de los heredoc como tokens internos, sin expandirlos;
    los marcadores de los delimitadores de heredoc sí se expanden. Consulte el
    [límite de seguridad de la guía del usuario](docs/users-guide.md#review-the-safety-boundary)
    para las reglas de delimitadores y cuerpos de heredoc, incluidas las
    formas que Netsuke rechaza. Las recetas
    `command:` y `script:` de PowerShell rechazan marcadores entre comillas
    simples o dobles, en here-strings, en `$()` y justo después de un acento
    grave. También se rechaza un marcador pegado a cualquier carácter de comilla
    simple reconocido por PowerShell, incluidas las formas tipográficas, o a
    otro marcador: los literales independientes
    entre comillas simples podrían fusionarse con una cadena o un argumento
    contiguos. Los scripts de PowerShell no tratan los comentarios como regiones
    inertes: el texto normal de un comentario permite interpolar marcadores sin
    comillas posteriores, pero la sintaxis sensible al analizador tras un límite
    de comentario o cualquier `#` dentro de un token puede hacer que se rechacen
    marcadores posteriores. Esto incluye el inicio de un comentario en bloque,
    comillas, acentos graves y sintaxis de sustitución.
    Un apóstrofo en un comentario también puede rechazarlos.
    Las comillas tipográficas de PowerShell también hacen que los marcadores
    posteriores se rechacen de forma conservadora. En la región literal del
    comando nativo tras `--%`, se rechazan los marcadores hasta el siguiente
    salto de línea o carácter de canalización; después se reanuda el análisis.
    El punto y coma no termina esa región. No ponga marcadores en
    comentarios ni cuerpos de heredoc POSIX o Bash: los tokens internos pueden
    permanecer en la receta generada.

Si existe `input.txt`, este manifiesto POSIX copia su contenido a `output.txt`
y comprueba que el `PATH` del shell no esté vacío:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

**Qué entrecomilla Netsuke.** Solo las sustituciones de rutas propias de
Netsuke reciben entrecomillado automático de shell. POSIX y Bash usan
`shell-quote` y codificación según el contexto; PowerShell codifica las rutas
como literales entre comillas simples solo en posiciones sin comillas. Esa
codificación no es segura dentro de una cadena PowerShell ya abierta. Si existe
`input file.txt`, este ejemplo POSIX pasa la ruta como un solo argumento y
produce `output.txt`:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

**Acentos graves y sustitución de comandos.** Netsuke rechaza marcadores dentro
de sustituciones con acentos graves en POSIX y Bash, y dentro de `$( … )` en
todas las rutas de shell, en ambos tipos de receta. PowerShell usa acentos
graves como caracteres de escape; por eso rechaza marcadores justo después de
uno y dentro de `$( … )` en ambos tipos de receta. Este límite de los
marcadores es un invariante garantizado.

Por separado, las recetas `command:` de POSIX y Bash rechazan actualmente un
número total impar de acentos graves tras la sustitución. Este recuento
conservador incluye los acentos graves entre comillas simples; no es un
analizador de shell. Las recetas `script:` y PowerShell omiten el recuento. Una
versión futura puede aceptar más casos sin un cambio incompatible. Las
sustituciones equilibradas escritas por el autor siguen activas.

Este manifiesto POSIX se rechaza antes de ejecutar Ninja, porque sus marcadores
están dentro de una sustitución de comando con comillas invertidas. Ejecute
`netsuke --locale en-GB generate` para ver la causa: la salida legible
predeterminada indica `Invalid command interpolation:` seguido de
`recipe marker inside a protected shell region`. El diagnóstico nunca repite la
receta, cuyo texto renderizado puede contener ya un valor resuelto desde el
entorno.

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

**La comprobación de `shlex`.** Las recetas `command:` de POSIX y Bash deben
superar `shlex::split` tras la sustitución; si no, reciben el mismo diagnóstico
localizado durante la conversión a la representación intermedia. Las recetas
`script:` y PowerShell omiten esta comprobación. Netsuke no ejecuta los tokens
devueltos. `shlex` no realiza expansiones y trata los acentos graves como
caracteres normales: superar la comprobación no hace seguro un comando. No la
use como comprobación contra inyecciones.

El rechazo forma parte del contrato observable, pero el conjunto exacto de
entradas aceptadas no es una garantía de estabilidad: depende de la versión de
`shlex` resuelta al compilar Netsuke. Que una versión futura acepte texto antes
rechazado no es un cambio incompatible; que rechace texto antes aceptado es un
defecto que debe anotarse en el registro de cambios, no un cambio de política.

**Estabilidad y más información.** Netsuke aún es anterior a 1.0; las
interfaces pueden cambiar. Estas garantías acotadas no hacen seguras las
recetas arbitrarias. Consulte los mecanismos de las rutas de shell en el
[límite de seguridad de la guía del usuario](docs/users-guide.md#review-the-safety-boundary)
y las decisiones en
[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md).

______________________________________________________________________

## Estado del lanzamiento y del desarrollo

El lanzamiento v0.1.0 es una vista previa útil para quienes lo adoptan
tempranamente, no una declaración de que Netsuke esté terminado o de que todas
sus interfaces sean estables. El pipeline del compilador y el flujo de trabajo
habitual de compilación local son sustanciales; la interfaz de línea de
comandos, el vocabulario de configuración y el modelo avanzado de recetas
siguen siendo previos a la estabilidad.

Fije la versión de Netsuke en la automatización y espere que algunos nombres de
comandos, indicadores, esquemas de diagnóstico y detalles del manifiesto
cambien antes de la versión 1.0.

Las limitaciones conocidas de v0.1.0 incluyen:

- las recetas siguen siendo cadenas de shell: los scripts de Unix usan
  `/bin/sh -e`, las recetas heredadas de Windows usan Windows PowerShell de
  forma predeterminada, y la ruta de compatibilidad con Bash de Windows es una
  opción explícita; los argumentos de ejecutables estructurados y las
  asignaciones de entorno de las recetas aún no están implementados;
- las importaciones de dependencias generadas por el compilador, como los
  depfiles de GCC, están planificadas pero aún no forman parte del modelo de
  manifiesto;
- `--json` emite exactamente un documento de resultado o diagnóstico
  versionado por cada comando, pero el esquema aún puede cambiar antes de la
  versión 1.0;
- la accesibilidad todavía necesita verificación con tecnología de
  asistencia.

Los manifiestos escritos para una beta de v0.1.0 pueden necesitar cambios: los
signos de dólar de shell ahora se escriben con normalidad, `$in` y `$out` son
variables de shell en las recetas `script:` y se rechazan varias formas de
receta. La [guía de migración](docs/v0-1-0-migration-guide.md) enumera cada
cambio según la beta que lo introdujo.

Consulte
[seguridad e interpolación de comandos](#seguridad-e-interpolación-de-comandos)
y el
[límite de seguridad de la guía del usuario](docs/users-guide.md#review-the-safety-boundary).

______________________________________________________________________

## El camino por delante

El trabajo posterior al primer lanzamiento se organiza en torno a tres
prioridades:

1. **Estabilizar el contrato de la línea de comandos**: reforzar los
   nombres canónicos de comandos e indicadores, las salvaguardas no
   interactivas, los códigos de salida estables, la salida acotada y los
   documentos `--json` versionados.
2. **Hacer que las recetas sean más seguras y claras**: agregar argumentos
   de ejecutables estructurados, asignaciones de entorno, importaciones de
   dependencias del compilador y mejores comentarios sobre las acciones
   condicionales.
3. **Reforzar la confianza**: ampliar la cobertura de Kani y de pruebas de
   propiedades, verificar la accesibilidad con tecnología de asistencia y
   agregar cobertura de regresión para la representación en la terminal.

El trabajo a más largo plazo explora contexto legible por máquina, perfiles,
historial de ejecuciones, entrega de artefactos y retroalimentación local-first
para flujos de trabajo humanos y de agentes. La [hoja de ruta](docs/roadmap.md)
hace seguimiento de la secuencia detallada y del progreso actual.

______________________________________________________________________

## Más información

- [Guía de inicio rápido](docs/quickstart.md) — genere algo en cinco
  minutos.
- [Guía del usuario](docs/users-guide.md) — referencia de manifiestos y
  comandos.
- [Guía de la biblioteca estándar de plantillas](docs/stdlib-yaml-and-jinja-guide.md)
  — todos los filtros, funciones y pruebas.
- [Guía de migración](docs/v0-1-0-migration-guide.md) — actualización desde
  una beta de v0.1.0.
- [Documento de diseño](docs/netsuke-design.md) — arquitectura y
  justificación del diseño.
- [Guía del desarrollador](docs/developers-guide.md) — flujo de trabajo de
  desarrollo y controles de calidad.
- [Hoja de ruta](docs/roadmap.md) — bases completadas y trabajo planificado.

______________________________________________________________________

## Licencia

ISC; consulte [LICENSE](LICENSE) para más detalles.

______________________________________________________________________

## Contribuciones

Las contribuciones son bienvenidas. Comience con la
[guía del desarrollador](docs/developers-guide.md); los colaboradores
automatizados también deben seguir [AGENTS.md](AGENTS.md).
