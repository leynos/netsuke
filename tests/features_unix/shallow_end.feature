Feature: Unchanged basic workflow
  A first Netsuke build needs only Netsuke and Ninja, and opting one node
  into a feature never spreads to nodes that do not use it.

  Background:
    Given an isolated environment providing only Netsuke and Ninja
    And a proxy tripwire that records network requests

  Scenario: The quickstart manifest builds exactly as documented
    Given the shallow-end fixture "quickstart-hello"
    When netsuke is run without arguments in the shallow-end workspace
    Then the shallow-end run should succeed
    And Ninja should have planned exactly the command "echo 'Hello from Netsuke!' > hello.txt"
    And the shallow-end file "hello.txt" should contain exactly "Hello from Netsuke!\n"
    And the workspace should gain only the declared outputs and Ninja's log
    And no generated runtime state should exist
    And the proxy tripwire should have recorded no requests

  Scenario: Ordinary variables interpolate into a scalar shell recipe
    Given the shallow-end fixture "quickstart-vars"
    When netsuke is run without arguments in the shallow-end workspace
    Then the shallow-end run should succeed
    And Ninja should have planned exactly the command "echo 'Hello, World!' > greeting.txt"

  Scenario: An unannotated aggregate builds opted-in and plain targets
    Given the shallow-end fixture "mixed-aggregate"
    When netsuke is run without arguments in the shallow-end workspace
    Then the shallow-end run should succeed
    And the recorded build file should bind "pool = console" only on "shout.txt"
    And the shallow-end file "shout.txt" should contain exactly "HELLO\n"

  Scenario: Building an unrelated target avoids the opted-in node
    Given the shallow-end fixture "mixed-aggregate"
    When netsuke is run with arguments "build report.txt" in the shallow-end workspace
    Then the shallow-end run should succeed
    And the shallow-end file "shout.txt" should not exist
