Feature: Resolve a shell selection into an execution value

  Scenario: The platform default never searches and ignores configured shells
    Given a Unix-like host whose PATH is "relative"
    And "/bin/sh" is an executable file
    And a configured shell "dash" running "/opt/dash" with arguments "-c"
    When the platform default is resolved
    Then the execution value names "sh" at "/bin/sh" with arguments "-c"
    And exactly "/bin/sh" was examined

  Scenario: A configured bare executable is found in search order
    Given a Unix-like host whose PATH is "/opt/a:/opt/b"
    And "/opt/b/dash" is an executable file
    And a configured shell "dash" running "dash" with arguments "-c"
    When the shell "dash" is resolved
    Then the execution value names "dash" at "/opt/b/dash" with arguments "-c"
    And exactly "/opt/a/dash" then "/opt/b/dash" were examined

  Scenario: A configured absolute executable ignores the search path
    Given a Windows host whose PATH is "relative"
    And PATHEXT is ";"
    And "C:\tools\dash" is an executable file
    And a configured shell "dash" running "C:\tools\dash" with arguments "-c"
    When the shell "dash" is resolved
    Then the execution value names "dash" at "C:\tools\dash" with arguments "-c"
    And exactly "C:\tools\dash" was examined

  Scenario: A Windows search tries extensions inside each directory
    Given a Windows host whose PATH is "C:\a;C:\b"
    And PATHEXT is ".COM;.EXE"
    And "C:\a\pwsh.exe" is an executable file
    And "C:\b\pwsh.com" is an executable file
    When the shell "pwsh" is resolved
    Then the resolved executable is "C:\a\pwsh.exe"
    And exactly "C:\a\pwsh.com" then "C:\a\pwsh.exe" were examined

  Scenario: Windows PowerShell comes from its trusted location
    Given a Windows host whose PATH is "C:\repo\bin"
    And PATHEXT is ";"
    And "C:\repo\bin\powershell.exe" is an executable file
    And the trusted Windows PowerShell is "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    When the platform default is resolved
    Then the resolved executable is "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    And no file was examined

  Scenario: An already extended name receives no suffix
    Given a Windows host whose PATH is "C:\a"
    And PATHEXT is ".COM;.EXE"
    And "C:\a\pwsh.exe" is an executable file
    And a configured shell "ps7" running "pwsh.exe" with arguments "-Command"
    When the shell "ps7" is resolved
    Then exactly "C:\a\pwsh.exe" was examined

  Scenario: A repository-local candidate is never examined
    Given a Unix-like host whose PATH is "bin:/usr/bin"
    And "bin/bash" is an executable file
    And "/usr/bin/bash" is an executable file
    When the shell "bash" is resolved
    Then the resolved executable is "/usr/bin/bash"
    And exactly "/usr/bin/bash" was examined

  Scenario: Skipped entries are reported when nothing is found
    Given a Unix-like host whose PATH is "bin:~/tools:"
    When the shell "bash" is resolved
    Then resolution fails as unavailable
    And the failure reports skipped PATH entries 0, 1 and 2
    And no file was examined

  Scenario: A malformed extension list is not replaced by the default
    Given a Windows host whose PATH is "C:\a"
    And PATHEXT is ".EXE;;.COM"
    And "C:\a\pwsh.exe" is an executable file
    When the shell "pwsh" is resolved
    Then resolution fails because PATHEXT entry 1 is empty
    And no file was examined

  Scenario: An unreadable directory does not hide a later executable
    Given a Unix-like host whose PATH is "/root/bin:/usr/bin"
    And examining "/root/bin/bash" is denied
    And "/usr/bin/bash" is an executable file
    When the shell "bash" is resolved
    Then the resolved executable is "/usr/bin/bash"
    And exactly "/root/bin/bash" then "/usr/bin/bash" were examined

  Scenario: An inspection fault stops the search
    Given a Unix-like host whose PATH is "/mnt/a:/usr/bin"
    And examining "/mnt/a/bash" fails
    And "/usr/bin/bash" is an executable file
    When the shell "bash" is resolved
    Then resolution fails as unavailable
    And exactly "/mnt/a/bash" was examined

  Scenario: An unknown name is reported before the environment
    Given a Windows host whose PATH is "relative"
    And PATHEXT is ";"
    When the shell "fish" is resolved
    Then resolution fails as unknown
    And no file was examined

  Scenario: An unsupported built-in is reported before the environment
    Given a Windows host whose PATH is "relative"
    And PATHEXT is ";"
    When the shell "sh" is resolved
    Then resolution fails as unsupported
    And no file was examined

  Scenario: An unsafe configured name leaves the platform default unchanged
    Given a Windows host whose PATH is "C:\a"
    And PATHEXT is ".EXE"
    And the trusted Windows PowerShell is "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
    And a configured shell "dash" running "dash:evil" with arguments "-c"
    When the platform default is resolved
    Then the resolved executable is "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"

  Scenario: An unsafe configured name disables only itself
    Given a Windows host whose PATH is "C:\a"
    And PATHEXT is ".EXE"
    And a configured shell "dash" running "dash:evil" with arguments "-c"
    When the shell "dash" is resolved
    Then resolution fails as unavailable
    And no file was examined

  Scenario: A definition spelled for the other host prevents construction
    Given a Windows host whose PATH is "C:\a"
    And PATHEXT is ".EXE"
    And a configured shell "dash" running "/usr/bin/dash" with arguments "-c"
    When the resolver is built
    Then construction fails as misconfigured at "shells[0]"