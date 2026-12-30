Feature: Manifest Parsing
  As a user,
  I want to define my build in a YAML manifest,
  So that Netsuke can understand and execute it.

  Scenario: Parsing a minimal valid manifest
    Given the manifest file "tests/data/minimal.yml" is parsed
    When the version is checked
    Then the manifest version is "1.0.0"
    And the first target name is "hello"

  Scenario: Parsing a manifest with phony and always flags
    Given the manifest file "tests/data/phony.yml" is parsed
    When the flags are checked
    Then the target 1 is phony
    And the target 1 is always rebuilt

  Scenario: Parsing console scheduling for actions and targets
    Given the manifest file "tests/data/console.yml" is parsed
    When the flags are checked
    Then the action 1 requests console scheduling
    And the action 2 does not request console scheduling
    And the target 1 does not request console scheduling
    And the target 2 requests console scheduling

  Scenario: A target in the 'actions' block is implicitly phony
    Given the manifest file "tests/data/actions.yml" is parsed
    When the flags are checked
    Then the first action is phony

  Scenario: Parsing a manifest with rules
    Given the manifest file "tests/data/rules.yml" is parsed
    When the rules are checked
    Then the first rule name is "compile"
    And the first target name is "hello.o"

  Scenario: Parsing fails for a manifest with an unknown top-level field
    Given the manifest file "tests/data/unknown_field.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Parsing fails for a manifest with an invalid version string
    Given the manifest file "tests/data/invalid_version.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Parsing fails for a manifest declaring an unsupported schema version
    Given the manifest file "tests/data/unsupported_schema_version.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "netsuke::manifest::schema_version"

  Scenario: Parsing fails for a target that is missing a recipe
    Given the manifest file "tests/data/missing_recipe.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Parsing fails for an action that is missing a recipe
    Given the manifest file "tests/data/action_invalid.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Rendering Jinja variables in a manifest
    Given the manifest file "tests/data/jinja_vars.yml" is parsed
    When the manifest is checked
    Then the first target command is "echo world"

  Scenario: Parsing rejects a compact output loop at the manifest budget
    Given the manifest budget uses small test limits
    And the manifest file "tests/data/manifest_budget_loop.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "Manifest resource budget exhausted"

  Scenario: Parsing stops foreach at the manifest budget
    Given the manifest budget uses small test limits
    And the manifest file "tests/data/manifest_budget_foreach.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "Manifest resource budget exhausted"

  Scenario: Parsing stops foreach expansion at the retained-byte budget
    Given the manifest budget uses small test limits
    And the manifest file "tests/data/manifest_budget_foreach_bytes.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "Manifest resource budget exhausted"
    And the error message contains "expansion_aggregate"
    And the error message contains "1500"

  Scenario: Ordinary manifests retain their rendered behaviour below the budget
    Given the manifest budget uses small test limits
    And the manifest file "tests/data/manifest_budget_ordinary.yml" is parsed
    When the manifest is checked
    Then the first target command is "echo unchanged"

  Scenario: Parsing fails when a Jinja variable is undefined
    Given the manifest file "tests/data/jinja_undefined.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Reading environment variables in a manifest
    Given the environment variable "NETSUKE_TEST_ENV" is set to "world"
    And the manifest file "tests/data/jinja_env.yml" is parsed
    When the manifest is checked
    Then the first target command is "echo world"

  Scenario: Blocking environment variables in a manifest
    Given the environment variable "NETSUKE_TEST_ENV" is set to "secret"
    And the manifest environment variable "NETSUKE_TEST_ENV" is blocked
    And the manifest file "tests/data/jinja_env.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the blocked environment error omits "NETSUKE_TEST_ENV"

  Scenario: Rendering manifest macros
    Given the manifest file "tests/data/jinja_macros.yml" is parsed
    When the manifest is checked
    Then the first target command is "HELLO NETSUKE!"

  Scenario: A call block reaches a macro defined earlier
    Given the manifest file "tests/data/macro_call_block_callee_first.yml" is parsed
    When the manifest is checked
    Then the first target command is "[X]"

  Scenario: A call block cannot reach a macro defined later
    Given the manifest file "tests/data/macro_call_block_callee_second.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "template state went away"

  Scenario: Rendering manifest macros with varied signatures
    Given the manifest file "tests/data/jinja_macro_arguments.yml" is parsed
    When the manifest is checked
    Then the manifest has 4 macros
    And the macro 1 signature is "no_args()"
    And the target 1 command is "ready"
    And the target 2 command is "Hi world"
    And the target 3 command is "a,b,c"
    And the target 4 command is "Netsuke!"

  Scenario: Parsing fails when an environment variable is undefined
    Given the environment variable "NETSUKE_UNDEFINED_ENV" is unset
    And the manifest file "tests/data/jinja_env_missing.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: An absent environment variable falls back to its default
    Given the environment variable "NETSUKE_UNDEFINED_ENV" is unset
    And the manifest file "tests/data/jinja_env_default.yml" is parsed
    When the manifest is checked
    Then the first target command is "echo fallback"

  Scenario: A present environment variable ignores its default
    Given the environment variable "NETSUKE_TEST_ENV" is set to "world"
    And the manifest file "tests/data/jinja_env_present_with_default.yml" is parsed
    When the manifest is checked
    Then the first target command is "echo world"

  Scenario: A non-string default is rejected rather than stringified
    Given the environment variable "NETSUKE_TEST_ENV" is set to "world"
    And the manifest file "tests/data/jinja_env_default_non_string.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "netsuke::jinja::env::args"

  Scenario: Parsing fails when a macro is missing its signature
    Given the manifest file "tests/data/jinja_macro_invalid.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "signature"

  Scenario: Parsing fails when a macro omits parentheses
    Given the manifest file "tests/data/jinja_macro_missing_parens.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "Macro signature is missing parameters."

  Scenario: Parsing fails when a macro body closes its declaration
    Given the manifest file "tests/data/jinja_macro_escaping_body.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "syntax error"

  Scenario: Macro delimiters inside raw blocks and strings are ordinary text
    Given the manifest file "tests/data/jinja_macro_delimiter_text.yml" is parsed
    When the manifest is checked
    Then the first target command is "{% endmacro %} {% macro %}"

  Scenario: An unused macro is charged against the manifest fuel budget
    Given the manifest budget uses small test limits
    And the manifest file "tests/data/jinja_macro_unused_budget.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "Manifest resource budget exhausted"
    And the error message contains "at Macro (limit 64)"

  Scenario: Rendering Jinja conditionals in a manifest
    Given the manifest file "tests/data/jinja_if.yml" is parsed
    When the manifest is checked
    Then the first target name is "hello"
    And the first target command is "echo on"

  Scenario: Rendering Jinja conditionals in a manifest (disabled)
    Given the manifest file "tests/data/jinja_if_disabled.yml" is parsed
    When the manifest is checked
    Then the first target name is "hello"
    And the first target command is "echo off"

  Scenario: Generating targets with foreach
    Given the manifest file "tests/data/foreach.yml" is parsed
    When the manifest is checked
    Then the manifest has 2 targets
    And the target 1 name is "foo"
    And the target 1 command is "echo 'foo'"
    And the target 1 index is 0
    And the target 2 name is "bar"
    And the target 2 command is "echo 'bar'"
    And the target 2 index is 1

  Scenario: Generating actions with foreach and when
    Given the manifest file "tests/data/actions_foreach_when.yml" is parsed
    When the manifest is checked
    Then the manifest has 2 actions
    And the action 1 name is "setup"
    And the action 1 command is "echo 'setup'"
    And the action 1 index is 0
    And the action 2 name is "test"
    And the action 2 command is "echo 'test'"
    And the action 2 index is 2

  Scenario: Parsing names the first unknown field in authoring order
    Given the manifest file "tests/data/when_middle_unknown_field.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "unknown field `zz_first`"

  Scenario: Static targets and actions honour when
    Given the manifest file "tests/data/static_when.yml" is parsed
    When the manifest is checked
    Then the manifest has 2 targets
    And the target 1 name is "kept-literal"
    And the target 2 name is "kept-by-vars"
    And the manifest has 1 actions
    And the action 1 name is "kept-action"

  Scenario: Parsing fails when a when condition is not a string
    Given the manifest file "tests/data/when_not_string.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "must be a string."

  Scenario: Selecting a fallback action when a command is unavailable
    Given the manifest file "tests/data/actions_command_available_absent.yml" is parsed
    When the manifest is checked
    Then the manifest has 1 actions
    And the action 1 name is "fallback-action"
    And the action 1 command is "echo fallback"
    And the first action is phony

  Scenario: Parsing fails when command availability receives invalid options
    Given the manifest file "tests/data/actions_command_available_invalid.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "unknown keyword argument"

  Scenario: Generating targets with glob
    Given the manifest file "tests/data/glob.yml" is parsed
    When the manifest is checked
    Then the manifest has 2 targets
    And the target 1 name is "a.out"
    And the target 1 index is 0
    And the target 2 name is "b.out"
    And the target 2 index is 1

  Scenario: Generating targets with glob using Windows separators
    Given the manifest file "tests/data/glob_windows.yml" is parsed
    When the manifest is checked
    Then the manifest has 2 targets
    And the target 1 name is "a.out"
    And the target 2 name is "b.out"
    And the target 1 index is 0
    And the target 2 index is 1

  Scenario: Parsing fails for an invalid glob pattern
    Given the manifest file "tests/data/glob_invalid.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "glob pattern"

  Scenario: Parsing fails for an invalid glob brace pattern
    Given the manifest file "tests/data/glob_invalid_brace.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
    And the error message contains "glob pattern"
    And the error message contains "unmatched"



  Scenario: Parsing fails when a foreach expression is not iterable
    Given the manifest file "tests/data/foreach_invalid.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails

  Scenario: Rendering all target fields
    Given the manifest file "tests/data/render_target.yml" is parsed
    When the manifest is checked
    Then the target 1 name is "base1"
    And the target 1 has source "base1.src"
    And the target 1 has dep "base1.dep"
    And the target 1 has order-only dep "base1.ord"
    And the target 1 command is "echo base1"
    And the target 2 script is "run base.sh"
    And the target 3 rule is "base-rule"

  Scenario: Targets default flags are false
    Given the manifest file "tests/data/target_defaults.yml" is parsed
    When the manifest is checked
    Then the manifest has 3 targets
    And the target 1 is not phony
    And the target 1 is not always rebuilt
    And the target 2 is not phony
    And the target 2 is not always rebuilt
    And the target 3 is not phony
    And the target 3 is not always rebuilt

  Scenario: Parsing fails when rule and command are both defined
    Given the manifest file "tests/data/rule_command_conflict.yml" is parsed
    When the parsing result is checked
    Then parsing the manifest fails
