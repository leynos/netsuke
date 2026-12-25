Feature: Progress output

  Scenario: Standard mode reports task updates from Ninja status lines
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits task status lines
    When netsuke is run with arguments "--accessibility off --progress always build"
    Then the command should succeed
    And stderr should contain "Task 1/2"
    And stderr should contain "Task 2/2"

  Scenario: Accessible mode emits textual task updates
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits task status lines
    When netsuke is run with arguments "--accessibility on --progress always build"
    Then the command should succeed
    And stderr should contain "Task 1/2"
    And stderr should contain "Task 2/2"

  Scenario: Malformed Ninja status lines are ignored safely
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits malformed task status lines
    When netsuke is run with arguments "--accessibility off --progress always build"
    Then the command should succeed
    And stderr should not contain "Task 1/"

  Scenario: Oversized Ninja status output forwards and then resumes progress
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits an oversized status line then a valid task status line
    When netsuke is run with arguments "--accessibility on --progress always build"
    Then the command should succeed
    And stdout should contain the oversized Ninja status prefix
    And stdout should contain "[1/2] cc -c resumed.c"
    And stderr should contain "Task 1/2"

  Scenario: Standard mode shows six stage summaries with success prefix
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--accessibility off --progress always generate"
    Then the command should succeed
    And stderr should contain "Stage 1/6"
    And stderr should contain "Stage 1/6" before "Stage 2/6"
    And stderr should contain "Stage 2/6" before "Stage 3/6"
    And stderr should contain "Stage 3/6" before "Stage 4/6"
    And stderr should contain "Stage 4/6" before "Stage 5/6"
    And stderr should contain "Stage 5/6" before "Stage 6/6"
    And stderr should contain "Stage 6/6"
    And stderr should contain "Success:"
    And stderr should contain "Generate complete."

  Scenario: Generate reports every stage for an isolated hello target
    Given a Netsuke workspace with one hello target
    And a fake ninja executable that succeeds without output
    And the child PATH is the workspace directory
    When netsuke is run with arguments "--accessibility off --progress always generate"
    Then the command should succeed
    And stderr should contain "Stage 1/6: Reading manifest file" before "Stage 2/6: Parsing YAML document"
    And stderr should contain "Stage 2/6: Parsing YAML document" before "Stage 3/6: Expanding template directives"
    And stderr should contain "Stage 3/6: Expanding template directives" before "Stage 4/6: Deserializing and rendering manifest values"
    And stderr should contain "Stage 4/6: Deserializing and rendering manifest values" before "Stage 5/6: Building and validating dependency graph"
    And stderr should contain "Stage 5/6: Building and validating dependency graph" before "Stage 6/6: Synthesizing Ninja build plan"
    And stdout should contain "build hello:"

  Scenario: Verbose mode includes a prefixed completion timing summary
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--accessibility off --progress always --verbose generate"
    Then the command should succeed
    And stderr should contain "Timing:"
    And stderr should contain "Stage timing summary:"
    And stderr should contain "- Stage 1/6:"
    And stderr should contain "Total pipeline time:"

  Scenario: Standard mode honours explicit ASCII theme prefixes
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--emoji never --accessibility off --progress always generate"
    Then the command should succeed
    And stderr should contain "+ Success:"
    And stderr should not contain "✔ Success:"

  Scenario: Accessible mode honours explicit Unicode theme prefixes
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--emoji always --accessibility on --progress always generate"
    Then the command should succeed
    And stderr should contain "ℹ Info:"
    And stderr should contain "✔ Success:"

  Scenario: Verbose mode honours explicit ASCII timing prefixes
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--emoji never --accessibility off --progress always --verbose generate"
    Then the command should succeed
    And stderr should contain "T Timing:"
    And stderr should not contain "⏱ Timing:"

  Scenario: ASCII theme progress output is stable
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--emoji never --accessibility on --progress always generate"
    Then the command should succeed
    And stderr should contain "+ Success:"
    And stderr should contain "i Info:"
    And stderr should contain "Stage 1/6"
    And stderr should contain "Stage 6/6"
    And stderr lines containing "Info:" should all start with "i Info:"
    And stderr lines containing "Success:" should all start with "+ Success:"

  Scenario: Unicode theme progress output is stable
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--emoji always --accessibility on --progress always generate"
    Then the command should succeed
    And stderr should contain "✔ Success:"
    And stderr should contain "ℹ Info:"
    And stderr should contain "Stage 1/6"
    And stderr should contain "Stage 6/6"
    And stderr lines containing "Info:" should all start with "ℹ Info:"
    And stderr lines containing "Success:" should all start with "✔ Success:"

  Scenario: Stage summaries localize to Spanish with success prefix
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--accessibility off --locale es-ES --progress always generate"
    Then the command should succeed
    And stderr should contain "Etapa 1/6"
    And stderr should contain "Etapa 6/6"
    And stderr should contain "Éxito:"
    And stderr should contain "Generar: operación finalizada."

  Scenario: Accessible mode prefixes stage labels with info marker
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--accessibility on --progress always generate"
    Then the command should succeed
    And stderr should contain "Info:"
    And stderr should contain "Stage 1/6"
    And stderr should contain "Stage 6/6"
    And stderr should contain "Success:"

  Scenario: Progress output can be disabled in standard mode
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits task status lines
    When netsuke is run with arguments "--accessibility off --progress never build"
    Then the command should succeed
    And stderr should not contain "Stage 1/6"
    And stderr should not contain "Task 1/2"

  Scenario: Progress output can be disabled in accessible mode
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits task status lines
    When netsuke is run with arguments "--accessibility on --progress never build"
    Then the command should succeed
    And stderr should not contain "Stage 1/6"
    And stderr should not contain "Task 1/2"

  Scenario: Failed runs mark the active stage as failed
    Given an empty workspace
    When netsuke is run with arguments "--accessibility off --progress always"
    Then the command should fail
    And stderr should contain "Stage 1/6"
    And stderr should contain "failed"

  Scenario: Failed verbose runs suppress timing summary lines
    Given an empty workspace
    When netsuke is run with arguments "--accessibility off --progress always --verbose"
    Then the command should fail
    And stderr should not contain "Stage timing summary:"
    And stderr should not contain "Total pipeline time:"

  Scenario: Non-verbose runs omit completion timing summaries
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--accessibility off --progress always generate"
    Then the command should succeed
    And stderr should not contain "Stage timing summary:"
    And stderr should not contain "Total pipeline time:"

  # Stream separation tests (roadmap 3.10.1)
  # These scenarios use stable machine markers (NINJA_STDOUT_MARKER, NINJA_STDERR_MARKER)
  # to verify stream separation without coupling to localized UI strings.

  Scenario: Subprocess stdout is separate from status messages
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits stdout output
    When netsuke is run with arguments "--accessibility on --progress always build"
    Then the command should succeed
    # Verify stdout contains only subprocess output markers
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_1"
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_2"
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_1" before "NINJA_STDOUT_MARKER_LINE_2"
    # Verify stderr contains the subprocess stderr marker (stream routing)
    And stderr should contain "NINJA_STDERR_MARKER"
    # Verify task-progress messages reach stderr (not raw ninja [1/2] tokens)
    And stderr should contain "Task 1/2"
    # Verify stream exclusivity using stable markers
    And stdout should not contain "NINJA_STDERR_MARKER"
    # Verify formatted task-progress messages don't leak to stdout
    And stdout should not contain "Task 1/2"
    And stderr should not contain "NINJA_STDOUT_MARKER_LINE"

  Scenario: Status messages do not contaminate stdout in standard mode
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits stdout output
    When netsuke is run with arguments "--accessibility off --progress always build"
    Then the command should succeed
    # Verify subprocess stdout reaches stdout with preserved ordering
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_1"
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_2"
    And stdout should contain "NINJA_STDOUT_MARKER_LINE_1" before "NINJA_STDOUT_MARKER_LINE_2"
    # Verify subprocess stderr marker reaches stderr (not stdout)
    And stderr should contain "NINJA_STDERR_MARKER"
    # Verify task-progress messages reach stderr
    And stderr should contain "Task 1/2"
    And stdout should not contain "NINJA_STDERR_MARKER"
    # Verify formatted task-progress messages don't leak to stdout
    And stdout should not contain "Task 1/2"
    And stderr should not contain "NINJA_STDOUT_MARKER_LINE"

  Scenario: Build artefacts can be captured via stdout redirection
    Given a minimal Netsuke workspace
    When netsuke is run with arguments "--progress always generate"
    Then the command should succeed
    # Verify manifest output goes to stdout
    And stdout should contain "rule "
    # Verify stdout is not contaminated with status by checking it lacks
    # typical status patterns (numeric progress indicators)
    And stdout should not contain "1/6"

  Scenario Outline: Task descriptions escape controls independently of child output
    Given a minimal Netsuke workspace
    And a fake ninja executable that emits a <control> in a task
    When netsuke is run with arguments "--accessibility <mode> --progress always build"
    Then the command should succeed
    And the task escapes the <control> and stdout preserves it

    Examples:
      | mode | control         |
      | on   | tab             |
      | off  | tab             |
      | on   | carriage return |
      | off  | carriage return |
