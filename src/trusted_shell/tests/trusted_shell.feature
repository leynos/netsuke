Feature: Probe typed scenarios inside the library unit test target

  Scenario: A Unix-like capture reads only PATH
    Given a Unix-like probe host whose PATH is /opt/tools
    When the trusted environment is captured
    Then the captured environment reports PATH present and PATHEXT absent

  Scenario: A Windows capture reads PATH and PATHEXT
    Given a Windows probe host whose PATH is C:\tools and PATHEXT is .EXE
    When the trusted environment is captured
    Then the captured environment reports PATH and PATHEXT present