mod admits {
    use crate::updates::network::public_address::is_public;

    #[test]
    fn a_github_address() {
        assert!(is_public("140.82.116.3".parse().unwrap()));
    }

    #[test]
    fn a_github_ipv6_address() {
        assert!(is_public("2606:50c0:8000::154".parse().unwrap()));
    }

    #[test]
    fn the_address_below_the_carrier_shared_block() {
        assert!(is_public("100.63.255.255".parse().unwrap()));
    }

    #[test]
    fn the_address_above_the_carrier_shared_block() {
        assert!(is_public("100.128.0.1".parse().unwrap()));
    }

    #[test]
    fn the_address_below_the_private_class_b_block() {
        assert!(is_public("172.15.255.255".parse().unwrap()));
    }

    #[test]
    fn the_address_above_the_private_class_b_block() {
        assert!(is_public("172.32.0.1".parse().unwrap()));
    }

    #[test]
    fn the_address_below_the_benchmark_block() {
        assert!(is_public("198.17.255.255".parse().unwrap()));
    }

    #[test]
    fn the_address_above_the_benchmark_block() {
        assert!(is_public("198.20.0.1".parse().unwrap()));
    }

    #[test]
    fn the_last_unicast_address() {
        assert!(is_public("223.255.255.255".parse().unwrap()));
    }

    #[test]
    fn the_address_above_the_ipv6_protocol_assignments() {
        assert!(is_public("2001:200::1".parse().unwrap()));
    }

    #[test]
    fn the_address_above_the_newer_ipv6_documentation_block() {
        assert!(is_public("3fff:1000::1".parse().unwrap()));
    }
}

mod rejects {
    use crate::updates::network::public_address::is_public;

    #[test]
    fn an_address_of_this_network() {
        assert!(!is_public("0.1.2.3".parse().unwrap()));
    }

    #[test]
    fn a_private_class_a_address() {
        assert!(!is_public("10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn the_first_carrier_shared_address() {
        assert!(!is_public("100.64.0.1".parse().unwrap()));
    }

    #[test]
    fn the_last_carrier_shared_address() {
        assert!(!is_public("100.127.255.255".parse().unwrap()));
    }

    #[test]
    fn a_loopback_address() {
        assert!(!is_public("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn a_link_local_address() {
        assert!(!is_public("169.254.169.254".parse().unwrap()));
    }

    #[test]
    fn the_first_private_class_b_address() {
        assert!(!is_public("172.16.0.1".parse().unwrap()));
    }

    #[test]
    fn the_last_private_class_b_address() {
        assert!(!is_public("172.31.255.255".parse().unwrap()));
    }

    #[test]
    fn a_protocol_assignment_address() {
        assert!(!is_public("192.0.0.1".parse().unwrap()));
    }

    #[test]
    fn the_first_documentation_block() {
        assert!(!is_public("192.0.2.1".parse().unwrap()));
    }

    #[test]
    fn the_old_relay_block() {
        assert!(!is_public("192.88.99.1".parse().unwrap()));
    }

    #[test]
    fn a_private_class_c_address() {
        assert!(!is_public("192.168.1.1".parse().unwrap()));
    }

    #[test]
    fn the_first_half_of_the_benchmark_block() {
        assert!(!is_public("198.18.0.1".parse().unwrap()));
    }

    #[test]
    fn the_second_half_of_the_benchmark_block() {
        assert!(!is_public("198.19.0.1".parse().unwrap()));
    }

    #[test]
    fn the_second_documentation_block() {
        assert!(!is_public("198.51.100.1".parse().unwrap()));
    }

    #[test]
    fn the_third_documentation_block() {
        assert!(!is_public("203.0.113.1".parse().unwrap()));
    }

    #[test]
    fn a_multicast_address() {
        assert!(!is_public("224.0.0.1".parse().unwrap()));
    }

    #[test]
    fn the_broadcast_address() {
        assert!(!is_public("255.255.255.255".parse().unwrap()));
    }

    #[test]
    fn an_ipv6_loopback_address() {
        assert!(!is_public("::1".parse().unwrap()));
    }

    #[test]
    fn a_private_ipv6_address() {
        assert!(!is_public("fd00::1".parse().unwrap()));
    }

    #[test]
    fn a_link_local_ipv6_address() {
        assert!(!is_public("fe80::1".parse().unwrap()));
    }

    #[test]
    fn an_ipv4_address_mapped_into_ipv6() {
        assert!(!is_public("::ffff:127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn an_ipv6_protocol_assignment() {
        assert!(!is_public("2001:1ff::1".parse().unwrap()));
    }

    #[test]
    fn the_ipv6_documentation_block() {
        assert!(!is_public("2001:db8::1".parse().unwrap()));
    }

    #[test]
    fn an_ipv4_address_tunneled_through_ipv6() {
        assert!(!is_public("2002:7f00:1::1".parse().unwrap()));
    }

    #[test]
    fn the_newer_ipv6_documentation_block() {
        assert!(!is_public("3fff:fff::1".parse().unwrap()));
    }
}
