//! Cases for the network-attempt reader.
//!
//! The reader must report an Internet-family connection and leave a Unix socket
//! alone, including a Unix socket whose path is named after an address family.

use super::attempts;
use rstest::rstest;

#[rstest]
#[case::ipv4(
    "7 connect(3, {sa_family=AF_INET, sin_port=htons(53), sin_addr=inet_addr(\"1.1.1.1\")}, 16) = -1 ENETUNREACH",
    Some("AF_INET")
)]
#[case::ipv6(
    "7 connect(3, {sa_family=AF_INET6, sin6_port=htons(53)}, 28) = 0",
    Some("AF_INET6")
)]
#[case::unix_socket(
    "7 connect(3, {sa_family=AF_UNIX, sun_path=\"/run/bus\"}, 110) = 0",
    None
)]
#[case::socket_named_after_a_family(
    "7 connect(3, {sa_family=AF_UNIX, sun_path=\"/run/AF_INET\"}, 110) = 0",
    None
)]
#[case::not_a_network_call("7 openat(AT_FDCWD, \"/f\", O_RDONLY) = 3", None)]
fn connection_family_is_reported(#[case] line: &str, #[case] expected: Option<&str>) {
    let found = attempts(line);
    assert_eq!(
        found.first().map(|attempt| attempt.family.as_str()),
        expected,
        "the line {line:?} should report family {expected:?}, got {found:?}"
    );
}

#[test]
fn a_datagram_to_an_internet_address_is_reported() {
    let line = concat!(
        "7 sendto(3, \"x\", 1, 0, {sa_family=AF_INET6, ",
        "sin6_port=htons(53), sin6_addr=inet_pton(AF_INET6, \"::1\")}, 28) = -1 ENETUNREACH",
    );

    assert_eq!(
        attempts(line).len(),
        1,
        "a sendto to an IPv6 address should be reported"
    );
}

#[test]
fn attempts_are_read_in_trace_order() {
    let log = concat!(
        "7 connect(3, {sa_family=AF_INET, sin_addr=inet_addr(\"1.1.1.1\")}, 16) = 0\n",
        "8 connect(4, {sa_family=AF_UNIX, sun_path=\"/run/bus\"}, 110) = 0\n",
        "9 connect(5, {sa_family=AF_INET6}, 28) = 0\n",
    );

    let pids: Vec<u32> = attempts(log).iter().map(|attempt| attempt.pid).collect();
    assert_eq!(
        pids,
        vec![7, 9],
        "only the Internet-family connections should be reported, in order"
    );
}
