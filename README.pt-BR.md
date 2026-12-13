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

*Um compilador de sistema de build amigável: YAML e Jinja na entrada, Ninja na
saída.*

O Netsuke transforma um `Netsukefile` legível em um grafo de build Ninja
estático e validado. Ele mantém o trabalho dinâmico em um manifesto de nível
mais alto e deixa a execução rápida e incremental a cargo do
[Ninja](https://ninja-build.org/).

Site: <https://df12.studio/netsuke>

______________________________________________________________________

## Por que o Netsuke?

- **Manifestos legíveis**: descreva regras, alvos, dependências e padrões em
  YAML em vez de uma linguagem sensível a tabulações.
- **Planejamento dinâmico**: use variáveis, macros, `foreach`, `when` e
  globbing do Jinja antes que o Netsuke crie o grafo de build.
- **Execução estática**: inspecione o arquivo Ninja gerado ou renderize o
  grafo antes de executar qualquer comando de build.
- **Diagnósticos úteis**: obtenha erros com reconhecimento de origem, saída
  localizada, relatório de progresso e a saída canônica de comandos, legível
  por máquina, em `--json`.
- **Nenhuma toolchain privilegiada**: use o mesmo modelo de manifesto para
  Rust, C, Python, projetos web ou qualquer outra coisa que um comando consiga
  gerar.

______________________________________________________________________

## Primeiros passos

### Pré-requisitos

O Netsuke precisa do [Ninja](https://ninja-build.org/) no `PATH`. Os pacotes
Linux abaixo o instalam para você.

Compilar o Netsuke a partir do código-fonte também exige a toolchain nightly do
Rust com data fixada em [`rust-toolchain.toml`](rust-toolchain.toml); o
`rustup` a instala automaticamente em um checkout. O Netsuke é compilado com o
verificador de empréstimos (borrow checker) Polonius, que permanece exclusivo
da nightly até ser estabilizado; veja a
[ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md).
Um binário pré-compilado ou um pacote não precisa de nenhuma toolchain do Rust.

### Instalação

O Netsuke v0.1.0 está disponível no crates.io. Onde o
[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) estiver
disponível, prefira-o: ele busca um binário de release pré-compilado e evita o
requisito de toolchain descrito abaixo.

```sh
cargo binstall netsuke-build
```

Compilar a partir do registro, em vez disso, ocorre fora de um checkout do
repositório, então a toolchain fixada não é detectada automaticamente;
selecione-a explicitamente:

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

Instaladores pré-compilados estão disponíveis na
[release v0.1.0 do GitHub](https://github.com/leynos/netsuke/releases/tag/v0.1.0):

| Plataforma | Arquiteturas                       | Pacotes                        |
| ---------- | ---------------------------------- | ------------------------------ |
| Linux      | x86-64 (`amd64`) e Arm64 (`arm64`) | Debian (`.deb`) e RPM (`.rpm`) |
| macOS      | Intel x86-64 e Apple silicon Arm64 | Pacote instalador (`.pkg`)     |
| Windows    | x64 e Arm64                        | Instalador do Windows (`.msi`) |

Os pacotes Linux e macOS instalam a página de manual do `netsuke` e o
autocompletar de shell para Bash, Zsh e Fish. Os pacotes Linux também declaram
`ninja-build` como dependência; instale o Ninja separadamente ao usar o
instalador do macOS ou do Windows.

O MSI do Windows instala em `C:\Program Files\netsuke`, traz a ajuda e o
autocompletar do PowerShell e não atualiza o `PATH`. Ele atualiza no local uma
instalação v0.1.0-beta4 e a move para fora de `C:\Program Files (x86)\netsuke`;
remova qualquer entrada do `PATH` que ainda aponte para o diretório antigo.

Os pacotes instaladores não têm arquivos de checksum associados; os arquivos do
`cargo binstall` têm. Veja o
[guia do usuário](docs/users-guide.md#install-netsuke) para comandos
específicos de cada plataforma, a configuração do autocompletar de shell e a
[configuração no Windows](docs/users-guide.md#complete-windows-setup).

Para instalar o checkout atual do código-fonte com o Cargo:

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

No Linux, um build a partir de um checkout faz a ligação com o
[`mold`](https://github.com/rui314/mold), então instale-o primeiro:
`make install-build-tools` descompacta a release fixada em `~/.local/bin`, que
depois precisa estar no `PATH`. macOS e Windows não precisam de nada além
disso. O [guia do usuário](docs/users-guide.md#build-from-a-source-checkout)
explica o padrão de build e como dispensá-lo.

### Seu primeiro build

Crie um novo diretório e adicione um arquivo chamado `Netsukefile`:

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

Execute o Netsuke e, em seguida, inspecione o resultado:

```sh
netsuke
cat hello.txt
```

O segundo comando imprime `Hello from Netsuke!`. Veja o
[guia de início rápido](docs/quickstart.md) para variáveis, modelos e
`foreach`, e depois use o
[guia da biblioteca padrão de modelos](docs/stdlib-yaml-and-jinja-guide.md)
para cada auxiliar de caminho, coleção, sistema de arquivos, tempo, comando,
ambiente, glob e rede.

______________________________________________________________________

## Netsukefiles do mundo real

Os canários de admissão de release do Netsuke são três repositórios downstream
mantidos cujos próprios manifestos `Netsukefile` executam gates de qualidade
reais. Eles mostram o Netsuke orquestrando fluxos de trabalho existentes de
Rust, Python, documentação e multiplataforma, não apenas manifestos sintéticos
pequenos.

| Exemplo downstream | Manifesto fixado                                                                                                       | O que demonstra                                                                                                                                          |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Repovec Appliance  | [`Netsukefile`](https://github.com/leynos/repovec-appliance/blob/e8f9d709a53f504344230ef52298aeb20b5b7721/Netsukefile) | Agregado `all` serial; formatação, lint e testes em todo o espaço de trabalho; criação do pacote `repovec-core` sem a compilação de verificação do Cargo |
| MXD                | [`Netsukefile`](https://github.com/leynos/mxd/blob/737048017901868a885ae23dcd4c0473242eb765/Netsukefile)               | Faixas PostgreSQL, SQLite e `wireframe-only` selecionadas por `MXD_BACKEND`, sem interferência entre faixas de recursos                                  |
| OrthoConfig        | [`Netsukefile`](https://github.com/leynos/ortho-config/blob/2e5c291a53720057d539fb4773efdbf25232f59f/Netsukefile)      | Gates mistos de Rust, Python, Markdown e configuração gerada, incluindo validação nativa no Windows e no PowerShell                                      |

Os links fixam cada manifesto na revisão executada pelo seu canário, não na
branch padrão atual do repositório. O documento de
[canários de migração para admissão de release](docs/release-admission-canaries.md)
explica as revisões fixadas, como executar os canários, suas fronteiras de
migração deliberadas e sua relação com a admissão de release
([#598](https://github.com/leynos/netsuke/issues/598), [PR #780](https://github.com/leynos/netsuke/pull/780)).

Em pull requests, os mesmos canários são executados apenas quando o pull
request é marcado como pronto para revisão ou reaberto. Eles são verificações
orientativas que nunca bloqueiam um merge, então um job de canário individual
pode falhar enquanto o fluxo de trabalho agregado relata sucesso. A publicação
é fail-closed: uma release só é admitida quando todos os canários passaram no
commit da release. Esses manifestos são ilustrações mantidas de orquestração
real, não evidência de que uma execução específica esteja verde; o
comportamento das verificações orientativas é descrito na
[investigação de CI](https://github.com/leynos/netsuke/issues/1248).

______________________________________________________________________

## Recursos

O Netsuke v0.1.0 oferece:

- análise de manifestos YAML 1.2 com validação de chaves duplicadas e de
  esquema;
- variáveis, macros, `foreach`, `when`, globbing, auxiliares de ambiente,
  descoberta de executáveis e auxiliares de rede opcionais do Jinja;
- regras, alvos, ações e padrões reutilizáveis, além de dependências
  explícitas, implícitas e apenas de ordem, incluindo agregados
  apenas-de-dependência, que não precisam de receita;
- descoberta de alvos e ações por meio de `netsuke help targets`, incluindo
  entradas condicionais sem renderização de receita;
- um grafo de build intermediário determinístico com verificações de saída
  duplicada, regra ausente e ciclos;
- execução de receitas legadas do Windows por meio do Windows PowerShell por
  padrão, com uma rota de compatibilidade explícita via Git Bash ou MSYS2;
- geração e execução do Ninja, além do `clean` e da geração autônoma de
  manifesto;
- alvos opcionais com `console: true`, que exibem a saída de longa duração
  à medida que ela acontece, e `dependency_order: serial` para etapas que
  precisam rodar em ordem;
- grafos de dependências reproduzíveis em Graphviz DOT ou em HTML acessível
  e autocontido;
- configuração em camadas, saída localizada, preferências de acessibilidade,
  relatório de progresso, tempos de estágio e resultados ou diagnósticos JSON
  versionados;
- autocompletar de shell, uma página de manual e ajuda do PowerShell nos
  pacotes da release;
- avaliação limitada de manifestos, políticas de acesso à rede e a `env()`
  controladas pelo operador e filtros de leitura de arquivos limitados;
- cobertura de testes unitários, comportamentais, de integração, de
  propriedade, de snapshot e verificação inicial com Kani.

A emissão determinística é uma garantia publicada: para um manifesto, ambiente,
plataforma, seleção de shell de receita e versão do Netsuke fixos,
`netsuke generate` produz saída idêntica byte a byte, incluindo todos os
arquivos auxiliares dyndep. A estabilidade de bytes entre versões do Netsuke,
entre plataformas ou entre seleções de shell **não** é garantida. O
[contrato de determinismo](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)
enuncia a garantia, suas precondições e suas exclusões.

______________________________________________________________________

## Segurança e interpolação de comandos

Um `Netsukefile` executa comandos e pode usar auxiliares de modelo impuros.
Trate-o como um `Makefile`: revise manifestos não confiáveis antes de
executá-los. O Netsuke reduz alguns erros de aspas, mas não é um sandbox. Nas
rotas POSIX, o shell executa os pares de crases que você escreveu quando são
usados como substituição de comando.

**Do que o Netsuke não protege você.** Crases escritas à mão e `$( … )` podem
executar comandos. No Unix, o Ninja passa o texto do comando para `sh -c`; o
Netsuke não higieniza esse texto.

**Os valores interpolados não são colocados entre aspas.** Valores arbitrários
do Jinja, blocos `raw` e trechos de shell escritos à mão tornam-se texto comum
de receita. Não interpole valores não confiáveis em comandos de shell: as aspas
dos marcadores de caminho não protegem esses valores.

**O que o Netsuke reescreve.** Somente `{{ ins }}` e `{{ outs }}` são
marcadores do Netsuke. O conjunto é idêntico nas receitas `command:` e
`script:`. Todas as formas com cifrão abaixo, assim como `$PATH`, continuam
sendo variáveis de shell nos dois tipos de receita. O Netsuke duplica os
cifrões para o Ninja, para que o shell selecionado os receba sem alterações;
isso não expõe as variáveis de regra próprias do Ninja `$in` e `$out`.

Tabela 1: formas reescritas como caminhos de entrada ou saída (`yes` significa
que a forma é reescrita no texto ativo da receita; consulte a nota abaixo).

| Forma                                               | `command:`  | `script:`   |
| --------------------------------------------------- | ----------- | ----------- |
| `{{ ins }}`                                         | yes[^inert] | yes[^inert] |
| `{{ outs }}`                                        | yes[^inert] | yes[^inert] |
| `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` | no          | no          |

[^inert]: Nas rotas POSIX e Bash, o Netsuke copia marcadores em comentários e
    no corpo de heredocs como tokens internos, sem expandi-los; marcadores nos
    delimitadores de heredoc são expandidos. Consulte a
    [fronteira de segurança do guia do usuário](docs/users-guide.md#review-the-safety-boundary)
    para as regras de delimitadores e corpos de heredoc, incluindo as formas
    rejeitadas. Receitas `command:` e `script:` do
    PowerShell rejeitam marcadores entre aspas simples ou duplas, em here-strings,
    em `$()` e logo após uma crase. Um marcador também é rejeitado quando está
    diretamente junto a qualquer caractere de aspa simples reconhecido pelo
    PowerShell, inclusive as formas tipográficas, ou a outro marcador: literais
    independentes entre aspas simples podem se unir ao texto
    de uma string ou argumento vizinho. Scripts PowerShell não tratam comentários
    como regiões inertes: texto comum de comentário permite interpolar marcadores
    posteriores sem aspas, mas sintaxe sensível ao analisador após um limite de
    comentário ou qualquer `#` dentro de um token pode levar à rejeição de
    marcadores posteriores. Isso inclui o início de um comentário em bloco,
    aspas, crases e sintaxe de substituição. Um apóstrofo em
    um comentário também pode levar à rejeição de um marcador posterior. Aspas tipográficas do PowerShell também levam à rejeição
    conservadora de marcadores posteriores. Na região literal do comando nativo
    após `--%`, os marcadores são rejeitados até a próxima quebra de linha ou
    caractere de pipe; a análise é retomada depois desse limite. O ponto e vírgula
    não encerra essa região. Evite marcadores em comentários e
    corpos de heredoc POSIX e Bash: tokens internos podem permanecer na receita.

Se `input.txt` existir, este manifesto POSIX copia seu conteúdo para
`output.txt` e verifica se o `PATH` do shell não está vazio:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

**O que o Netsuke coloca entre aspas.** Somente as substituições de caminho
próprias do Netsuke recebem aspas de shell automaticamente. POSIX e Bash usam
`shell-quote` e codificação sensível ao contexto; o PowerShell codifica
caminhos como literais entre aspas simples somente em posições sem aspas. Essa
codificação não é segura dentro de uma string PowerShell existente. Se
`input file.txt` existir, este exemplo POSIX passa o caminho como um único
argumento e produz `output.txt`:

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

**Crases e substituição de comando.** O Netsuke rejeita marcadores dentro de
substituições com crases no POSIX e no Bash, e dentro de `$( … )` em todas as
rotas de shell, nos dois tipos de receita. O PowerShell usa crases como
escapes; por isso rejeita marcadores logo após uma crase e dentro de `$( … )`
nos dois tipos de receita. Esse limite dos marcadores é um invariante garantido.

Separadamente, receitas `command:` de POSIX e Bash rejeitam atualmente uma
contagem total ímpar de crases após a substituição. A contagem conservadora
inclui crases dentro de aspas simples; não é um analisador de shell. Receitas
`script:` e PowerShell ignoram essa contagem. Uma versão futura poderá aceitar
mais casos sem alteração incompatível. Substituições equilibradas escritas pelo
autor continuam ativas.

Este manifesto POSIX é rejeitado antes da execução do Ninja, porque seus
marcadores estão dentro de uma substituição de comando com crases. Execute
`netsuke --locale en-GB generate` para ver a causa: a saída legível padrão
informa `Invalid command interpolation:` seguido de
`recipe marker inside a protected shell region`. O diagnóstico nunca repete a
receita, cujo texto renderizado pode já conter um valor resolvido a partir do
ambiente.

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

**A verificação de `shlex`.** Receitas `command:` de POSIX e Bash precisam
passar por `shlex::split` após a substituição; caso contrário, recebem o mesmo
diagnóstico localizado durante a conversão para a representação intermediária.
Receitas `script:` e PowerShell ignoram essa verificação. O Netsuke não executa
os tokens retornados. `shlex` não faz expansão e trata crases como caracteres
comuns: passar pela verificação não torna o comando seguro. Não a use para
verificar injeções.

A rejeição faz parte do contrato observável, mas o conjunto preciso de entradas
aceitas não é um compromisso de estabilidade: depende da versão de `shlex`
resolvida ao compilar o Netsuke. Se uma versão futura aceitar texto antes
rejeitado, isso não será uma alteração incompatível; rejeitar texto antes
aceito é defeito a registrar no changelog, não uma mudança de política.

**Estabilidade e outras leituras.** O Netsuke é pré-1.0; as interfaces ainda
podem mudar. Essas garantias delimitadas não tornam receitas arbitrárias
seguras. Consulte a mecânica das rotas de shell na
[fronteira de segurança do guia do usuário](docs/users-guide.md#review-the-safety-boundary)
e as decisões em
[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md).

______________________________________________________________________

## Status da release e do desenvolvimento

O Netsuke v0.1.0 é a primeira release completa e é útil para builds locais do
dia a dia. Não é uma declaração de que o Netsuke está concluído ou de que todas
as interfaces são estáveis: o pipeline do compilador e o fluxo de trabalho
comum de build local já são substanciais, enquanto a interface de linha de
comando, o vocabulário de configuração e o modelo avançado de receitas
permanecem pré-estáveis.

Fixe a versão do Netsuke em automações e espere que alguns nomes de comando,
flags, esquemas de diagnóstico e detalhes de manifesto mudem antes da 1.0.

Limitações conhecidas na v0.1.0:

- as receitas continuam sendo strings de shell: scripts Unix usam
  `/bin/sh -e`, receitas legadas do Windows usam o Windows PowerShell por
  padrão, e a rota de compatibilidade com o Bash no Windows é opcional e
  explícita; argumentos de executável estruturados e mapeamentos de ambiente de
  receita ainda não estão implementados;
- importações de dependências geradas pelo compilador, como depfiles do
  GCC, estão planejadas, mas ainda não fazem parte do modelo de manifesto;
- `--json` emite exatamente um documento versionado de resultado ou
  diagnóstico para cada comando, mas o esquema ainda pode mudar antes da 1.0;
- a acessibilidade ainda precisa de verificação com tecnologia assistiva.

Está atualizando a partir de uma beta da v0.1.0? O
[guia de migração](docs/v0-1-0-migration-guide.md) lista o que mudar,
organizado pela beta de onde você vem. A mudança que a maioria dos manifestos
encontra é que `$in` e `$out` agora são variáveis de shell comuns em todas as
receitas: use `{{ ins }}` e `{{ outs }}` para a substituição de caminhos do
Netsuke.

[segurança e interpolação de comandos](#segurança-e-interpolação-de-comandos) e
a
[fronteira de segurança do guia do usuário](docs/users-guide.md#review-the-safety-boundary).

______________________________________________________________________

## O caminho adiante

O trabalho após a v0.1.0 está organizado em torno de três prioridades:

1. **Estabilizar o contrato de linha de comando**: consolidar os nomes
   canônicos de comandos e flags, salvaguardas não interativas, códigos de
   saída estáveis, saída limitada e documentos `--json` versionados.
2. **Tornar as receitas mais seguras e claras**: adicionar argumentos de
   executável estruturados, mapeamentos de ambiente, importações de
   dependências do compilador e melhor retorno sobre ações condicionais.
3. **Fortalecer a confiança**: expandir a cobertura de Kani e de testes de
   propriedade, verificar a acessibilidade com tecnologia assistiva e adicionar
   cobertura de regressão para a renderização no terminal.

O trabalho de longo prazo explora contexto legível por máquina, perfis,
histórico de execuções, entrega de artefatos e retorno local-first para fluxos
de trabalho humanos e de agentes. O [roteiro](docs/roadmap.md) acompanha a
sequência detalhada e o progresso atual.

______________________________________________________________________

## Saiba mais

- [Guia de início rápido](docs/quickstart.md) — construa algo em cinco
  minutos.
- [Guia do usuário](docs/users-guide.md) — referência de manifesto e
  comandos.
- [Biblioteca padrão de templates](docs/stdlib-yaml-and-jinja-guide.md) —
  todos os auxiliares do Jinja, com exemplos.
- [Guia de migração](docs/v0-1-0-migration-guide.md) — atualização a partir
  de uma beta da v0.1.0.
- [Documento de design](docs/netsuke-design.md) — arquitetura e
  justificativa de design.
- [Guia do desenvolvedor](docs/developers-guide.md) — fluxo de trabalho de
  desenvolvimento e portões de qualidade.
- [Roteiro](docs/roadmap.md) — fundações concluídas e trabalho planejado.

______________________________________________________________________

## Licença

ISC — veja [LICENSE](LICENSE) para detalhes.

______________________________________________________________________

## Contribuindo

Contribuições são bem-vindas. Comece pelo
[guia do desenvolvedor](docs/developers-guide.md); contribuidores automatizados
também devem seguir o [AGENTS.md](AGENTS.md).
