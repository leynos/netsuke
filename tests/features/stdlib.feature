Feature: Template stdlib filters
  Background:
    Given a stdlib workspace

  Scenario: Rendering basename for a file path
    When I render template "{{ path | basename }}" at stdlib path "file"
    Then the stdlib output equals "file"

  Scenario: Dirname resolves to the workspace root
    When I render template "{{ path | dirname }}" at stdlib path "file"
    Then the stdlib output equals the workspace root

  Scenario: relative_to returns the child component
    Given the stdlib file "nested/file.txt" contains "nested"
    When I render template "{{ path | relative_to(path | dirname) }}" at stdlib path "nested/file.txt"
    Then the stdlib output equals "file.txt"

  Scenario: with_suffix rewrites extensions
    When I render template "{{ path | with_suffix('.log') }}" at stdlib path "file.tar.gz"
    Then the stdlib output matches the workspace path "file.tar.log"

  Scenario: expanduser expands the home directory
    Given HOME points to the stdlib workspace root
    When I render template "{{ path | expanduser }}" at stdlib path "~/workspace"
    Then the stdlib output matches the workspace path "workspace"

  Scenario: contents reads a file
    When I render template "{{ path | contents }}" at stdlib path "file"
    Then the stdlib output equals "data"

  Scenario: linecount counts newline-delimited lines
    When I render template "{{ path | linecount }}" at stdlib path "lines.txt"
    Then the stdlib output equals "3"

  Scenario: contents refuses an absolute path outside the workspace
    Given a stdlib file "secret" outside the workspace contains "TOP-SECRET-OUTSIDE-PAYLOAD-968"
    When I render template "{{ path | contents }}" at the stdlib outside path
    Then the stdlib error contains "outside the workspace"

  Scenario: linecount refuses a path that climbs above the workspace
    When I render template "{{ path | linecount }}" at stdlib path "../outside/secret"
    Then the stdlib error contains "outside the workspace"

  Scenario: size returns the byte length
    When I render template "{{ path | size }}" at stdlib path "file"
    Then the stdlib output equals "4"

  Scenario: Size filter reports errors for missing files
    When I render template "{{ path | size }}" at stdlib path "missing"
    Then the stdlib error contains "not found"

  Scenario: hash computes the sha256 digest
    When I render template "{{ path | hash('sha256') }}" at stdlib path "file"
    Then the stdlib output equals "3a6eb0790f39ac87c94f3856b2dd2c5d110e6811602261a9a923d3bb23adc8b7"

  Scenario: digest truncates the hash output
    When I render template "{{ path | digest(8, 'sha256') }}" at stdlib path "file"
    Then the stdlib output equals "3a6eb079"

  Scenario: uniq removes duplicates
    When I render template "{{ ['a', 'a', 'b'] | uniq | join(',') }}" at stdlib path "file"
    Then the stdlib output equals "a,b"

  Scenario: flatten merges deeply nested lists
    When I render template "{{ [[['a']], [['b']], [['c']]] | flatten | join(',') }}" at stdlib path "file"
    Then the stdlib output equals "a,b,c"

  Scenario: flatten reports errors for scalar items
    When I render template "{{ [['a'], 'b'] | flatten }}" at stdlib path "file"
    Then the stdlib error contains "Flatten expected sequence items"

  Scenario: flatten rejects a shared graph at the traversal visit allowance
    When I render template "{% set ns = namespace(v=[]) %}{% for _ in range(20) %}{% set ns.v = [ns.v, ns.v] %}{% endfor %}{{ [ns.v] | flatten | length }}" at stdlib path "file"
    Then the stdlib error contains "exceeded the traversal visit limit"

  Scenario: flatten rejects a deep chain at the nesting depth allowance
    When I render template "{% set ns = namespace(v=[]) %}{% for _ in range(200) %}{% set ns.v = [ns.v] %}{% endfor %}{{ [ns.v] | flatten | length }}" at stdlib path "file"
    Then the stdlib error contains "exceeded the nesting depth limit"

  Scenario: compact drops empty strings and nulls but keeps falsy values
    When I render template "{{ ['a', '', none, 0, false, 'b'] | compact | join(',') }}" at stdlib path "file"
    Then the stdlib output equals "a,0,False,b"

  Scenario: compact reports errors for non-sequences
    When I render template "{{ 'abc' | compact }}" at stdlib path "file"
    Then the stdlib error contains "compact expects a sequence"

  Scenario: compact bounds consumption of a lazily repeated input
    When I render template "{{ ([none] * 100001) | compact | length }}" at stdlib path "file"
    Then the stdlib error contains "resource budget exhausted"

  Scenario: group_by clusters items by attribute
    When I render template "{{ ([{'name': 'one', 'kind': 'tool'}, {'name': 'two', 'kind': 'tool'}, {'name': 'three', 'kind': 'material'}] | group_by('kind')).tool | length }}" at stdlib path "file"
    Then the stdlib output equals "2"

  Scenario: group_by clusters items with non-string keys
    When I render template "{{ ([{'kind': 1}, {'kind': 1}, {'kind': 2}] | group_by('kind'))[1] | length }}" at stdlib path "file"
    Then the stdlib output equals "2"

  Scenario: group_by reports errors for missing attributes
    When I render template "{{ ([{'name': 'one'}] | group_by('kind')) }}" at stdlib path "file"
    Then the stdlib error contains "could not resolve"

  Scenario: which filter resolves the first PATH entry
    Given the stdlib executable "bin/primary/tool" exists
    And the stdlib executable "bin/secondary/tool" exists
    And the stdlib PATH entries are "bin/primary:bin/secondary"
    When I render the stdlib template "{{ 'tool' | which }}" without context
    Then the stdlib output is the workspace executable "bin/primary/tool"

  Scenario: which filter lists every PATH match
    Given the stdlib executable "bin/path_a/tool" exists
    And the stdlib executable "bin/path_b/tool" exists
    And the stdlib PATH entries are "bin/path_a:bin/path_b"
    When I render the stdlib template "{{ ('tool' | which(all=true))[0] }}" without context
    Then the stdlib output is the workspace executable "bin/path_a/tool"
    When I render the stdlib template "{{ ('tool' | which(all=true))[1] }}" without context
    Then the stdlib output is the workspace executable "bin/path_b/tool"

  Scenario: which function honours cwd_mode
    Given the stdlib executable "local/tool" exists
    And the stdlib PATH entries are ""
    When I render the stdlib template "{{ which('tool', cwd_mode='workspace-recursive') }}" without context
    Then the stdlib output is the workspace executable "local/tool"

  Scenario: which function searches the workspace after a non-matching PATH entry
    Given the stdlib executable "nested/tool" exists
    And the stdlib PATH entries are "bin"
    When I render the stdlib template "{{ which('tool', cwd_mode='workspace-recursive') }}" without context
    Then the stdlib output is the workspace executable "nested/tool"

  Scenario: which automatic mode does not recursively search the workspace
    Given the stdlib executable "local/tool" exists
    And the stdlib PATH entries are ""
    When I render the stdlib template "{{ which('tool', cwd_mode='auto') }}" without context
    Then the stdlib error contains "netsuke::jinja::which::not_found"

  Scenario: which rejects an invalid cwd_mode
    When I render the stdlib template "{{ which('tool', cwd_mode='recursive') }}" without context
    Then the stdlib error contains "netsuke::jinja::which::args"

  Scenario: which filter reports missing executables
    Given the stdlib PATH entries are ""
    When I render the stdlib template "{{ 'absent' | which }}" without context
    Then the stdlib error contains "netsuke::jinja::which::not_found"

  Scenario: which errors are localised in Spanish
    Given the stdlib PATH entries are ""
    And the localisation locale is "es-ES"
    When I render the stdlib template "{{ 'absent' | which }}" without context
    Then the stdlib error contains "no encontrado"

  Scenario: shell filter transforms text and marks templates impure
    Given an uppercase stdlib command helper
    When I render the stdlib template "{{ 'hello' | shell(cmd) | trim }}" using the stdlib command helper
    Then the stdlib output equals "HELLO"
    And the stdlib template is impure

  Scenario: shell filter reports command failures
    Given a failing stdlib command helper
    When I render the stdlib template "{{ 'data' | shell(cmd) }}" using the stdlib command helper
    Then the stdlib error contains "exited"
    And the stdlib template is impure

  Scenario: shell filter enforces command output limits
    Given a large-output stdlib command helper
    And the stdlib command output limit is 512 bytes
    When I render the stdlib template "{{ '' | shell(cmd) }}" using the stdlib command helper
    Then the stdlib error contains "capture"
    And the stdlib template is impure

  Scenario: shell filter streams large output to a temporary file
    Given a large-output stdlib command helper
    And the stdlib command output limit is 512 bytes
    And the stdlib command stream limit is 200000 bytes
    When I render the stdlib template "{{ '' | shell(cmd, {'mode': 'tempfile'}) }}" using the stdlib command helper
    Then the stdlib output file has at least 65000 bytes
    And the stdlib output file contains only "x"
    And the stdlib template is impure

  Scenario: shell filter enforces command stream limits
    Given a large-output stdlib command helper
    And the stdlib command output limit is 512 bytes
    And the stdlib command stream limit is 1024 bytes
    When I render the stdlib template "{{ '' | shell(cmd, {'mode': 'tempfile'}) }}" using the stdlib command helper
    Then the stdlib error contains "streaming"
    And the stdlib template is impure

  Scenario: grep filter streams large output to a temporary file
    Given the stdlib command output limit is 512 bytes
    And the stdlib command stream limit is 200000 bytes
    And the stdlib template text contains 32768 lines of "match"
    When I render the stdlib template "{{ text | grep('match', none, {'mode': 'tempfile'}) }}" using the stdlib text
    Then the stdlib output file has at least 190000 bytes
    And the stdlib output file equals the stdlib text
    And the stdlib template is impure

  Scenario: grep filter extracts matching lines
    When I render the stdlib template "{{ 'alpha\nbeta\n' | grep('beta') | trim }}" without context
    Then the stdlib output equals "beta"
    And the stdlib template is impure

  Scenario: fetch retrieves remote content and marks templates impure
    Given an HTTP server returning "payload"
    And the stdlib network policy allows scheme "http"
    When I render template "{{ fetch(url) }}" with stdlib url
    Then the stdlib output equals "payload"
    And the stdlib template is impure

  Scenario: fetch rejects non-HTTPS URLs by default
    Given an HTTP server returning "payload"
    When I render template "{{ fetch(url) }}" with stdlib url
    Then the stdlib error contains "not allowed"
    And the stdlib template is pure

  Scenario: fetch rejects hosts outside the allowlist
    Given an HTTP server returning "payload"
    And the stdlib network policy allows scheme "http"
    And the stdlib network policy blocks all hosts by default
    And the stdlib network policy allows host "example.com"
    When I render template "{{ fetch(url) }}" with stdlib url
    Then the stdlib error contains "not on the allowlist"
    And the stdlib template is pure

  Scenario: fetch reports network errors
    Given the stdlib network policy allows scheme "http"
    When I render the stdlib template "{{ fetch('http://127.0.0.1:9') }}" without context
    Then the stdlib error contains "Failed to fetch"
    And the stdlib template is impure

  Scenario: fetch caches responses inside the workspace
    Given an HTTP server returning "cached"
    And the stdlib network policy allows scheme "http"
    When I render template "{{ fetch(url, cache=true) }}" with stdlib url
    Then the stdlib output equals "cached"
    And the stdlib template is impure
    And the stdlib workspace contains the fetch cache for stdlib url

  Scenario: fetch rejects responses exceeding the configured limit
    Given an HTTP server returning "0123456789012345678901234567890123456789"
    And the stdlib network policy allows scheme "http"
    And the stdlib fetch response limit is 32 bytes
    When I render template "{{ fetch(url) }}" with stdlib url
    Then the stdlib error contains "exceeded limit"
    And the stdlib template is impure

  Scenario: fetch rejects cache_dir overrides
    Given an HTTP server returning "payload"
    When I render template "{{ fetch(url, cache=true, cache_dir='.netsuke/cache') }}" with stdlib url
    Then the stdlib error contains "cache_dir"
    And the stdlib template is pure

  Scenario: fetch rejects absolute cache_dir overrides
    Given an HTTP server returning "payload"
    When I render template "{{ fetch(url, cache=true, cache_dir='/etc/netsuke-cache') }}" with stdlib url
    Then the stdlib error contains "cache_dir"
    And the stdlib template is pure

  Scenario: fetch rejects parent-relative cache_dir overrides
    Given an HTTP server returning "payload"
    When I render template "{{ fetch(url, cache=true, cache_dir='../cache') }}" with stdlib url
    Then the stdlib error contains "cache_dir"
    And the stdlib template is pure

  Scenario: compact drops empty and null members but keeps zero
    When I render the stdlib template "{{ [0, '', none, 'x'] | compact | join(',') }}" without context
    Then the stdlib output equals "0,x"

  Scenario: shell_quote makes a metacharacter-bearing value one sh word
    When I render the stdlib template "{{ 'a b \'$HOME\'' | shell_quote(dialect='sh') }}" without context
    Then the stdlib output equals "a' b '\''$HOME'\'"

  Scenario: shell_join quotes each element separately
    When I render the stdlib template "{{ ['-C', 'target-cpu=native', 'a b'] | shell_join(dialect='sh') }}" without context
    Then the stdlib output equals "-C target-cpu'=native' a' b'"

  Scenario: shell_join stops at its encoded-output ceiling
    When I render the stdlib template "{% set word = 'a' * 600000 %}{{ [word, word] | shell_join }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::join_limit"
    And the stdlib error contains "1048576"

  Scenario: shell_quote rejects an unknown dialect and names the accepted set
    When I render the stdlib template "{{ 'x' | shell_quote(dialect='bash') }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"
    And the stdlib error contains "powershell"

  Scenario: shell_quote rejects a non-string dialect as a type error
    When I render the stdlib template "{{ 'x' | shell_quote(dialect=3) }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"
    And the stdlib error contains "must be a string"
    And the stdlib error contains "number"

  Scenario: shell_join rejects a non-string dialect as a type error
    When I render the stdlib template "{{ ['x'] | shell_join(dialect=true) }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"
    And the stdlib error contains "must be a string"
    And the stdlib error contains "bool"

  Scenario: shell_quote rejects a value containing a line feed
    When I render the stdlib template "{{ 'a\nb' | shell_quote(dialect='sh') }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::unquotable"

  Scenario: shell filter errors keep their code when localised
    Given the localisation locale is "es-ES"
    When I render the stdlib template "{{ 'x' | shell_quote(dialect='bash') }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"

  Scenario: shell_join rejects a string subject rather than quoting its characters
    When I render the stdlib template "{{ 'abc' | shell_join(dialect='sh') }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"

  Scenario: shell_quote rejects a positional dialect
    When I render the stdlib template "{{ 'x' | shell_quote('sh') }}" without context
    Then the stdlib error contains "netsuke::jinja::shell::args"
