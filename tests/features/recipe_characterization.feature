Feature: Recipe and declaration characterization
  The behavioural boundary states what one output runs for the corpus
  cases whose contract is a recipe rather than a graph shape. Each
  scenario traces to REQ-COVER and EP-M3 of the 26.1.2 ExecPlan. Task
  26.2.2 replaces the delegation scenario with a rejection scenario.

  Scenario: A target runs the last rule declared with the selected name
    When the manifest file "tests/data/recipe_characterization/dup/rule_last_wins.yml" is compiled to IR
    Then the IR recipe for "out" is the command "echo second"

  Scenario: A delegating rule is left unresolved by lowering
    When the manifest file "tests/data/recipe_characterization/del/one_hop.yml" is compiled to IR
    Then the IR recipe for "out" is an unresolved reference to rule "b"

  Scenario: An unselected delegation cycle does not affect the graph
    When the manifest file "tests/data/recipe_characterization/del/unselected_cycle.yml" is compiled to IR
    Then the IR recipe for "out" is the command "echo b"

  Scenario: A dependency-only target runs no recipe
    When the manifest file "tests/data/recipe_characterization/dep/explicit_phony.yml" is compiled to IR
    Then the IR recipe for "agg" is dependency-only

  Scenario: A dependency cycle is reported from its smallest member
    When the manifest file "tests/data/recipe_characterization/cyc/two_targets.yml" is compiled to IR
    Then IR generation fails
    And the IR cycle is "a -> b -> a"
